//! 저장소 사본 · 압축 파일 · 고른 폴더에서 플러그인을 찾아 묶음으로 옮긴다. 셋 다 폴더로 만든 뒤 같은 길로 읽는다.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use tting_task_manager_base::{AppError, AppResult, vars};
use walkdir::WalkDir;

use crate::bundle::{MAX_UNPACKED, clean};
use crate::manifest::Manifest;
use crate::state;

const DEPTH: usize = 6;
const MAX_ENTRIES: usize = 50_000;
const SKIPPED: [&str; 3] = ["node_modules", "target", "__MACOSX"];
/// 묶음에 들어가는 것. 플러그인 레포 `scripts/lib.mjs` 의 `BUNDLE_ALLOW` 와 같다.
const BUNDLED: [&str; 10] = [
    "plugin.json",
    "bin",
    "ui",
    "skills",
    "locales",
    "scripts",
    "migrations",
    "LICENSE",
    "LICENSE.md",
    "NOTICE",
];

pub struct Found {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

/// 읽지 못한 `plugin.json` 과 그 까닭.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Problem {
    pub path: String,
    pub reason: String,
}

#[derive(Default)]
pub struct Scan {
    pub found: Vec<Found>,
    pub problems: Vec<Problem>,
}

fn unreadable(why: impl std::fmt::Display) -> AppError {
    let why = why.to_string();
    AppError::invalid(format!("plugin files: {why}")).keyed(
        "server.error.plugin_files_unreadable",
        "reason",
        why,
    )
}

fn too_large() -> AppError {
    AppError::invalid("too many files to look through")
        .with_key("server.error.plugin_files_too_large", Default::default())
}

/// `root` 와 그 아래에서 `plugin.json` 이 있는 폴더를 찾는다. 같은 id 가 또 나오면 앞의 것만 쓴다.
pub fn scan(root: &Path) -> AppResult<Scan> {
    let mut out = Scan::default();
    let mut walk = WalkDir::new(root)
        .max_depth(DEPTH)
        .sort_by_file_name()
        .into_iter();
    let mut seen = 0;
    while let Some(entry) = walk.next() {
        let Ok(entry) = entry else { continue };
        seen += 1;
        if seen > MAX_ENTRIES {
            return Err(too_large());
        }
        if !entry.file_type().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if entry.depth() > 0 && (name.starts_with('.') || SKIPPED.contains(&name.as_ref())) {
            walk.skip_current_dir();
            continue;
        }
        let dir = entry.path();
        if !dir.join("plugin.json").is_file() {
            continue;
        }
        walk.skip_current_dir();
        let mut problem = |reason: String| {
            let path = dir.strip_prefix(root).unwrap_or(dir).join("plugin.json");
            out.problems.push(Problem {
                path: path.to_string_lossy().replace('\\', "/"),
                reason,
            });
        };
        match state::read_manifest(dir) {
            Ok(m) if out.found.iter().any(|f| f.manifest.id == m.id) => {
                problem(format!("{} is already used in this place", m.id));
            }
            Ok(manifest) => out.found.push(Found {
                dir: dir.to_path_buf(),
                manifest,
            }),
            Err(e) => problem(e.to_string()),
        }
    }
    Ok(out)
}

/// 이 폴더만으로 돌아가는가: 서버가 없거나 실행 파일이 함께 있다.
pub fn runs_as_is(dir: &Path, m: &Manifest, platform: &str) -> bool {
    m.supports(platform)
        && m.server
            .as_ref()
            .is_none_or(|s| tting_task_manager_platform::plugin_bin(dir, &s.bin).is_file())
}

/// 찾은 플러그인을 묶음 모양으로 `dest` 에 옮긴다. 소스와 빌드 폴더는 두고 온다.
/// 링크는 옮기지 않는다: 묶음 밖의 파일이 플러그인이 읽는 자리로 들어온다.
/// 내용만 옮긴다: `fs::copy` 는 macOS 의 격리 표시까지 복사해 실행 파일이 켜지지 않는다.
pub fn take(found: &Found, dest: &Path) -> AppResult<()> {
    let r = take_into(found, dest);
    if r.is_err() {
        let _ = std::fs::remove_dir_all(dest);
    }
    r
}

