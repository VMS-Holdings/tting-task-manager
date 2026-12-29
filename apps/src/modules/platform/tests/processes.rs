//! 실제 프로세스를 띄워 읽고, 찾고, 끝낸다. 세 OS 의 CI 에서 돈다.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tting_task_manager_platform::processes::{
    Outcome, Proc, Reader, SLOW_STICKS, Snapshot, Target, end, holders, is_slow, ports, set_slow,
};

const ROLE: &str = "PROCESSES_TEST_ROLE";

/// 시험이 자기 자신을 다시 띄울 때 도는 것. 맡은 일을 하며 끝날 때까지 기다린다.
#[test]
fn role() {
    let Ok(role) = std::env::var(ROLE) else {
        return;
    };
    let _held = match role.split_once('=') {
        Some(("file", path)) => Some(std::fs::File::open(path).unwrap()),
        _ => None,
    };
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let _child = (role == "parent").then(|| start("child"));
    println!("ready {}", port.local_addr().unwrap().port());
    let from = Instant::now();
    while from.elapsed() < Duration::from_secs(60) {
        if role == "busy" {
            std::hint::black_box((0..1_000_000u64).sum::<u64>());
        } else {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

struct Running {
    child: Child,
    port: u16,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start(role: &str) -> Running {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "role", "--nocapture"])
        .env(ROLE, role)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let port = lines
        .find_map(|l| l.unwrap().split_once("ready ")?.1.trim().parse().ok())
        .unwrap();
    std::thread::spawn(move || lines.for_each(drop));
    Running { child, port }
}

fn read() -> Snapshot {
    Reader::new().unwrap().read().unwrap()
}

fn find(s: &Snapshot, pid: u32) -> &Proc {
    s.items.iter().find(|p| p.pid == pid).expect("in the list")
}

fn target(p: &Proc) -> Target {
    Target {
        pid: p.pid,
        started: p.started,
    }
}

/// 끝난 자식을 거둬 좀비로 남지 않게 한다.
fn wait_in_background(mut r: Running) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let _ = r.child.wait();
    })
}

#[test]
fn a_process_shows_what_it_is_and_what_it_uses() {
    let busy = start("busy");
    let mut reader = Reader::new().unwrap();
    let first = reader.read().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let second = reader.read().unwrap();
    let (a, b) = (
        find(&first, busy.child.id()),
        find(&second, busy.child.id()),
    );
    assert!(b.mine && !b.guarded);
    assert_eq!(a.started, b.started);
    assert_eq!(b.parent, Some(std::process::id()));
    assert!(
        b.path.as_deref().is_some_and(|p| p.contains("processes")),
        "{b:?}"
    );
    assert!(b.cmd.contains("--nocapture"), "{b:?}");
    assert!(b.user.is_some(), "{b:?}");
    assert!(b.mem.is_some_and(|m| m > 100_000), "{b:?}");
    let used = b.cpu_ms.unwrap() - a.cpu_ms.unwrap();
    assert!((200..5_000).contains(&used), "{used} ms of CPU in a second");
    assert!(
        find(&second, std::process::id()).guarded,
        "this process is kept"
    );

    let m = &second.machine;
    assert!(
        !m.cores.is_empty() && m.cores.iter().any(|c| *c > 0.0),
        "{m:?}"
    );
    assert!(m.mem_used > 0 && m.mem_used < m.mem_total, "{m:?}");
    assert!(m.volumes.iter().any(|v| v.free < v.total), "{m:?}");
    assert!(m.booted > 1_600_000_000, "{m:?}");
}

/// 권한이 없어 직접 못 읽는 것도 시작한 때와 CPU 가 나온다. macOS 는 `ps` 로 채운다.
#[test]
#[cfg(unix)]
fn processes_of_other_users_are_not_empty() {
    let s = read();
    let first = find(&s, 1);
    assert!(first.guarded && !first.mine, "{first:?}");
    assert!(
        first.started > 0 && first.mem.is_some_and(|m| m > 0),
        "{first:?}"
    );
    let empty = s.items.iter().filter(|p| p.started == 0).count();
    assert!(
        empty * 20 < s.items.len(),
        "{empty} of {} unknown",
        s.items.len()
    );
}

#[test]
fn a_port_leads_to_its_process() {
    let r = start("wait");
    let all = ports().unwrap();
    let p = all.iter().find(|p| p.port == r.port && p.listening);
    assert_eq!(p.expect("listening").pid, r.child.id());
}

#[test]
fn an_open_file_leads_to_its_process() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("보고서 최종.txt");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(holders(&file).unwrap(), Vec::<u32>::new());
    let r = start(&format!("file={}", file.display()));
    assert_eq!(holders(&file).unwrap(), [r.child.id()]);
    assert_eq!(holders(dir.path()).unwrap(), [r.child.id()]);
    assert!(holders(&dir.path().join("none")).is_err());
}

#[test]
fn another_process_with_the_same_pid_is_left_alone() {
    let mut r = start("wait");
    let s = read();
    let mut t = target(find(&s, r.child.id()));
    t.started -= 100;
    assert_eq!(
        end(&s.items, &[t], true, true).unwrap()[0].outcome,
        Outcome::Changed
    );
    assert!(r.child.try_wait().unwrap().is_none(), "still running");
}

#[test]
fn a_process_ends_with_the_ones_below_it() {
    let r = start("parent");
    let s = read();
    let root = target(find(&s, r.child.id()));
    let below = s
        .items
        .iter()
        .find(|p| p.parent == Some(root.pid))
        .expect("a child")
        .pid;
    let waited = wait_in_background(r);
    let done = end(&s.items, &[root], true, true).unwrap();
    assert!(done.iter().all(|e| e.outcome == Outcome::Ended), "{done:?}");
    let pids: Vec<u32> = done.iter().map(|e| e.pid).collect();
    assert!(
        pids.contains(&root.pid) && pids.contains(&below),
        "{done:?}"
    );
    waited.join().unwrap();
    assert_eq!(
        end(&s.items, &[root], true, true).unwrap()[0].outcome,
        Outcome::Gone
    );
}

/// 부탁만으로 끝나는 것은 Unix 뿐이다. Windows 의 창 없는 프로세스는 부탁을 받을 곳이 없어 계속 돈다.
#[test]
fn a_gentle_end() {
    let r = start("wait");
    let s = read();
    let t = target(find(&s, r.child.id()));
    if cfg!(windows) {
        assert_eq!(
            end(&s.items, &[t], false, false).unwrap()[0].outcome,
            Outcome::Running
        );
        return;
    }
    let waited = wait_in_background(r);
    assert_eq!(
        end(&s.items, &[t], false, false).unwrap()[0].outcome,
        Outcome::Ended
    );
    waited.join().unwrap();
}

#[test]
fn a_process_runs_slowly_and_back() {
    let r = start("busy");
    let t = target(find(&read(), r.child.id()));
    assert!(!is_slow(t.pid).unwrap());
    assert_eq!(set_slow(&[t], true).unwrap(), 1);
    std::thread::sleep(Duration::from_millis(500));
    assert!(is_slow(t.pid).unwrap());
    if SLOW_STICKS {
        assert!(set_slow(&[t], false).is_err());
        return;
    }
    assert_eq!(set_slow(&[t], false).unwrap(), 1);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!is_slow(t.pid).unwrap());
}
