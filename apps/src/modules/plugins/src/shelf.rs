//! 등록한 저장소 하나의 플러그인 목록. 저장소의 `plugin.json` 과 릴리스 파일로 레지스트리와 같은 모양을 만든다.
//! 받은 것은 `~/.tting/plugins/.sources/<owner>/<name>/` 에 두고, 커밋이 그대로면 저장소를 다시 받지 않는다.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use tting_task_manager_base::{AppError, AppResult};

use crate::apps::Apps;
use crate::github::{Reader, Release};
use crate::locale::Messages;
use crate::registry::{ANY, Asset, Held, RegPlugin, RegVersion, Registry};
use crate::tree::{self, Found, Problem, Scan};

static BUNDLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([a-z][a-z0-9_]{1,40})-(\d+\.\d+\.\d+)-([a-z0-9-]+)\.(?:tar\.gz|tgz|zip)$")
        .unwrap()
});

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Index {
    sha: String,
    private: bool,
    releases: Vec<Release>,
}

pub struct Shelf {
    pub reg: Arc<Registry>,
    pub private: bool,
    pub problems: Vec<Problem>,
    pub read_at: DateTime<Utc>,
}

/// 저장소 사본을 두는 폴더. GitHub 은 이름의 대소문자를 가리지 않는다.
pub fn home(plugins: &Path, repo: &str) -> PathBuf {
    let mut p = plugins.join(".sources");
    p.extend(repo.to_ascii_lowercase().split('/'));
    p
}

pub struct Shape<'a> {
    pub platform: &'a str,
    /// 웹 주소의 앞부분 (`https://github.com`)
    pub web: &'a str,
}

/// 저장소를 읽어 목록을 만든다. `branch` 가 없으면 기본 브랜치.
pub async fn read(
    r: &Reader<'_>,
    branch: Option<&str>,
    home: &Path,
    shape: &Shape<'_>,
) -> AppResult<Shelf> {
    let info = r.info().await?;
    let sha = r.head(branch.unwrap_or(&info.default_branch)).await?;
    let releases = r.releases().await?;
    let tree = home.join("tree");
    let kept = load_index(home).is_some_and(|i| i.sha == sha) && tree.is_dir();
    if !kept {
        let body = r.archive(&sha).await?;
        let part = home.join(format!("part-{}", ulid::Ulid::new()));
        let to = part.clone();
        blocking(move || tree::extract(&body, &to)).await?;
        if tree.exists() {
            std::fs::remove_dir_all(&tree).map_err(AppError::internal)?;
        }
        std::fs::rename(&part, &tree).map_err(AppError::internal)?;
    }
    let index = Index {
        sha,
        private: info.private,
        releases,
    };
    std::fs::write(home.join("index.json"), serde_json::to_string(&index)?)
        .map_err(AppError::internal)?;
    build(r.repo, &index, home, shape, Utc::now()).await
}

/// 받아 둔 사본으로 만든다. 인터넷 없이 켰을 때 쓴다.
pub async fn kept(repo: &str, home: &Path, shape: &Shape<'_>) -> Option<Shelf> {
    let index = load_index(home)?;
    build(repo, &index, home, shape, DateTime::<Utc>::MIN_UTC)
        .await
        .ok()
}

fn load_index(home: &Path) -> Option<Index> {
    serde_json::from_slice(&std::fs::read(home.join("index.json")).ok()?).ok()
}

pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(AppError::internal)?
}

async fn build(
    repo: &str,
    index: &Index,
    home: &Path,
    shape: &Shape<'_>,
    read_at: DateTime<Utc>,
) -> AppResult<Shelf> {
    let tree = home.join("tree");
    let from = tree.clone();
    let Scan { found, problems } = blocking(move || tree::scan(&from)).await?;
    let bundles = bundles(&index.releases);
    let plugins = found
        .iter()
        .map(|f| plugin(repo, index, &tree, shape, f, bundles.get(&f.manifest.id)))
        .collect();
    // 받은 tar.gz 는 `owner-name-sha/` 폴더로 한 번 싸여 있다.
    let problems = problems
        .into_iter()
        .map(|p| Problem {
            path: p
                .path
                .split_once('/')
                .map_or(p.path.clone(), |(_, rest)| rest.to_string()),
            ..p
        })
        .collect();
    Ok(Shelf {
        reg: Arc::new(Registry {
            schema: 1,
            serial: 0,
            generated_at: String::new(),
            repo: repo.to_string(),
            plugins,
            delisted: vec![],
        }),
        private: index.private,
        problems,
        read_at,
    })
}

