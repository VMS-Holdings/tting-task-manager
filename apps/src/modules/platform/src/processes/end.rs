//! 프로세스 끝내기. 사람이 고른 바로 그 프로세스인지 끝내기 직전에 다시 본다.

use std::time::{Duration, Instant};

use serde::Serialize;
use tting_task_manager_base::AppResult;

use super::{Proc, Target, same, started, with_children};

/// 마무리할 시간. 이보다 오래 걸리면 아직 도는 것으로 알리고, 끝내는 것은 그 프로세스에 맡긴다.
const GRACE: Duration = Duration::from_secs(3);
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// 끝내면 로그인이 풀리거나 컴퓨터가 멈추는 것.
const VITAL: [&str; 24] = [
    // macOS
    "launchd",
    "kernel_task",
    "WindowServer",
    "loginwindow",
    // Windows
    "System",
    "Registry",
    "Secure System",
    "Memory Compression",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    // Linux
    "systemd",
    "init",
    "Xorg",
    "gnome-shell",
    "gnome-session-b",
    "kwin_wayland",
    "kwin_x11",
    "sway",
    "Hyprland",
    "dbus-daemon",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ended,
    /// 끝내라고 알렸지만 아직 돈다.
    Running,
    /// 다른 사용자의 것이거나 관리자 권한으로 돈다.
    Denied,
    /// 이미 끝나 있었다.
    Gone,
    /// 그 PID 를 다른 프로세스가 물려받았다. 끝내지 않았다.
    Changed,
    /// 끝내면 안 되는 것이라 끝내지 않았다.
    Guarded,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ended {
    pub pid: u32,
    pub name: String,
    pub outcome: Outcome,
}

/// 컴퓨터를 멈추는 것과, 이 앱 서버와 그것을 띄운 것들에 표시한다.
pub(super) fn guard(items: &mut [Proc], me: u32) {
    let mut above = vec![me];
    while let Some(parent) = items
        .iter()
        .find(|p| p.pid == above[above.len() - 1])
        .and_then(|p| p.parent)
        .filter(|p| !above.contains(p))
    {
        above.push(parent);
    }
    for p in items {
        p.guarded = p.pid <= 1 || VITAL.contains(&p.name.as_str()) || above.contains(&p.pid);
    }
}

/// `items` 는 방금 읽은 목록이다. `children` 이면 아래 프로세스까지, `force` 면 마무리할 시간을 주지 않는다.
pub fn end(
    items: &[Proc],
    targets: &[Target],
    children: bool,
    force: bool,
) -> AppResult<Vec<Ended>> {
    let mut out = Vec::new();
    let mut roots = Vec::new();
    for t in targets {
        let outcome = match items.iter().find(|p| p.pid == t.pid) {
            None => Outcome::Gone,
            Some(p) if !same(p.started, t.started) => Outcome::Changed,
            Some(p) if p.guarded => Outcome::Guarded,
            Some(_) => {
                roots.push(t.pid);
                continue;
            }
        };
        let name = items.iter().find(|p| p.pid == t.pid);
        out.push(Ended {
            pid: t.pid,
            name: name.map(|p| p.name.clone()).unwrap_or_default(),
            outcome,
        });
    }
    let all = if children {
        with_children(items, &roots)
    } else {
        roots.clone()
    };
    let picked: Vec<&Proc> = all
        .iter()
        .filter_map(|pid| items.iter().find(|p| p.pid == *pid))
        .filter(|p| !p.guarded)
        .collect();
    let mut told: Vec<(&Proc, Outcome)> = Vec::new();
    for p in picked {
        let outcome = match started(p.pid)? {
            None => Outcome::Gone,
            Some(at) if !same(at, p.started) => Outcome::Changed,
            Some(_) => tell(p.pid, force),
        };
        told.push((p, outcome));
    }
    let until = Instant::now() + GRACE;
    loop {
        let mut left = false;
        for (p, outcome) in told.iter_mut().filter(|(_, o)| *o == Outcome::Running) {
            if started(p.pid)?.is_some_and(|at| same(at, p.started)) {
                left = true;
            } else {
                *outcome = Outcome::Ended;
            }
        }
        if !left || Instant::now() >= until {
            break;
        }
        std::thread::sleep(LOOK_EVERY);
    }
    out.extend(told.into_iter().map(|(p, outcome)| Ended {
        pid: p.pid,
        name: p.name.clone(),
        outcome,
    }));
    Ok(out)
}

/// 끝내라고 알린다. 받았으면 `Running`.
#[cfg(unix)]
fn tell(pid: u32, force: bool) -> Outcome {
    let sig = if force { libc::SIGKILL } else { libc::SIGTERM };
    let Ok(id) = i32::try_from(pid) else {
        return Outcome::Gone;
    };
    // SAFETY: kill(2) 는 신호만 보낸다. 1보다 큰 PID 하나만 가리킨다.
    if id > 1 && unsafe { libc::kill(id, sig) } == 0 {
        return Outcome::Running;
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Outcome::Gone,
        _ => Outcome::Denied,
    }
}

/// 창이 있으면 창을 닫으라고 알린다. 창이 없는 것은 강제로만 끝난다.
#[cfg(windows)]
fn tell(pid: u32, force: bool) -> Outcome {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, GetLastError,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

    // SAFETY: 얻은 핸들만 쓰고 바로 닫는다.
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return match GetLastError() {
                ERROR_INVALID_PARAMETER => Outcome::Gone,
                _ => Outcome::Denied,
            };
        }
        let denied = force
            && TerminateProcess(h, 1) == 0
            // 이미 끝나는 중이면 이 오류가 난다
            && GetLastError() == ERROR_ACCESS_DENIED
            && crate::pid_alive(pid);
        CloseHandle(h);
        if denied {
            return Outcome::Denied;
        }
    }
    if !force {
        close_windows(pid);
    }
    Outcome::Running
}