fn take_into(found: &Found, dest: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dest).map_err(AppError::internal)?;
    let mut total = 0;
    for name in BUNDLED {
        for entry in WalkDir::new(found.dir.join(name)) {
            let Ok(entry) = entry else { continue };
            let rel = entry
                .path()
                .strip_prefix(&found.dir)
                .map_err(AppError::internal)?;
            let target = dest.join(rel);
            if entry.file_type().is_dir() {
                std::fs::create_dir_all(&target).map_err(AppError::internal)?;
            } else if entry.file_type().is_file() {
                total += entry.metadata().map_err(AppError::internal)?.len();
                if total > MAX_UNPACKED {
                    return Err(too_large());
                }
                let body = std::fs::read(entry.path()).map_err(AppError::internal)?;
                std::fs::write(&target, body).map_err(AppError::internal)?;
                if tting_task_manager_platform::is_executable_file(entry.path()) {
                    tting_task_manager_platform::set_executable(&target)
                        .map_err(AppError::internal)?;
                }
            }
        }
    }
    // Windows 에서 만든 zip 에는 실행 표시가 없다.
    if let Some(s) = &found.manifest.server {
        let bin = tting_task_manager_platform::plugin_bin(dest, &s.bin);
        if bin.is_file() {
            tting_task_manager_platform::set_executable(&bin).map_err(AppError::internal)?;
        }
    }
    Ok(())
}

/// zip · tar.gz 를 `dest` 에 푼다. 링크는 건너뛰고, 밖으로 나가는 경로와 500MB 초과는 거절한다.
pub fn extract(body: &[u8], dest: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dest).map_err(AppError::internal)?;
    let r = if body.starts_with(b"PK") {
        extract_zip(body, dest)
    } else if body.starts_with(&[0x1f, 0x8b]) {
        extract_tgz(body, dest)
    } else {
        Err(AppError::invalid("not a zip or tar.gz file")
            .with_key("server.error.plugin_file_kind", Default::default()))
    };
    if r.is_err() {
        let _ = std::fs::remove_dir_all(dest);
    }
    r
}

struct Out<'a> {
    dest: &'a Path,
    left: u64,
}

impl Out<'_> {
    fn write(&mut self, path: &Path, exec: bool, from: impl Read) -> AppResult<()> {
        let rel = clean(path).ok_or_else(|| unreadable(path.display()))?;
        if rel.as_os_str().is_empty() {
            return Ok(());
        }
        let target = self.dest.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(AppError::internal)?;
        }
        let mut file = std::fs::File::create(&target).map_err(AppError::internal)?;
        let n = std::io::copy(&mut from.take(self.left + 1), &mut file).map_err(unreadable)?;
        self.left = self.left.checked_sub(n).ok_or_else(too_large)?;
        if exec {
            tting_task_manager_platform::set_executable(&target).map_err(AppError::internal)?;
        }
        Ok(())
    }
}

fn extract_tgz(body: &[u8], dest: &Path) -> AppResult<()> {
    let mut out = Out {
        dest,
        left: MAX_UNPACKED,
    };
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(body));
    for entry in ar.entries().map_err(unreadable)? {
        let mut entry = entry.map_err(unreadable)?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().map_err(unreadable)?.into_owned();
        let exec = entry.header().mode().unwrap_or(0) & 0o111 != 0;
        out.write(&path, exec, &mut entry)?;
    }
    Ok(())
}

fn extract_zip(body: &[u8], dest: &Path) -> AppResult<()> {
    let mut out = Out {
        dest,
        left: MAX_UNPACKED,
    };
    let mut ar = zip::ZipArchive::new(Cursor::new(body)).map_err(unreadable)?;
    for i in 0..ar.len() {
        let entry = ar.by_index(i).map_err(unreadable)?;
        if !entry.is_file() {
            continue;
        }
        let path = PathBuf::from(entry.name().map_err(unreadable)?.replace('\\', "/"));
        let exec = entry.unix_mode().unwrap_or(0) & 0o111 != 0;
        out.write(&path, exec, entry)?;
    }
    Ok(())
}

/// 저장소에 함께 둔 `CHANGELOG.md` 의 `## <버전>` 글.
pub fn changelog(dir: &Path, version: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("CHANGELOG.md")).ok()?;
    let mut lines = text.lines().skip_while(|l| {
        !l.strip_prefix("## ").is_some_and(|h| {
            h.trim_start_matches(['v', '['])
                .strip_prefix(version)
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit() || c == '.'))
        })
    });
    lines.next()?;
    let body: Vec<&str> = lines.take_while(|l| !l.starts_with("## ")).collect();
    Some(body.join("\n").trim().to_string()).filter(|s| !s.is_empty())
}

