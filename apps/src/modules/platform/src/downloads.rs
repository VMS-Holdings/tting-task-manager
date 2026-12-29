//! 사용자의 다운로드 폴더에 파일을 둔다.

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

const NAME_MAX: usize = 200;

/// OS 의 다운로드 폴더. 폴더가 없으면 `None`.
pub fn downloads_dir() -> Option<PathBuf> {
    dirs::download_dir().filter(|d| d.is_dir())
}

/// 파일 이름 한 칸만 남긴다. 경로 구분자 · 제어 문자 · Windows 가 막는 글자 · 앞뒤 점은 쓰지 않는다.
pub fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last
        .chars()
        .map(|c| match c {
            ':' | '<' | '>' | '"' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(NAME_MAX)
        .collect();
    let clean = clean.trim().trim_matches('.').to_string();
    if clean.is_empty() {
        "file".into()
    } else {
        clean
    }
}

/// `report.xlsx` → `report (2).xlsx`.
fn numbered(name: &str, n: usize) -> String {
    let p = Path::new(name);
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    match p.extension() {
        Some(ext) => format!("{stem} ({n}).{}", ext.to_string_lossy()),
        None => format!("{stem} ({n})"),
    }
}

/// 새 파일로 적는다. 이미 있는 파일은 덮지 않고 번호를 붙인다.
pub fn save_new(mut src: impl Read, dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let mut n = 1;
    let (to, mut out) = loop {
        let to = dir.join(if n == 1 {
            name.to_string()
        } else {
            numbered(name, n)
        });
        let new = std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(&to);
        match new {
            Ok(f) => break (to, f),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    };
    if let Err(e) = std::io::copy(&mut src, &mut out) {
        drop(out);
        let _ = std::fs::remove_file(&to);
        return Err(e);
    }
    Ok(to)
}

/// 바깥에서 받은 파일이라고 표시한다. 실행 파일이면 OS 가 열기 전에 묻는다.
#[cfg(target_os = "macos")]
pub fn mark_from_outside(path: &Path) -> std::io::Result<()> {
    use std::io::Error;
    use std::os::unix::ffi::OsStrExt;
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let value = format!("0083;{at:08x};tting-task-manager;");
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|e| Error::new(ErrorKind::InvalidInput, e))?;
    // SAFETY: 두 이름은 NUL 로 끝나고, 값의 길이는 `value` 의 길이다.
    let done = unsafe {
        libc::setxattr(
            path.as_ptr(),
            c"com.apple.quarantine".as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    if done == 0 {
        Ok(())
    } else {
        Err(Error::last_os_error())
    }
}

#[cfg(windows)]
pub fn mark_from_outside(path: &Path) -> std::io::Result<()> {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n")
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn mark_from_outside(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_plain_file_name() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\a\\b.txt"), "b.txt");
        assert_eq!(safe_name("보고서 v2.pdf"), "보고서 v2.pdf");
        assert_eq!(safe_name("Q1: why?.pdf"), "Q1_ why_.pdf");
        assert_eq!(safe_name(".."), "file");
        assert_eq!(safe_name("a\nb"), "a_b");
    }

    #[test]
    fn numbers_go_before_the_extension() {
        assert_eq!(
            numbered("발주서_20261226.xlsx", 2),
            "발주서_20261226 (2).xlsx"
        );
        assert_eq!(numbered("README", 3), "README (3)");
    }

    #[test]
    fn never_overwrites_and_keeps_counting() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("Downloads");
        for body in ["one", "two", "three"] {
            let to = save_new(body.as_bytes(), &dir, "a.csv").unwrap();
            mark_from_outside(&to).unwrap();
        }
        let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
        assert_eq!(read("a.csv"), "one");
        assert_eq!(read("a (2).csv"), "two");
        assert_eq!(read("a (3).csv"), "three");
    }
}