#[cfg(windows)]
fn close_windows(pid: u32) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    };
    use windows_sys::core::BOOL;

    unsafe extern "system" fn close(window: HWND, pid: LPARAM) -> BOOL {
        let mut owner = 0;
        // SAFETY: 열거하는 동안 받은 창 핸들이다. 닫힌 창이면 실패할 뿐이다.
        unsafe {
            GetWindowThreadProcessId(window, &mut owner);
            if owner == pid as u32 && IsWindowVisible(window) != 0 {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
        1
    }
    // SAFETY: 콜백은 이 호출 동안만 불리고 숫자 하나만 받는다.
    unsafe { EnumWindows(Some(close), pid as LPARAM) };
}

#[cfg(test)]
mod tests {
    use super::super::tests::proc;
    use super::*;

    #[test]
    fn the_app_and_what_started_it_are_guarded() {
        let mut items = [
            proc(1, 0, 1, "launchd"),
            proc(5, 1, 10, "desktop"),
            proc(6, 5, 11, "app-server"),
            proc(7, 6, 12, "claude"),
            proc(8, 1, 13, "WindowServer"),
            proc(9, 1, 13, "node"),
        ];
        guard(&mut items, 6);
        let kept: Vec<u32> = items.iter().filter(|p| p.guarded).map(|p| p.pid).collect();
        assert_eq!(kept, [1, 5, 6, 8]);
    }

    #[test]
    fn what_should_not_end_is_told_apart() {
        let mut items = [proc(4_000_001, 1, 100, "a"), proc(4_000_002, 1, 100, "b")];
        items[1].guarded = true;
        let of =
            |pid, started| end(&items, &[Target { pid, started }], true, true).unwrap()[0].outcome;
        assert_eq!(of(4_000_009, 100), Outcome::Gone);
        assert_eq!(of(4_000_001, 500), Outcome::Changed);
        assert_eq!(of(4_000_002, 100), Outcome::Guarded);
        // 목록을 읽은 뒤에 스스로 끝난 것
        assert_eq!(of(4_000_001, 100), Outcome::Gone);
    }
}