pub fn no_plugin(place: &str, scan: &Scan) -> AppError {
    match scan.problems.first() {
        Some(p) => AppError::invalid(format!("{place}: {}: {}", p.path, p.reason)).with_key(
            "server.error.plugin_none_readable",
            vars(&[("path", &p.path), ("reason", &p.reason)]),
        ),
        None => AppError::not_found(format!("no plugin.json in {place}")).keyed(
            "server.error.plugin_none_found",
            "place",
            place.to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn manifest(id: &str) -> String {
        format!(
            r#"{{"id":"{id}","version":"0.1.0","manifestVersion":1,"name":"{id}","server":{{"bin":"bin/{id}"}}}}"#
        )
    }

    fn write(root: &Path, path: &str, body: &str) {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    fn zip_of(entries: &[(&str, &str, u32)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body, mode) in entries {
            let o = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
            if *mode == 0o120777 {
                w.add_symlink(*name, *body, o).unwrap();
            } else {
                w.start_file(*name, o).unwrap();
                w.write_all(body.as_bytes()).unwrap();
            }
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn finds_plugins_and_tells_the_ones_it_cannot_read() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "plugins/one/plugin.json", &manifest("one"));
        write(d.path(), "plugins/one/ui/plugin.json", "not looked at");
        write(d.path(), "plugins/two/plugin.json", "{");
        write(d.path(), "plugins/uno/plugin.json", &manifest("one"));
        write(d.path(), "node_modules/x/plugin.json", &manifest("x"));
        write(d.path(), ".claude-plugin/plugin.json", "{}");
        let s = scan(d.path()).unwrap();
        assert_eq!(s.found.len(), 1);
        assert_eq!(s.found[0].dir, d.path().join("plugins/one"));
        let paths: Vec<&str> = s.problems.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(
            paths,
            ["plugins/two/plugin.json", "plugins/uno/plugin.json"]
        );
    }

    #[test]
    fn takes_only_what_belongs_in_a_bundle() {
        let d = tempfile::tempdir().unwrap();
        let from = d.path().join("one");
        write(&from, "plugin.json", &manifest("one"));
        let bin = tting_task_manager_platform::plugin_bin(Path::new(""), "bin/one");
        write(&from, &bin.to_string_lossy(), "#!/bin/sh\n");
        write(&from, "ui/index.html", "<p>");
        write(&from, "src/main.rs", "fn main() {}");
        write(&from, ".env", "TOKEN=x");
        write(d.path(), "secret", "private");
        // Windows 는 권한이 없으면 링크를 만들지 못한다.
        let _ = tting_task_manager_platform::symlink_file(
            &d.path().join("secret"),
            &from.join("ui/secret"),
        );
        let s = scan(&from).unwrap();
        assert!(runs_as_is(&from, &s.found[0].manifest, "macos-arm64"));
        let dest = d.path().join("out");
        take(&s.found[0], &dest).unwrap();
        assert!(dest.join("ui/index.html").is_file());
        for left in ["src", ".env", "ui/secret"] {
            assert!(!dest.join(left).exists(), "{left}");
        }
        let marked = from.join(&bin);
        tting_task_manager_platform::set_executable(&marked).unwrap();
        assert_eq!(
            tting_task_manager_platform::is_executable_file(&dest.join(&bin)),
            tting_task_manager_platform::is_executable_file(&marked),
        );
    }

    #[test]
    fn reads_a_zip_with_an_outer_folder() {
        let d = tempfile::tempdir().unwrap();
        let body = zip_of(&[
            ("one/plugin.json", &manifest("one"), 0o644),
            ("one/bin/one", "#!/bin/sh\n", 0o755),
            ("one/ui/link", "/etc/passwd", 0o120777),
            ("__MACOSX/one/plugin.json", "junk", 0o644),
        ]);
        let dest = d.path().join("x");
        extract(&body, &dest).unwrap();
        assert!(!dest.join("one/ui/link").exists());
        let s = scan(&dest).unwrap();
        assert_eq!(s.found[0].manifest.id, "one");
        assert!(s.problems.is_empty());
    }

    #[test]
    fn refuses_paths_outside_and_other_files() {
        let d = tempfile::tempdir().unwrap();
        let dest = d.path().join("in/x");
        for bad in ["../evil", "/abs", "..\\evil"] {
            let e = extract(&zip_of(&[(bad, "x", 0o644)]), &dest).unwrap_err();
            assert_eq!(
                e.key(),
                Some("server.error.plugin_files_unreadable"),
                "{bad}"
            );
            assert!(!dest.exists());
        }
        assert!(!d.path().join("in/evil").exists());
        let e = extract(b"plain text", &dest).unwrap_err();
        assert_eq!(e.key(), Some("server.error.plugin_file_kind"));
    }

    #[test]
    fn reads_the_changes_of_one_version() {
        let d = tempfile::tempdir().unwrap();
        write(
            d.path(),
            "CHANGELOG.md",
            "# Changelog\n\n## 0.1.10\n\nTen.\n\n## [0.1.1] - 2026-12-01\n\n- One.\n- Two.\n\n## 0.1.0\n",
        );
        assert_eq!(changelog(d.path(), "0.1.1").unwrap(), "- One.\n- Two.");
        assert_eq!(changelog(d.path(), "0.1.10").unwrap(), "Ten.");
        assert_eq!(changelog(d.path(), "0.1.0"), None);
        assert_eq!(changelog(d.path(), "0.2.0"), None);
    }
}