type Versions<'a> = BTreeMap<String, (&'a Release, BTreeMap<String, Asset>)>;

/// 릴리스 파일 이름 `<id>-<버전>-<플랫폼>.zip|tar.gz` 로 id · 버전마다 묶는다. 태그 이름은 보지 않는다.
fn bundles(releases: &[Release]) -> BTreeMap<String, Versions<'_>> {
    let mut out: BTreeMap<String, Versions> = BTreeMap::new();
    for r in releases.iter().filter(|r| !r.draft && !r.prerelease) {
        for a in &r.assets {
            let Some(c) = BUNDLE.captures(&a.name) else {
                continue;
            };
            let Some(sha256) = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")) else {
                continue;
            };
            out.entry(c[1].to_string())
                .or_default()
                .entry(c[2].to_string())
                .or_insert_with(|| (r, BTreeMap::new()))
                .1
                .entry(c[3].to_string())
                .or_insert_with(|| Asset {
                    url: String::new(),
                    sha256: sha256.to_string(),
                    size: a.size,
                    held: Some(Held::Release(a.id)),
                });
        }
    }
    out
}

fn plugin(
    repo: &str,
    index: &Index,
    tree: &Path,
    shape: &Shape<'_>,
    f: &Found,
    released: Option<&Versions<'_>>,
) -> RegPlugin {
    let m = &f.manifest;
    let version = |version: &str| RegVersion {
        version: version.to_string(),
        manifest_version: m.manifest_version,
        // 지난 버전이 요구하는 앱은 받아 봐야 안다. 설치할 때 그 묶음의 plugin.json 으로 본다.
        min_app_version: m.min_app_version.clone().filter(|_| version == m.version),
        apps: if version == m.version {
            m.apps.clone()
        } else {
            Apps::new()
        },
        released_at: None,
        notes: tree::changelog(&f.dir, version),
        assets: BTreeMap::new(),
        page: None,
    };
    let mut versions: BTreeMap<String, RegVersion> = released
        .into_iter()
        .flatten()
        .map(|(v, (r, assets))| {
            let body = r.body.clone().filter(|b| !b.trim().is_empty());
            let base = version(v);
            let one = RegVersion {
                released_at: r.published_at.clone(),
                notes: body.or(base.notes.clone()),
                assets: assets.clone(),
                page: Some(r.html_url.clone()),
                ..base
            };
            (v.clone(), one)
        })
        .collect();
    let ready = versions
        .get(&m.version)
        .is_some_and(|v| v.assets.contains_key(shape.platform) || v.assets.contains_key(ANY));
    if !ready && tree::runs_as_is(&f.dir, m, shape.platform) {
        let rel = f.dir.strip_prefix(tree).unwrap_or(&f.dir);
        let rel: Vec<_> = rel.components().skip(1).collect();
        let rel = rel.iter().collect::<PathBuf>();
        let rel = rel.to_string_lossy().replace('\\', "/");
        let v = versions.entry(m.version.clone()).or_insert_with(|| {
            let page = format!("{}/{repo}/tree/{}/{rel}", shape.web, index.sha);
            RegVersion {
                page: Some(page.trim_end_matches('/').to_string()),
                ..version(&m.version)
            }
        });
        v.assets.insert(
            shape.platform.to_string(),
            Asset {
                url: String::new(),
                sha256: String::new(),
                size: 0,
                held: Some(Held::Folder(f.dir.clone())),
            },
        );
    }
    let texts = |s: Option<&str>| -> BTreeMap<String, String> {
        let Some(s) = s else {
            return BTreeMap::new();
        };
        tting_task_manager_i18n::supported()
            .into_iter()
            .map(|l| (l.clone(), Messages::load(&f.dir, &l).text(s)))
            .collect()
    };
    RegPlugin {
        id: m.id.clone(),
        channel: m.channel.clone(),
        shelf: Some(m.category.clone()),
        tile: None,
        headline: BTreeMap::new(),
        // 만든 곳은 누구나 적을 수 있는 글이라 저장소 주소로 대신한다.
        publisher: None,
        name: texts(Some(&m.name)),
        description: texts(m.description.as_deref()),
        about: None,
        versions: versions.into_values().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, names: &[&str]) -> Release {
        Release {
            html_url: format!("https://github.com/acme/x/releases/tag/{tag}"),
            body: Some("From the release.".into()),
            published_at: Some("2026-12-30T00:00:00Z".into()),
            draft: false,
            prerelease: false,
            assets: names
                .iter()
                .enumerate()
                .map(|(i, n)| crate::github::ReleaseAsset {
                    id: i as u64 + 1,
                    name: n.to_string(),
                    size: 10,
                    digest: Some(format!("sha256:{:064}", i)),
                })
                .collect(),
        }
    }

    async fn shelf(files: &[(&str, &str)], releases: Vec<Release>) -> (tempfile::TempDir, Shelf) {
        let d = tempfile::tempdir().unwrap();
        for (path, body) in files {
            let p = d.path().join("tree/acme-x-abc").join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        }
        let index = Index {
            sha: "abc".into(),
            private: true,
            releases,
        };
        let shape = Shape {
            platform: "macos-arm64",
            web: "https://github.com",
        };
        let s = build("acme/x", &index, d.path(), &shape, Utc::now())
            .await
            .unwrap();
        (d, s)
    }

    const NATIVE: &str = r#"{"id":"one","version":"0.2.0","manifestVersion":1,"minAppVersion":"0.1.9","name":"$t:name",
        "publisher":"tting official","server":{"bin":"bin/one"},"platforms":["macos-arm64","windows-x64"]}"#;

    #[tokio::test]
    async fn versions_come_from_release_files() {
        let mut beta = release("next", &["one-0.3.0-macos-arm64.zip"]);
        beta.prerelease = true;
        let mut old = release("one-v0.1.0", &["one-0.1.0-any.zip"]);
        old.assets[0].digest = None;
        let (_d, s) = shelf(
            &[
                ("plugins/one/plugin.json", NATIVE),
                ("plugins/one/locales/en.json", r#"{"name":"One"}"#),
                ("plugins/one/locales/ko.json", r#"{"name":"하나"}"#),
                ("plugins/bad/plugin.json", "{"),
            ],
            vec![
                beta,
                release(
                    "any-tag",
                    &[
                        "one-0.2.0-macos-arm64.tar.gz",
                        "one.txt",
                        "two-0.1.0-any.zip",
                    ],
                ),
                old,
            ],
        )
        .await;
        assert_eq!(s.reg.plugins.len(), 1);
        let p = &s.reg.plugins[0];
        assert_eq!(
            (p.name["en"].as_str(), p.name["ko"].as_str()),
            ("One", "하나")
        );
        assert_eq!(p.publisher, None, "적은 이름을 믿지 않는다");
        let versions: Vec<&str> = p.versions.iter().map(|v| v.version.as_str()).collect();
        assert_eq!(versions, ["0.2.0"], "시험 판과 SHA-256 이 없는 파일은 뺀다");
        assert_eq!(p.versions[0].notes.as_deref(), Some("From the release."));
        assert_eq!(p.versions[0].min_app_version.as_deref(), Some("0.1.9"));
        assert_eq!(
            p.versions[0].assets["macos-arm64"].held,
            Some(Held::Release(1))
        );
        assert_eq!(s.problems[0].path, "plugins/bad/plugin.json");
    }

    #[tokio::test]
    async fn a_plugin_that_runs_as_it_is_needs_no_release() {
        let (d, s) = shelf(
            &[
                (
                    "plugin.json",
                    r#"{"id":"page","version":"1.0.0","manifestVersion":1,"name":"Page","ui":"ui/index.html"}"#,
                ),
                ("CHANGELOG.md", "## 1.0.0\n\nFirst.\n"),
            ],
            vec![],
        )
        .await;
        let v = &s.reg.plugins[0].versions[0];
        assert_eq!(v.notes.as_deref(), Some("First."));
        assert_eq!(
            v.page.as_deref(),
            Some("https://github.com/acme/x/tree/abc")
        );
        assert_eq!(
            v.assets["macos-arm64"].held,
            Some(Held::Folder(d.path().join("tree/acme-x-abc")))
        );
    }

    #[tokio::test]
    async fn a_program_without_a_release_cannot_be_installed_yet() {
        let (_d, s) = shelf(&[("plugin.json", NATIVE)], vec![]).await;
        assert!(s.reg.plugins[0].versions.is_empty());
    }
}
