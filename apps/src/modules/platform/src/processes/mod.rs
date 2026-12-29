//! 이 컴퓨터에서 도는 프로세스: 읽기 · 포트 · 파일을 쓰는 것 찾기 · 끝내기 · 천천히 돌리기.

mod end;
mod holders;
#[cfg(target_os = "macos")]
mod ps;
mod slow;

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sysinfo::{
    DiskRefreshKind, Disks, MINIMUM_CPU_UPDATE_INTERVAL, Networks, ProcessRefreshKind,
    ProcessStatus, ProcessesToUpdate, System, UpdateKind, Users,
};
use tting_task_manager_base::{AppError, AppResult};

pub use end::{Ended, Outcome, end};
pub use holders::holders;
pub use slow::{SLOW_STICKS, is_slow, set_slow};

/// 시작한 때가 이만큼까지 달라도 같은 프로세스다. Linux 는 부팅한 때에 더해 셈하므로 시계를 맞추면 1초쯤 움직인다.
const SAME_START_SECS: u64 = 2;

/// PID 와 시작한 때. PID 는 다시 쓰이므로 둘이 모두 같아야 같은 프로세스다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub pid: u32,
    /// 1970년부터의 초.
    pub started: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Proc {
    pub pid: u32,
    pub parent: Option<u32>,
    pub started: u64,
    pub name: String,
    pub path: Option<String>,
    pub cwd: Option<String>,
    /// 명령줄. 비밀값이 들어 있을 수 있다.
    pub cmd: String,
    pub user: Option<String>,
    /// 앱을 쓰는 사람의 프로세스.
    pub mine: bool,
    /// 시작한 뒤로 쓴 CPU 시간. 쓰는 쪽이 두 번 읽은 차이로 사용률을 셈한다. 읽을 권한이 없으면 `None`.
    pub cpu_ms: Option<u64>,
    pub mem: Option<u64>,
    /// 시작한 뒤로 읽고 쓴 양. Windows 는 디스크가 아닌 입출력도 든다.
    pub read: Option<u64>,
    pub written: Option<u64>,
    /// 끝내면 컴퓨터나 이 앱이 멈추므로 끝내지 않는다.
    pub guarded: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Volume {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Machine {
    pub os: String,
    pub cpu_name: String,
    /// 부팅한 때 (1970년부터의 초).
    pub booted: u64,
    /// 코어마다 0~100. 지난번 읽은 뒤의 평균이다.
    pub cores: Vec<f32>,
    pub mem_total: u64,
    pub mem_used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub volumes: Vec<Volume>,
    /// 부팅한 뒤로 센 양.
    pub disk_read: u64,
    pub disk_written: u64,
    pub net_in: u64,
    pub net_out: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    /// 읽은 때 (1970년부터의 밀리초).
    pub at: u64,
    pub machine: Machine,
    pub items: Vec<Proc>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Port {
    pub port: u16,
    pub addr: String,
    pub proto: &'static str,
    /// 들어오는 연결을 기다린다. UDP 는 연결이 없어 열려 있으면 기다리는 것으로 본다.
    pub listening: bool,
    pub pid: u32,
}

pub struct Reader {
    sys: System,
    disks: Disks,
    nets: Networks,
    users: Users,
    os: String,
}

fn failed(what: &str) -> impl Fn(sysinfo::Error) -> AppError + '_ {
    move |e| AppError::unavailable(format!("{what}: {e}"))
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn what_to_read() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_disk_usage()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cwd(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet)
        .with_user(UpdateKind::OnlyIfNotSet)
}

impl Reader {
    pub fn new() -> AppResult<Self> {
        let mut sys = System::new().map_err(failed("processes"))?;
        // CPU 사용률은 두 번 읽은 차이다. 처음부터 값이 있게 한 번 더 읽어 둔다.
        sys.refresh_cpu_all();
        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL);
        Ok(Self {
            sys,
            disks: Disks::new_with_refreshed_list().map_err(failed("disks"))?,
            nets: Networks::new_with_refreshed_list().map_err(failed("networks"))?,
            users: Users::new_with_refreshed_list().map_err(failed("users"))?,
            os: System::long_os_version().unwrap_or_default(),
        })
    }

    pub fn read(&mut self) -> AppResult<Snapshot> {
        // 코어를 먼저 읽는다. Linux 에서는 프로세스를 읽은 바로 뒤에 읽으면 간격이 짧다고 건너뛴다.
        self.sys.refresh_cpu_usage();
        self.sys
            .refresh_processes_specifics(ProcessesToUpdate::All, true, what_to_read());
        self.sys.refresh_memory();
        self.disks
            .refresh_specifics(true, DiskRefreshKind::everything());
        self.nets.refresh(true);
        let items = self.items()?;
        Ok(Snapshot {
            at: now().as_millis() as u64,
            machine: self.machine(),
            items,
        })
    }

    fn items(&self) -> AppResult<Vec<Proc>> {
        let me = sysinfo::get_current_pid().map_err(failed("processes"))?;
        let my_user = self.sys.process(me).and_then(|p| p.user_id()).cloned();
        let mut items: Vec<Proc> = self
            .sys
            .processes()
            .values()
            .filter(|p| p.thread_kind().is_none() && p.status() != ProcessStatus::Zombie)
            .map(|p| {
                let io = p.disk_usage();
                let known = p.start_time() > 0;
                Proc {
                    pid: p.pid().as_u32(),
                    parent: p.parent().map(|x| x.as_u32()),
                    started: p.start_time(),
                    name: p.name().to_string_lossy().into_owned(),
                    path: p.exe().and_then(shown),
                    cwd: p.cwd().and_then(shown),
                    cmd: p
                        .cmd()
                        .iter()
                        .map(|a| a.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(" "),
                    user: p
                        .user_id()
                        .and_then(|u| self.users.get_user_by_id(u))
                        .map(|u| u.name().to_string()),
                    mine: my_user.is_some() && p.user_id() == my_user.as_ref(),
                    cpu_ms: known.then(|| p.accumulated_cpu_time()),
                    mem: known.then(|| p.memory()),
                    read: known.then_some(io.total_read_bytes),
                    written: known.then_some(io.total_written_bytes),
                    guarded: false,
                }
            })
            .collect();
        #[cfg(target_os = "macos")]
        ps::fill(&mut items)?;
        end::guard(&mut items, me.as_u32());
        items.sort_by_key(|p| p.pid);
        Ok(items)
    }

    fn machine(&self) -> Machine {
        let kept: Vec<_> = self.disks.iter().filter(|d| is_volume(d)).collect();
        let (disk_read, disk_written) = kept.iter().fold((0, 0), |(r, w), d| {
            let u = d.usage();
            (r + u.total_read_bytes, w + u.total_written_bytes)
        });
        let (net_in, net_out) = (&self.nets)
            .into_iter()
            .filter(|(name, _)| is_real_network(&name.to_string_lossy()))
            .fold((0, 0), |(i, o), (_, d)| {
                (i + d.total_received(), o + d.total_transmitted())
            });
        Machine {
            os: self.os.clone(),
            cpu_name: self
                .sys
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .unwrap_or_default(),
            booted: System::boot_time().unwrap_or_default(),
            cores: self.sys.cpus().iter().map(|c| c.usage()).collect(),
            mem_total: self.sys.total_memory(),
            mem_used: self.sys.used_memory(),
            swap_total: self.sys.total_swap(),
            swap_used: self.sys.used_swap(),
            volumes: kept
                .iter()
                .map(|d| Volume {
                    name: d.name().to_string_lossy().into_owned(),
                    mount: d.mount_point().to_string_lossy().into_owned(),
                    total: d.total_space(),
                    free: d.available_space(),
                })
                .collect(),
            disk_read,
            disk_written,
            net_in,
            net_out,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Load {
    /// 모든 코어의 평균 0~100.
    pub cpu: f32,
    pub mem_total: u64,
    pub mem_used: u64,
}

const LOAD_SPAN: Duration = Duration::from_millis(500);

/// 지금부터 [`LOAD_SPAN`] 동안의 사용량. 프로세스 목록은 읽지 않는다.
pub fn load() -> AppResult<Load> {
    let mut sys = System::new().map_err(failed("processes"))?;
    sys.refresh_cpu_usage();
    std::thread::sleep(LOAD_SPAN.max(MINIMUM_CPU_UPDATE_INTERVAL));
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    Ok(Load {
        cpu: sys.global_cpu_usage().clamp(0.0, 100.0),
        mem_total: sys.total_memory(),
        mem_used: sys.used_memory(),
    })
}

fn shown(p: &Path) -> Option<String> {
    let s = p.to_string_lossy();
    (!s.is_empty()).then(|| s.into_owned())
}

/// 사람이 쓰는 드라이브. 같은 저장 공간을 두 번 세지 않게 시스템이 나눠 둔 것은 뺀다.
fn is_volume(d: &sysinfo::Disk) -> bool {
    let mount = d.mount_point().to_string_lossy();
    if d.total_space() == 0 {
        return false;
    }
    if mount == "/" {
        return true;
    }
    !d.is_read_only()
        && !["/System/Volumes/", "/boot", "/etc/"]
            .iter()
            .any(|s| mount.starts_with(s))
}

/// 밖으로 나가는 회선. VPN · 가상 머신 · 컨테이너의 것까지 더하면 같은 통신을 두 번 센다.
fn is_real_network(name: &str) -> bool {
    const VIRTUAL: [&str; 17] = [
        "lo",
        "utun",
        "tun",
        "tap",
        "wg",
        "bridge",
        "br-",
        "docker",
        "veth",
        "virbr",
        "vmnet",
        "awdl",
        "llw",
        "anpi",
        "gif",
        "stf",
        "vethernet",
    ];
    let name = name.to_lowercase();
    !VIRTUAL.iter().any(|v| name.starts_with(v)) && !name.contains("loopback")
}

pub fn ports() -> AppResult<Vec<Port>> {
    let all = listeners::get_all().map_err(|e| AppError::unavailable(format!("ports: {e}")))?;
    let mut out: Vec<Port> = all
        .into_iter()
        .filter(|l| l.socket.port() != 0)
        .map(|l| Port {
            port: l.socket.port(),
            addr: l.socket.ip().to_string(),
            proto: match l.protocol {
                listeners::Protocol::TCP => "tcp",
                listeners::Protocol::UDP => "udp",
            },
            listening: l.protocol == listeners::Protocol::UDP
                || l.state == listeners::SocketState::Listen,
            pid: l.process.pid,
        })
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// 지금 이 PID 를 쓰는 프로세스가 시작한 때. 없으면(끝났지만 부모가 거두지 않은 것도) `None`.
fn started(pid: u32) -> AppResult<Option<u64>> {
    let mut sys = System::new().map_err(failed("processes"))?;
    let id = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[id]),
        true,
        ProcessRefreshKind::nothing(),
    );
    let found = sys
        .process(id)
        .filter(|p| p.status() != ProcessStatus::Zombie)
        .map(|p| p.start_time());
    #[cfg(target_os = "macos")]
    let found = match found {
        Some(0) => ps::started(pid)?,
        x => x,
    };
    Ok(found)
}

fn same(a: u64, b: u64) -> bool {
    a.abs_diff(b) <= SAME_START_SECS
}

/// `roots` 와 그 아래 모두. 부모가 먼저 온다. 부모보다 먼저 시작한 것은 PID 를 물려받은 남의 자식이다.
fn with_children(items: &[Proc], roots: &[u32]) -> Vec<u32> {
    let mut below: HashMap<u32, Vec<&Proc>> = HashMap::new();
    let started: HashMap<u32, u64> = items.iter().map(|p| (p.pid, p.started)).collect();
    for p in items {
        if let Some(parent) = p.parent
            && parent != p.pid
            && started
                .get(&parent)
                .is_some_and(|s| *s <= p.started + SAME_START_SECS)
        {
            below.entry(parent).or_default().push(p);
        }
    }
    let mut out: Vec<u32> = Vec::new();
    let mut next = roots.to_vec();
    while !next.is_empty() {
        next.retain(|p| !out.contains(p));
        next.dedup();
        out.extend(&next);
        next = next
            .iter()
            .flat_map(|p| below.get(p).into_iter().flatten().map(|c| c.pid))
            .collect();
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn proc(pid: u32, parent: u32, started: u64, name: &str) -> Proc {
        Proc {
            pid,
            parent: Some(parent),
            started,
            name: name.into(),
            path: None,
            cwd: None,
            cmd: String::new(),
            user: None,
            mine: true,
            cpu_ms: Some(0),
            mem: Some(0),
            read: None,
            written: None,
            guarded: false,
        }
    }

    #[test]
    fn children_come_after_their_parent_and_a_reused_pid_is_not_one() {
        let items = [
            proc(10, 1, 100, "app"),
            proc(11, 10, 110, "worker"),
            proc(12, 11, 120, "worker's child"),
            proc(13, 10, 50, "older than its parent"),
            proc(20, 1, 100, "other"),
        ];
        assert_eq!(with_children(&items, &[10]), [10, 11, 12]);
        assert_eq!(with_children(&items, &[11, 10]), [11, 10, 12]);
    }

    #[test]
    fn a_loop_of_parents_ends() {
        let items = [proc(10, 11, 100, "a"), proc(11, 10, 100, "b")];
        assert_eq!(with_children(&items, &[10]), [10, 11]);
    }

    #[test]
    fn virtual_networks_are_not_counted_twice() {
        for real in ["en0", "eth0", "wlp2s0", "Wi-Fi", "Ethernet"] {
            assert!(is_real_network(real), "{real}");
        }
        for not in [
            "lo0",
            "utun3",
            "docker0",
            "vEthernet (WSL)",
            "Loopback Pseudo-Interface 1",
        ] {
            assert!(!is_real_network(not), "{not}");
        }
    }
}
