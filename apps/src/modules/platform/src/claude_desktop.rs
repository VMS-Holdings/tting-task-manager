//! Claude 데스크탑 앱이 설정(`claude_desktop_config.json`)을 두는 폴더.

use std::path::{Path, PathBuf};

/// `home` 이 없으면 이 사용자의 실제 자리. Windows 는 설치 파일과 MSIX 의 자리가 달라 둘일 수 있다.
pub fn claude_desktop_dirs(home: Option<&Path>) -> Vec<PathBuf> {
    let base = |real: Option<PathBuf>, under: &str| match home {
        Some(h) => Some(h.join(under)),
        None => real,
    };
    let all = if cfg!(target_os = "macos") {
        [
            base(dirs::data_dir(), "Library/Application Support").map(|d| d.join("Claude")),
            None,
        ]
    } else if cfg!(windows) {
        let msix = base(dirs::data_local_dir(), "AppData/Local")
            .map(|d| d.join("Packages").join(super::desktop_app::CLAUDE_PACKAGE));
        [
            base(dirs::config_dir(), "AppData/Roaming").map(|d| d.join("Claude")),
            msix.filter(|p| p.is_dir())
                .map(|p| p.join("LocalCache").join("Roaming").join("Claude")),
        ]
    } else {
        [None, None]
    };
    let all: Vec<PathBuf> = all.into_iter().flatten().collect();
    let here: Vec<PathBuf> = all.iter().filter(|p| p.is_dir()).cloned().collect();
    if here.is_empty() {
        all.into_iter().next_back().into_iter().collect()
    } else {
        here
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_the_one_the_app_uses_on_this_os() {
        let tmp = tempfile::tempdir().unwrap();
        let at = || claude_desktop_dirs(Some(tmp.path()));
        if cfg!(target_os = "macos") {
            assert_eq!(
                at(),
                [tmp.path().join("Library/Application Support/Claude")]
            );
        } else if cfg!(windows) {
            let exe = tmp.path().join("AppData/Roaming").join("Claude");
            assert_eq!(at(), std::slice::from_ref(&exe));
            let package = tmp
                .path()
                .join("AppData/Local")
                .join("Packages")
                .join("Claude_pzs8sxrjxfjjc");
            std::fs::create_dir_all(&package).unwrap();
            let msix = package.join("LocalCache").join("Roaming").join("Claude");
            assert_eq!(at(), std::slice::from_ref(&msix));
            std::fs::create_dir_all(&exe).unwrap();
            std::fs::create_dir_all(&msix).unwrap();
            assert_eq!(at(), [exe, msix]);
        } else {
            assert!(at().is_empty());
        }
    }
}
