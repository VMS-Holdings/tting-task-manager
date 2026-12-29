//! 자리를 비운 사람이 폰에서 누르는 것: 화면 잠금 · 소리 · 프로그램 열기.

use std::path::{Path, PathBuf};
use std::process::Command;

use tting_task_manager_base::{AppError, AppResult};

use crate::process::prepare_command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Mute,
    Louder,
    Quieter,
}

#[cfg(unix)]
fn run(bin: &str, args: &[&str]) -> AppResult<()> {
    let mut cmd = Command::new(bin);
    cmd.args(args);
    prepare_command(&mut cmd);
    let failed = |why: String| AppError::unavailable(format!("{bin}: {why}"));
    let out = cmd.output().map_err(|e| failed(e.to_string()))?;
    if out.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&out.stderr);
    Err(failed(why.lines().next().unwrap_or("failed").to_string()))
}

#[cfg(target_os = "macos")]
mod os {
    use super::*;

    type LockScreen = unsafe extern "C" fn() -> i32;
    const LOGIN: &std::ffi::CStr =
        c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login";

    /// macOS 에는 화면을 바로 잠그는 공개 API 가 없다. 없어지면 `None` 이고 화면을 끄는 것으로 대신한다.
    pub(super) fn lock_now() -> Option<LockScreen> {
        // SAFETY: 널로 끝나는 고정 글자열만 준다. 돌려받은 자리는 null 인지 보고, 라이브러리는 닫지 않는다.
        unsafe {
            let lib = libc::dlopen(LOGIN.as_ptr(), libc::RTLD_LAZY);
            if lib.is_null() {
                return None;
            }
            let at = libc::dlsym(lib, c"SACLockScreenImmediate".as_ptr());
            (!at.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, LockScreen>(at))
        }
    }

    pub(super) fn lock() -> AppResult<()> {
        // SAFETY: 인자가 없는 C 함수다.
        if lock_now().is_some_and(|f| unsafe { f() } == 0) {
            return Ok(());
        }
        run("/usr/bin/pmset", &["displaysleepnow"])
    }

    pub(super) fn sound(s: Sound) -> AppResult<()> {
        let script = match s {
            Sound::Mute => "set volume output muted (not (output muted of (get volume settings)))",
            Sound::Louder => {
                "set volume output volume ((output volume of (get volume settings)) + 10)"
            }
            Sound::Quieter => {
                "set volume output volume ((output volume of (get volume settings)) - 10)"
            }
        };
        run("/usr/bin/osascript", &["-e", script])
    }

    pub(super) fn is_program(p: &Path) -> bool {
        p.extension().is_some_and(|e| e == "app") && p.is_dir()
    }

    pub(super) fn launch(p: &Path) -> AppResult<()> {
        run("/usr/bin/open", &["-a", &p.to_string_lossy()])
    }

    pub(super) const PICK: (&str, &[&str]) = (
        "/usr/bin/osascript",
        &["-e", "POSIX path of (choose application as alias)"],
    );
}

#[cfg(windows)]
mod os {
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        KEYEVENTF_KEYUP, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, keybd_event,
    };

    use super::*;

    /// 소리 키 한 번은 2% 다.
    const PRESSES: usize = 5;

    pub(super) fn lock() -> AppResult<()> {
        // SAFETY: 인자가 없다.
        if unsafe { LockWorkStation() } != 0 {
            return Ok(());
        }
        let why = std::io::Error::last_os_error();
        Err(AppError::unavailable(format!("LockWorkStation: {why}")))
    }

    pub(super) fn sound(s: Sound) -> AppResult<()> {
        let (key, times) = match s {
            Sound::Mute => (VK_VOLUME_MUTE, 1),
            Sound::Louder => (VK_VOLUME_UP, PRESSES),
            Sound::Quieter => (VK_VOLUME_DOWN, PRESSES),
        };
        for _ in 0..times {
            // SAFETY: 누르고 떼는 두 번뿐이고, 덧붙이는 값은 쓰지 않는다.
            unsafe {
                keybd_event(key as u8, 0, 0, 0);
                keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
            }
        }
        Ok(())
    }

    pub(super) fn is_program(p: &Path) -> bool {
        let known =
            |e: &std::ffi::OsStr| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("lnk");
        p.extension().is_some_and(known) && p.is_file()
    }

    pub(super) fn launch(p: &Path) -> AppResult<()> {
        open::that_detached(p).map_err(AppError::internal)
    }

    pub(super) const PICK: (&str, &[&str]) = (
        "powershell",
        &[
            "-NoProfile",
            "-Command",
            "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = '*.exe;*.lnk|*.exe;*.lnk'; $d.DereferenceLinks = $false; $d.InitialDirectory = [Environment]::GetFolderPath('CommonPrograms'); if ($d.ShowDialog() -eq 'OK') { $d.FileName }",
        ],
    );
}

