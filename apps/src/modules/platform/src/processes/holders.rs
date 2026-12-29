//! 파일이나 폴더를 열어 둔 프로세스 찾기. 다른 사용자의 프로세스가 연 것은 권한이 없어 보이지 않는다.

use std::path::Path;

use tting_task_manager_base::{AppError, AppResult};

/// 열어 둔 프로세스의 PID. 폴더면 그 안의 것까지 본다.
pub fn holders(path: &Path) -> AppResult<Vec<u32>> {
    let real = crate::canonicalize(path)
        .map_err(|e| AppError::not_found(format!("{}: {e}", path.display())))?;
    let mut pids = find(&real)?;
    pids.sort_unstable();
    pids.dedup();
    Ok(pids)
}

#[cfg(target_os = "macos")]
fn find(path: &Path) -> AppResult<Vec<u32>> {
    use std::ffi::{CStr, OsStr, c_int};
    use std::os::unix::ffi::OsStrExt;

    /// `sys/proc_info.h`
    const PROC_PIDFDVNODEPATHINFO: c_int = 2;

    #[repr(C)]
    struct OpenFile {
        flags: u32,
        status: u32,
        offset: i64,
        kind: i32,
        guard: u32,
        node: libc::vnode_info_path,
    }

    let is_it = |node: &libc::vnode_info_path| {
        // SAFETY: 커널이 0 으로 끝나는 경로를 채웠고, 처음에 모두 0 이었다.
        let at = unsafe { CStr::from_ptr(node.vip_path.as_ptr().cast()) };
        !at.is_empty() && Path::new(OsStr::from_bytes(at.to_bytes())).starts_with(path)
    };
    let mut pids = vec![0i32; 16 * 1024];
    let room = size_of_val(pids.as_slice()) as c_int;
    // SAFETY: 버퍼의 실제 크기를 함께 넘긴다.
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), room) };
    pids.truncate(n.max(0) as usize);

    let mut found = Vec::new();
    for pid in pids.into_iter().filter(|p| *p > 0) {
        // SAFETY: 값이 모두 0 이어도 되는 C 구조체다.
        let mut dirs: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
        let size = size_of_val(&dirs) as c_int;
        // SAFETY: 버퍼의 실제 크기를 함께 넘긴다.
        let got = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDVNODEPATHINFO,
                0,
                (&raw mut dirs).cast(),
                size,
            )
        };
        if got == size && is_it(&dirs.pvi_cdir) {
            found.push(pid as u32);
            continue;
        }
        // SAFETY: 널이면 필요한 크기만 돌려준다.
        let need =
            unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
        if need <= 0 {
            continue;
        }
        let empty = libc::proc_fdinfo {
            proc_fd: 0,
            proc_fdtype: 0,
        };
        let mut fds = vec![empty; need as usize / size_of::<libc::proc_fdinfo>()];
        let room = size_of_val(fds.as_slice()) as c_int;
        // SAFETY: 버퍼의 실제 크기를 함께 넘긴다.
        let got = unsafe {
            libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), room)
        };
        fds.truncate(got.max(0) as usize / size_of::<libc::proc_fdinfo>());
        let holds = fds
            .iter()
            .filter(|f| f.proc_fdtype == libc::PROX_FDTYPE_VNODE as u32)
            .any(|f| {
                // SAFETY: 값이 모두 0 이어도 되는 C 구조체다.
                let mut file: OpenFile = unsafe { std::mem::zeroed() };
                let size = size_of::<OpenFile>() as c_int;
                // SAFETY: 버퍼의 실제 크기를 함께 넘긴다.
                let got = unsafe {
                    libc::proc_pidfdinfo(
                        pid,
                        f.proc_fd,
                        PROC_PIDFDVNODEPATHINFO,
                        (&raw mut file).cast(),
                        size,
                    )
                };
                got == size && is_it(&file.node)
            });
        if holds {
            found.push(pid as u32);
        }
    }
    Ok(found)
}

#[cfg(target_os = "linux")]
fn find(path: &Path) -> AppResult<Vec<u32>> {
    let all = std::fs::read_dir("/proc").map_err(AppError::internal)?;
    let pids = all.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok());
    Ok(pids
        .filter(|pid| {
            let at = |link: std::path::PathBuf| {
                std::fs::read_link(link).is_ok_and(|to| to.starts_with(path))
            };
            let dir = Path::new("/proc").join(pid.to_string());
            at(dir.join("cwd"))
                || at(dir.join("exe"))
                || std::fs::read_dir(dir.join("fd"))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|e| at(e.path()))
        })
        .collect())
}

/// Windows 의 다시 시작 관리자. 설치 프로그램이 「이 파일을 쓰는 프로그램」을 찾을 때 쓰는 것이다. 파일만 받는다.
#[cfg(windows)]
fn find(path: &Path) -> AppResult<Vec<u32>> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
    use windows_sys::Win32::System::RestartManager::{
        CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
        RmStartSession,
    };

    /// 폴더 안에서 보는 파일의 수
    const FILES: usize = 2_000;

    struct Session(u32);
    impl Drop for Session {
        fn drop(&mut self) {
            // SAFETY: 이 값만 쥔 세션이다.
            unsafe { RmEndSession(self.0) };
        }
    }
    let check = |code: u32| match code {
        ERROR_SUCCESS => Ok(()),
        c => Err(AppError::internal(std::io::Error::from_raw_os_error(
            c as i32,
        ))),
    };

    let mut files = Vec::new();
    let mut dirs = Vec::new();
    if path.is_dir() {
        dirs.push(path.to_path_buf());
    } else {
        files.push(path.to_path_buf());
    }
    while let Some(dir) = dirs.pop().filter(|_| files.len() < FILES) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => dirs.push(e.path()),
                Ok(t) if t.is_file() && files.len() < FILES => files.push(e.path()),
                _ => {}
            }
        }
    }
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let wide: Vec<Vec<u16>> = files
        .iter()
        .map(|f| f.as_os_str().encode_wide().chain([0]).collect())
        .collect();
    let names: Vec<*const u16> = wide.iter().map(|w| w.as_ptr()).collect();

    let (mut id, mut key) = (0, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
    // SAFETY: 문서가 정한 길이의 버퍼를 넘긴다.
    check(unsafe { RmStartSession(&mut id, 0, key.as_mut_ptr()) })?;
    let session = Session(id);
    // SAFETY: `wide` 가 이 호출 동안 살아 있다.
    check(unsafe {
        RmRegisterResources(
            session.0,
            names.len() as u32,
            names.as_ptr(),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
        )
    })?;
    let mut room = 16u32;
    loop {
        // SAFETY: 값이 모두 0 이어도 되는 C 구조체다.
        let mut list: Vec<RM_PROCESS_INFO> = vec![unsafe { std::mem::zeroed() }; room as usize];
        let (mut need, mut got, mut why) = (0, room, 0);
        // SAFETY: 버퍼의 실제 칸 수를 함께 넘긴다.
        let code =
            unsafe { RmGetList(session.0, &mut need, &mut got, list.as_mut_ptr(), &mut why) };
        if code == ERROR_MORE_DATA && need > room {
            room = need + 8;
            continue;
        }
        check(code)?;
        list.truncate(got as usize);
        return Ok(list.iter().map(|p| p.Process.dwProcessId).collect());
    }
}
