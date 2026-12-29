//! 천천히 돌리기: 다른 일이 없을 때만 CPU 를 받게 한다.

use std::io::Error;

use tting_task_manager_base::{AppError, AppResult};

use super::{Target, same, started};

/// 한 번 늦추면 일반 사용자는 되돌리지 못한다. Linux 는 nice 값을 다시 올리는 데 관리자 권한이 든다.
pub const SLOW_STICKS: bool = cfg!(target_os = "linux");

pub fn is_slow(pid: u32) -> AppResult<bool> {
    #[cfg(target_os = "macos")]
    {
        const BACKGROUND: i32 = 4;
        Ok(super::ps::priority(pid)?.is_some_and(|p| p <= BACKGROUND))
    }
    #[cfg(target_os = "linux")]
    {
        // SAFETY: getpriority(2) 는 읽기만 한다. 없는 프로세스면 -1 이다.
        Ok(unsafe { libc::getpriority(libc::PRIO_PROCESS, pid) } >= NICE)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetPriorityClass, IDLE_PRIORITY_CLASS, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        let Some(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)? else {
            return Ok(false);
        };
        // SAFETY: 살아 있는 핸들이다.
        Ok(unsafe { GetPriorityClass(h.0) } == IDLE_PRIORITY_CLASS)
    }
}

/// 바꾼 것의 수. 그새 끝난 것과 PID 가 바뀐 것은 건너뛴다.
pub fn set_slow(targets: &[Target], on: bool) -> AppResult<usize> {
    if !on && SLOW_STICKS {
        return Err(AppError::forbidden(
            "this system does not let a process go back to its speed until it is started again",
        ));
    }
    let mut n = 0;
    for t in targets {
        if started(t.pid)?.is_some_and(|at| same(at, t.started)) && set(t.pid, on)? {
            n += 1;
        }
    }
    Ok(n)
}

fn refused(e: &Error) -> AppError {
    AppError::forbidden(format!(
        "this process belongs to the system or another user: {e}"
    ))
}

#[cfg(target_os = "macos")]
fn set(pid: u32, on: bool) -> AppResult<bool> {
    let to = if on { libc::PRIO_DARWIN_BG } else { 0 };
    // SAFETY: setpriority(2) 는 숫자만 받는다.
    answer(unsafe { libc::setpriority(libc::PRIO_DARWIN_PROCESS, pid, to) })
}

#[cfg(target_os = "linux")]
const NICE: i32 = 10;

/// Linux 의 nice 는 스레드마다 따로다.
#[cfg(target_os = "linux")]
fn set(pid: u32, _on: bool) -> AppResult<bool> {
    let Ok(threads) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
        return Ok(false);
    };
    let mut any = false;
    for id in threads.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()) {
        // SAFETY: setpriority(2) 는 숫자만 받는다.
        any |= answer(unsafe { libc::setpriority(libc::PRIO_PROCESS, id, NICE) })?;
    }
    Ok(any)
}

#[cfg(unix)]
fn answer(code: i32) -> AppResult<bool> {
    if code == 0 {
        return Ok(true);
    }
    let e = Error::last_os_error();
    match e.raw_os_error() {
        Some(libc::ESRCH) => Ok(false),
        _ => Err(refused(&e)),
    }
}

#[cfg(windows)]
struct Handle(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: 이 값만 쥔 핸들이다.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(windows)]
fn open(pid: u32, access: u32) -> AppResult<Option<Handle>> {
    use windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER;
    // SAFETY: 실패하면 널이고, 얻은 핸들은 Drop 이 닫는다.
    let h = unsafe { windows_sys::Win32::System::Threading::OpenProcess(access, 0, pid) };
    if !h.is_null() {
        return Ok(Some(Handle(h)));
    }
    let e = Error::last_os_error();
    if e.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
        return Ok(None);
    }
    Err(refused(&e))
}

/// 작업 관리자의 「효율성 모드」와 같다: 가장 낮은 우선순위 + 전기를 아끼는 속도.
#[cfg(windows)]
fn set(pid: u32, on: bool) -> AppResult<bool> {
    use windows_sys::Win32::System::Threading::{
        IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        PROCESS_SET_INFORMATION, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
    };
    let Some(h) = open(pid, PROCESS_SET_INFORMATION)? else {
        return Ok(false);
    };
    let class = if on {
        IDLE_PRIORITY_CLASS
    } else {
        NORMAL_PRIORITY_CLASS
    };
    let speed = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // 끌 때는 정하지 않은 것으로 돌려 Windows 가 알아서 하게 한다
        ControlMask: if on { speed } else { 0 },
        StateMask: if on { speed } else { 0 },
    };
    // SAFETY: 살아 있는 핸들과, 크기를 함께 적은 지역 값만 넘긴다.
    unsafe {
        if SetPriorityClass(h.0, class) == 0 {
            return Err(refused(&Error::last_os_error()));
        }
        // 이 기능이 없는 옛 Windows 10 에서는 실패한다. 우선순위는 이미 낮췄다
        SetProcessInformation(
            h.0,
            ProcessPowerThrottling,
            (&raw const state).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
    }
    Ok(true)
}