#[cfg(not(any(target_os = "macos", windows)))]
mod os {
    use super::*;
    use crate::process::spawn_detached;

    pub(super) fn lock() -> AppResult<()> {
        run("loginctl", &["lock-session"]).or_else(|_| run("xdg-screensaver", &["lock"]))
    }

    pub(super) fn sound(s: Sound) -> AppResult<()> {
        const SINK: &str = "@DEFAULT_AUDIO_SINK@";
        const PULSE: &str = "@DEFAULT_SINK@";
        let (wp, pa): (&[&str], &[&str]) = match s {
            Sound::Mute => (
                &["set-mute", SINK, "toggle"],
                &["set-sink-mute", PULSE, "toggle"],
            ),
            Sound::Louder => (
                &["set-volume", "-l", "1.0", SINK, "10%+"],
                &["set-sink-volume", PULSE, "+10%"],
            ),
            Sound::Quieter => (
                &["set-volume", SINK, "10%-"],
                &["set-sink-volume", PULSE, "-10%"],
            ),
        };
        run("wpctl", wp).or_else(|_| run("pactl", pa))
    }

    fn is_entry(p: &Path) -> bool {
        p.extension().is_some_and(|e| e == "desktop") && p.is_file()
    }

    pub(super) fn is_program(p: &Path) -> bool {
        is_entry(p) || crate::is_executable_file(p)
    }

    pub(super) fn launch(p: &Path) -> AppResult<()> {
        let quiet = std::process::Stdio::null;
        let mut cmd = Command::new(if is_entry(p) { Path::new("gio") } else { p });
        if is_entry(p) {
            cmd.arg("launch").arg(p);
        }
        // 연 프로그램이 출력을 물려받으므로, 받아 두면 그 프로그램이 끝날 때까지 기다리게 된다
        cmd.stdin(quiet()).stdout(quiet()).stderr(quiet());
        let mut child = spawn_detached(&mut cmd).map_err(AppError::internal)?;
        if is_entry(p) && !child.wait().is_ok_and(|s| s.success()) {
            return Err(AppError::unavailable(format!("gio launch {}", p.display())));
        }
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    pub(super) const PICK: (&str, &[&str]) = (
        "zenity",
        &["--file-selection", "--filename=/usr/share/applications/"],
    );
}

pub fn lock_screen() -> AppResult<()> {
    os::lock()
}

pub fn change_sound(s: Sound) -> AppResult<()> {
    os::sound(s)
}

/// 열 수 있는 프로그램인가. macOS 는 `.app`, Windows 는 `.exe` · `.lnk`, Linux 는 `.desktop` 과 실행 파일.
pub fn is_program(p: &Path) -> bool {
    p.is_absolute() && os::is_program(p)
}

/// 인자 없이 연다.
pub fn launch_program(p: &Path) -> AppResult<()> {
    if !is_program(p) {
        return Err(AppError::not_found(format!("program {}", p.display())));
    }
    os::launch(p)
}

/// OS 의 프로그램 고르기 창. 고르지 않고 닫으면 `None`.
pub fn pick_program() -> Option<PathBuf> {
    let (bin, args) = os::PICK;
    let mut cmd = Command::new(bin);
    cmd.args(args);
    prepare_command(&mut cmd);
    let out = cmd.output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let path = path.strip_suffix('/').unwrap_or(&path);
    (out.status.success() && !path.is_empty()).then(|| PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_program_that_is_there_can_be_opened() {
        let tmp = tempfile::tempdir().unwrap();
        let at = |name: &str| tmp.path().join(name);
        std::fs::write(at("notes.txt"), "x").unwrap();
        std::fs::write(at("run.sh"), "#!/bin/sh\n").unwrap();
        for name in ["notes.txt", "run.sh", "gone.app", "gone.exe"] {
            assert!(!is_program(&at(name)), "{name}");
            assert!(launch_program(&at(name)).is_err(), "{name}");
        }
        assert!(!is_program(Path::new("figma.exe")));

        let app = if cfg!(target_os = "macos") {
            std::fs::create_dir(at("A.app")).unwrap();
            at("A.app")
        } else {
            let name = if cfg!(windows) { "A.EXE" } else { "a.desktop" };
            std::fs::write(at(name), "").unwrap();
            at(name)
        };
        assert!(is_program(&app));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_still_has_the_call_that_locks_the_screen() {
        assert!(os::lock_now().is_some());
    }
}
