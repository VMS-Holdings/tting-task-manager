//! 사용자의 파일을 다룰 때 OS 마다 다른 것: 같은 곳인지, 덮어쓰지 않고 옮기기, 링크 복사, 쓸 수 있는 이름.

use std::io;
use std::path::{Path, PathBuf};

/// Windows 의 `\\?\C:\…` 를 사람과 다른 프로그램이 읽는 `C:\…` 로 바꾼다.
pub fn plain_path(p: PathBuf) -> PathBuf {
    crate::without_verbatim_prefix(p, cfg!(windows))
}

/// `p` 가 `dir` 자신이거나 그 안에 있는가. 경로의 글자가 아니라 디스크의 같은 폴더인지로 본다:
/// macOS 의 `/System/Volumes/Data/Users` 와 `/Users`, Windows 의 `\\localhost\C$` 와 `C:\` 는 같은 곳이다.
pub fn is_within(p: &Path, dir: &Path) -> bool {
    p.starts_with(dir) || p.ancestors().any(|a| same_place(a, dir))
}

/// 두 경로가 디스크의 같은 파일 · 폴더인가. 링크는 따라가지 않는다. 하나라도 없으면 거짓이다.
pub fn same_place(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |p: &Path| std::fs::symlink_metadata(p).map(|m| (m.dev(), m.ino()));
        matches!((id(a), id(b)), (Ok(a), Ok(b)) if a == b)
    }
    #[cfg(windows)]
    {
        same_file::is_same_file(a, b).unwrap_or(false)
    }
}

/// 이름을 바꾸거나 옮긴다. `to` 가 있으면 덮어쓰지 않고 `AlreadyExists` 로 실패한다.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    match rename_exclusive(from, to) {
        // 이 방법을 모르는 파일 시스템(네트워크 · 외장 디스크 일부)
        Err(e)
            if e.kind() == io::ErrorKind::Unsupported
                || e.kind() == io::ErrorKind::InvalidInput =>
        {
            if std::fs::symlink_metadata(to).is_ok() {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            std::fs::rename(from, to)
        }
        r => r,
    }
}

#[cfg(unix)]
fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::from);
    let (from, to) = (c(from)?, c(to)?);
    #[cfg(target_os = "macos")]
    let rc = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(not(target_os = "macos"))]
    let rc = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let w = |p: &Path| -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (w(from), w(to));
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::MoveFileExW(from.as_ptr(), to.as_ptr(), 0)
    };
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// 링크가 가리키는 것이 아니라 링크 자체를 복사한다.
pub fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    let target = std::fs::read_link(from)?;
    #[cfg(windows)]
    if from.is_dir() {
        return std::os::windows::fs::symlink_dir(target, to);
    }
    crate::symlink_file(&target, to)
}

/// 이 OS 에서 파일 이름으로 쓸 수 있는가. Windows 는 `회의 10:30` 을 `회의 10` 이라는 빈 파일과 숨은 자료로 만든다.
pub fn valid_file_name(name: &str) -> bool {
    valid_name(name, cfg!(windows))
}

const NAME_MAX_BYTES: usize = 255;

fn valid_name(name: &str, windows: bool) -> bool {
    let common = !name.is_empty()
        && name != "."
        && name != ".."
        && name.len() <= NAME_MAX_BYTES
        && !name.contains(['/', '\\', '\0']);
    common && (!windows || valid_on_windows(name))
}

fn valid_on_windows(name: &str) -> bool {
    let bad = |c: char| c < ' ' || "<>:\"|?*".contains(c);
    if name.contains(bad) || name.ends_with(['.', ' ']) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = |p: &str| {
        stem.strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    };
    !(matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_never_replaces_what_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::write(&a, "a").unwrap();
        std::fs::write(&b, "b").unwrap();
        let err = rename_new(&a, &b).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b");
        rename_new(&a, &dir.path().join("c")).unwrap();
        assert!(!a.exists() && dir.path().join("c").exists());
        let gone = rename_new(&a, &dir.path().join("d")).unwrap_err();
        assert_eq!(gone.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_folder_is_recognised_by_what_it_is_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::canonicalize(dir.path()).unwrap();
        let inner = root.join("a/b");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::create_dir(root.join("c")).unwrap();
        assert!(is_within(&inner, &root.join("a")));
        assert!(is_within(&inner, &inner));
        assert!(!is_within(&root.join("a"), &inner));
        assert!(!is_within(&inner, &root.join("c")));
        // macOS 는 같은 폴더를 두 경로로 보여 준다
        let twin =
            Path::new("/System/Volumes/Data").join(inner.strip_prefix("/").unwrap_or(&inner));
        if twin.is_dir() {
            assert!(is_within(&twin, &root.join("a")));
            assert!(is_within(&inner, twin.parent().unwrap()));
        }
    }

    #[test]
    fn names_follow_the_rules_of_the_os() {
        for bad in ["", ".", "..", "a/b", "a\\b", "a\0"] {
            assert!(!valid_name(bad, false), "{bad:?}");
        }
        assert!(valid_name("회의 10:30.md", false));
        for bad in [
            "회의 10:30.md",
            "a?.txt",
            "end.",
            "end ",
            "NUL",
            "com1.txt",
            "aux .md",
        ] {
            assert!(!valid_name(bad, true), "{bad:?}");
        }
        for ok in ["회의 10시.md", "console.txt", "COM10.txt", ".env", "a.b.c"] {
            assert!(valid_name(ok, true), "{ok:?}");
        }
    }
}
