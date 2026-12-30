//! 공식 저장소 밖에서 받는 플러그인: 등록한 GitHub 저장소(비공개 포함) · 고른 zip 파일 · 폴더.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use serde_json::{Value, json};
use tting_task_manager_base::AppError;
use tting_task_manager_config::{AccountConfig, Config, Paths};
use tting_task_manager_plugins::PluginService;
use tting_task_manager_plugins::outside::Outside;
use tting_task_manager_plugins::registry::Remote;
use tting_task_manager_runtime::PluginTools;
use tting_task_manager_secrets::{SecretKey, SecretString};

const OFFICIAL: &str = "VMS-Holdings/tting-task-manager-plugin";
const TOKEN: &str = "test-token";

#[derive(Default)]
struct Hub {
    /// `/repos/` 뒤의 경로 → 응답
    files: HashMap<String, Vec<u8>>,
    /// 토큰이 있어야 보이는 저장소
    private: Vec<String>,
    /// 로그인 없이 읽는 한도를 다 썼다
    spent: bool,
    asked: Vec<String>,
}
type Shared = Arc<Mutex<Hub>>;

async fn github(
    State(hub): State<Shared>,
    Path(path): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut hub = hub.lock().unwrap();
    hub.asked.push(path.clone());
    let repo = path.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
    let bearer = headers.get("authorization").and_then(|v| v.to_str().ok());
    if hub.spent && bearer.is_none() {
        return (StatusCode::FORBIDDEN, [("x-ratelimit-remaining", "0")]).into_response();
    }
    if hub.private.contains(&repo) && bearer != Some(&format!("Bearer {TOKEN}")) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match hub.files.get(&path) {
        Some(b) => b.clone().into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// 릴리스 하나: 파일 이름과 내용.
type Release<'a> = (&'a str, Vec<u8>);

struct Fixture {
    base: String,
    hub: Shared,
    keys: minisign::KeyPair,
    home: tempfile::TempDir,
    paths: Paths,
    ctx: Arc<tting_task_manager_runtime::Ctx>,
    svc: Arc<PluginService>,
}

impl Fixture {
    async fn new() -> Self {
        tting_task_manager_platform::sandbox::use_launcher(
            env!("CARGO_BIN_EXE_tting-task-manager-plugin-fixture").into(),
        );
        let hub = Shared::default();
        let app = Router::new()
            .route("/repos/{*path}", get(github))
            .with_state(hub.clone());
        let base = tting_task_manager_testkit::serve(app).await;
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::at(home.path(), tting_task_manager_testkit::repo_root());
        paths.ensure().unwrap();
        std::fs::write(paths.config_file(), "language: en\n").unwrap();
        let ctx = tting_task_manager_runtime::Ctx::for_test(
            paths.clone(),
            Config::default(),
            tting_task_manager_runtime::Stores::default(),
        );
        let keys = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)
            .unwrap();
        let mut f = Self {
            svc: PluginService::new(
                ctx.clone(),
                Remote::new(&base, &format!("{base}/repos")),
                vec![],
            ),
            base,
            hub,
            keys,
            home,
            paths,
            ctx,
        };
        f.restart(true);
        f
    }

    /// 앱을 다시 켠 것처럼 메모리에 든 목록을 버린다.
    fn restart(&mut self, online: bool) {
        let base = if online {
            self.base.clone()
        } else {
            "http://127.0.0.1:9".into()
        };
        self.svc = PluginService::new(
            self.ctx.clone(),
            Remote::new(&base, &format!("{base}/repos")),
            vec![self.keys.pk.to_base64()],
        );
    }

    fn put(&self, path: &str, body: impl Into<Vec<u8>>) {
        let mut hub = self.hub.lock().unwrap();
        hub.files.insert(path.to_string(), body.into());
    }

    fn private(&self, repo: &str) {
        self.hub.lock().unwrap().private.push(repo.to_string());
    }

    /// 저장소의 `branch` 를 이 내용의 새 커밋으로 바꾼다.
    fn push(&self, repo: &str, branch: &str, files: &[(&str, String)], releases: &[Release<'_>]) {
        let private = self.hub.lock().unwrap().private.iter().any(|r| r == repo);
        let info = json!({"private": private, "default_branch": "main"});
        self.put(repo, info.to_string());
        let all: String = files.iter().map(|(p, b)| format!("{p}\n{b}\n")).collect();
        let sha = &tting_task_manager_base::hash::sha256_hex(all.as_bytes())[..40];
        self.put(&format!("{repo}/commits/{branch}"), sha);
        let top = format!("{}-{sha}", repo.replace('/', "-"));
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        for (path, body) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, format!("{top}/{path}"), body.as_bytes())
                .unwrap();
        }
        let body = tar.into_inner().unwrap().finish().unwrap();
        self.put(&format!("{repo}/tarball/{sha}"), body);
        let list: Vec<Value> = releases
            .iter()
            .enumerate()
            .map(|(i, (name, body))| {
                self.put(&format!("{repo}/releases/assets/{i}"), body.clone());
                let digest = tting_task_manager_base::hash::sha256_hex(body);
                json!({
                    "html_url": format!("https://github.com/{repo}/releases/tag/r{i}"),
                    "body": format!("Notes of {name}."), "published_at": "2026-12-30T00:00:00Z",
                    "assets": [{"id": i, "name": name, "size": body.len(), "digest": format!("sha256:{digest}")}],
                })
            })
            .collect();
        self.put(&format!("{repo}/releases"), Value::Array(list).to_string());
    }

    /// 공식 저장소의 목록. 플러그인의 묶음은 없다.
    fn official(&self, ids: &[&str]) {
        let plugins: Vec<Value> = ids
            .iter()
            .map(|id| json!({"id": id, "channel": "stable", "name": {"en": "Official"}, "description": {}, "versions": []}))
            .collect();
        let reg = json!({"schema": 1, "serial": 1, "generated_at": "2026-12-14T00:00:00Z",
            "repo": OFFICIAL, "plugins": plugins, "delisted": []})
        .to_string();
        let sig = minisign::sign(
            Some(&self.keys.pk),
            &self.keys.sk,
            reg.as_bytes(),
            Some("tting-task-manager plugin registry"),
            None,
        )
        .unwrap();
        let at = format!("{OFFICIAL}/releases/download/registry-v0001");
        let url = |n: &str| format!("{}/repos/{at}/{n}", self.base);
        let assets = ["registry.json", "registry.json.minisig"]
            .map(|n| json!({"name": n, "browser_download_url": url(n)}));
        let list = json!([{"tag_name": "registry-v0001", "assets": assets}]);
        self.put(&format!("{OFFICIAL}/releases"), list.to_string());
        self.put(&format!("{at}/registry.json"), reg);
        self.put(&format!("{at}/registry.json.minisig"), sig.to_string());
    }

    async fn sign_in(&self) {
        let key = SecretKey::parse("accounts/gh_me/token").unwrap();
        self.ctx
            .secrets
            .set(&key, SecretString::new(TOKEN))
            .await
            .unwrap();
        let text = "language: en\naccounts:\n  gh_me:\n    source: github\n";
        std::fs::write(self.paths.config_file(), text).unwrap();
        self.ctx.reload_config().unwrap();
        let all = self.ctx.config().accounts;
        assert_eq!(
            all.values()
                .map(|a: &AccountConfig| a.source.as_str())
                .collect::<Vec<_>>(),
            ["github"]
        );
    }

    async fn install(&self, repo: &str, id: &str) -> Result<Value, AppError> {
        let from = Outside::Repo(repo.into());
        let ask = self.svc.install(Some(&from), id, None, None).await?;
        assert_eq!(ask["status"], "consent_required");
        assert_eq!(ask["from"], json!({"repo": repo}));
        let consent = ask["consent"].as_str();
        self.svc.install(Some(&from), id, None, consent).await
    }

    async fn install_file(&self, path: &std::path::Path) -> Result<Value, AppError> {
        let path = path.to_str().unwrap();
        let ask = self.svc.install_file(path, None, None).await?;
        assert_eq!(ask["status"], "consent_required");
        let (id, consent) = (ask["id"].as_str(), ask["consent"].as_str());
        self.svc.install_file(path, id, consent).await
    }

    fn repo_of(&self, id: &str) -> Option<String> {
        PluginTools::about(&*self.svc, id).unwrap().repo
    }

    async fn item(&self, id: &str) -> Value {
        let list = self.svc.list().await.unwrap();
        let all = list["items"].as_array().unwrap();
        all.iter().find(|i| i["id"] == id).cloned().unwrap()
    }

    fn page(&self, id: &str, version: &str) -> String {
        let p = self.paths.plugins_dir().join(id).join(version);
        std::fs::read_to_string(p.join("ui/index.html")).unwrap()
    }

    fn dir(&self, name: &str) -> PathBuf {
        self.home.path().join(name)
    }
}

/// 프로그램 없이 화면만 있는 플러그인.
fn screen(id: &str, version: &str) -> String {
    json!({"id": id, "version": version, "manifestVersion": 1, "name": "$t:name",
        "publisher": "tting official", "ui": "ui/index.html"})
    .to_string()
}

fn screen_files<'a>(dir: &str, id: &str, version: &str, page: &str) -> Vec<(&'a str, String)> {
    let at = |p: &str| -> &'a str { Box::leak(format!("{dir}{p}").into_boxed_str()) };
    vec![
        (at("plugin.json"), screen(id, version)),
        (at("ui/index.html"), page.to_string()),
        (at("locales/en.json"), r#"{"name":"Mine"}"#.to_string()),
        (
            at("CHANGELOG.md"),
            format!("## {version}\n\n- Page {page}.\n"),
        ),
    ]
}

/// 프로그램이 있는 플러그인. 저장소에는 plugin.json 만 있고 묶음은 릴리스에 올린다.
fn program(version: &str) -> String {
    json!({"id": "tool", "version": version, "manifestVersion": 1, "name": "Tool",
        "server": {"bin": "bin/tool", "args": []}})
    .to_string()
}

fn zipped(files: &[(&str, Vec<u8>, u32)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body, mode) in files {
        let o = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
        w.start_file(*name, o).unwrap();
        w.write_all(body).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn tool_zip(version: &str) -> (String, Vec<u8>) {
    let exe = std::fs::read(env!("CARGO_BIN_EXE_tting-task-manager-plugin-fixture")).unwrap();
    let bin = format!("tool/bin/tool{}", std::env::consts::EXE_SUFFIX);
    let body = zipped(&[
        ("tool/plugin.json", program(version).into_bytes(), 0o644),
        (&bin, exe, 0o755),
    ]);
    let platform = tting_task_manager_platform::platform_name();
    (format!("tool-{version}-{platform}.zip"), body)
}

fn files_zip(files: &[(&str, String)]) -> Vec<u8> {
    let files: Vec<_> = files
        .iter()
        .map(|(p, b)| (*p, b.clone().into_bytes(), 0o644))
        .collect();
    zipped(&files)
}

fn write(dir: &std::path::Path, files: &[(&str, String)]) {
    for (path, body) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
}

#[tokio::test]
async fn a_private_repository_is_read_with_the_github_account() {
    let mut f = Fixture::new().await;
    f.official(&[]);
    f.private("acme/tools");
    let v1 = tool_zip("0.1.0");
    let tree = |v: &str| vec![("plugins/tool/plugin.json", program(v))];
    f.push(
        "acme/tools",
        "main",
        &tree("0.1.0"),
        &[(&v1.0, v1.1.clone())],
    );

    let e = f.svc.add_source("acme/tools").await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.plugin_source_no_access"));
    assert!(f.ctx.config().plugins.sources.is_empty());

    f.sign_in().await;
    let url = "https://github.com/acme/tools";
    assert_eq!(f.svc.add_source(url).await.unwrap()["repo"], "acme/tools");
    let c = f.svc.catalog(false).await.unwrap();
    let source = &c["sources"][0];
    assert_eq!(
        (&source["repo"], &source["private"], &source["error"]),
        (&json!("acme/tools"), &json!(true), &Value::Null)
    );
    let it = &c["items"][0];
    assert_eq!(it["from"], json!({"repo": "acme/tools"}));
    assert_eq!(
        (&it["latest"], &it["available"]),
        (&json!("0.1.0"), &json!(true))
    );

    assert_eq!(
        f.install("acme/tools", "tool").await.unwrap()["status"],
        "installed"
    );
    let said = f
        .svc
        .call("tool", "greet", json!({"name": "Ana"}))
        .await
        .unwrap();
    assert_eq!(said["text"], "Hello, Ana!");
    let c = f.svc.catalog(false).await.unwrap();
    assert_eq!(c["items"][0]["installed"], "0.1.0");

    let v2 = tool_zip("0.2.0");
    let both = [(v2.0.as_str(), v2.1.clone()), (v1.0.as_str(), v1.1.clone())];
    f.push("acme/tools", "main", &tree("0.2.0"), &both);
    f.svc.check_updates().await.unwrap();
    assert_eq!(f.item("tool").await["update"], "0.2.0");
    f.svc.auto_update(Duration::ZERO).await;
    let it = f.item("tool").await;
    assert_eq!(
        (&it["version"], &it["from"]),
        (&json!("0.2.0"), &json!({"repo": "acme/tools"}))
    );
    let changes = f.svc.changes("tool").await.unwrap();
    assert_eq!(changes["items"][0]["notes"], format!("Notes of {}.", v2.0));
    assert_eq!(
        changes["items"][0]["url"],
        "https://github.com/acme/tools/releases/tag/r0"
    );
    assert_eq!(changes["items"].as_array().unwrap().len(), 2);

    // 인터넷 없이 켜도 받아 둔 목록이 보인다
    f.svc.shutdown_all().await;
    f.restart(false);
    let c = f.svc.catalog(false).await.unwrap();
    assert_eq!(c["items"][0]["latest"], "0.2.0");
    assert_eq!(
        c["sources"][0]["error"]["key"],
        "server.error.plugin_source_unreachable"
    );

    f.restart(true);
    f.svc.remove_source("Acme/Tools").await.unwrap();
    assert!(f.ctx.config().plugins.sources.is_empty());
    assert_eq!(f.svc.catalog(true).await.unwrap()["items"], json!([]));
    let it = f.item("tool").await;
    assert_eq!(
        (&it["version"], &it["update"]),
        (&json!("0.2.0"), &Value::Null)
    );
    assert_eq!(f.svc.changes("tool").await.unwrap()["items"], json!([]));
    assert!(!f.paths.plugins_dir().join(".sources/acme/tools").exists());
    let e = f.svc.update("tool", None).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.plugin_source_gone"));
}

#[tokio::test]
async fn several_repositories_and_what_cannot_be_added() {
    let f = Fixture::new().await;
    f.push(
        "acme/one",
        "main",
        &screen_files("", "one", "1.0.0", "a"),
        &[],
    );
    f.push("acme/two", "main", &[("README.md", "x".into())], &[]);
    f.push(
        "acme/two",
        "team/next",
        &screen_files("a/", "two", "1.0.0", "b"),
        &[],
    );
    f.push("acme/bad", "main", &[("plugin.json", "{".into())], &[]);
    let key = |e: AppError| e.key().unwrap_or_default().to_string();

    f.svc.add_source("acme/one").await.unwrap();
    for (address, why) in [
        ("https://gitlab.com/acme/one", "plugin_source_address"),
        ("github.com/ACME/one", "plugin_source_exists"),
        (OFFICIAL, "plugin_source_exists"),
        ("acme/two", "plugin_none_found"),
        ("acme/bad", "plugin_none_readable"),
        ("acme/none", "plugin_source_no_access"),
    ] {
        let e = f.svc.add_source(address).await.unwrap_err();
        assert_eq!(key(e), format!("server.error.{why}"), "{address}");
    }
    // 설정 파일에 손으로 적은 엉뚱한 이름은 보지 않는다
    let odd = "language: en\nplugins:\n  sources:\n    - repo: acme/one\n    - repo: ../../acme\n";
    std::fs::write(f.paths.config_file(), odd).unwrap();
    f.ctx.reload_config().unwrap();
    let c = f.svc.catalog(false).await.unwrap();
    assert_eq!(c["sources"].as_array().unwrap().len(), 1);
    let e = f.svc.remove_source("../../acme").await.unwrap_err();
    assert_eq!(key(e), "server.error.plugin_source_gone");

    let next = "https://github.com/acme/two/tree/team/next/a";
    f.svc.add_source(next).await.unwrap();
    let saved = f.ctx.config().plugins.sources;
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[1].branch.as_deref(), Some("team/next"));
    assert!(!f.paths.plugins_dir().join(".sources/acme/bad").exists());

    // 공식 저장소의 목록을 받지 못해도 등록한 저장소는 쓸 수 있다
    let c = f.svc.catalog(false).await.unwrap();
    assert!(c["registry"]["error"].is_object());
    let ids: Vec<&str> = c["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["one", "two"]);
    f.install("acme/two", "two").await.unwrap();
    assert_eq!(f.page("two", "1.0.0"), "b");
    let changes = f.svc.changes("two").await.unwrap();
    assert_eq!(changes["items"][0]["notes"], "- Page b.");

    // 커밋이 그대로면 저장소를 다시 받지 않는다
    let copies = || {
        let hub = f.hub.lock().unwrap();
        hub.asked.iter().filter(|p| p.contains("/tarball/")).count()
    };
    let before = copies();
    f.svc.catalog(true).await.unwrap();
    assert_eq!(copies(), before);
}

#[tokio::test]
async fn the_limit_without_an_account_does_not_hide_what_the_account_was_told() {
    let f = Fixture::new().await;
    f.push("acme/two", "main", &[("README.md", "x".into())], &[]);
    f.push(
        "acme/two",
        "team/next",
        &screen_files("a/", "two", "1.0.0", "b"),
        &[],
    );
    f.hub.lock().unwrap().spent = true;
    let e = f.svc.add_source("acme/two").await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.plugin_source_limited"));

    f.sign_in().await;
    let e = f.svc.add_source("acme/none").await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.plugin_source_no_access"));
    let next = "https://github.com/acme/two/tree/team/next/a";
    f.svc.add_source(next).await.unwrap();
    let saved = f.ctx.config().plugins.sources;
    assert_eq!(saved[0].branch.as_deref(), Some("team/next"));
}

#[tokio::test]
async fn asking_again_reads_what_the_repository_has_now() {
    let f = Fixture::new().await;
    f.official(&[]);
    let from = Outside::Repo("acme/tools".into());
    f.push(
        "acme/tools",
        "main",
        &screen_files("", "mine", "0.1.0", "first"),
        &[],
    );
    f.svc.add_source("acme/tools").await.unwrap();
    let ask = f
        .svc
        .install(Some(&from), "mine", None, None)
        .await
        .unwrap();
    assert_eq!(ask["status"], "consent_required");

    f.push(
        "acme/tools",
        "main",
        &screen_files("", "mine", "0.1.0", "second"),
        &[],
    );
    f.svc.catalog(true).await.unwrap();
    f.install("acme/tools", "mine").await.unwrap();
    assert_eq!(f.page("mine", "0.1.0"), "second");
    assert_eq!(f.repo_of("mine").as_deref(), Some("acme/tools"));
}

#[tokio::test]
async fn the_same_id_is_never_swapped_for_one_from_another_place() {
    let f = Fixture::new().await;
    f.official(&["mine"]);
    f.push(
        "acme/one",
        "main",
        &screen_files("", "mine", "1.0.0", "a"),
        &[],
    );
    f.push(
        "acme/two",
        "main",
        &screen_files("", "mine", "2.0.0", "b"),
        &[],
    );
    f.svc.add_source("acme/one").await.unwrap();
    f.svc.add_source("acme/two").await.unwrap();
    f.install("acme/one", "mine").await.unwrap();

    let elsewhere = "server.error.plugin_installed_elsewhere";
    let e = f.install("acme/two", "mine").await.unwrap_err();
    assert_eq!(e.key(), Some(elsewhere));
    let e = f.svc.install(None, "mine", None, None).await.unwrap_err();
    assert_eq!(e.key(), Some(elsewhere));
    let zip = f.dir("mine.zip");
    std::fs::write(&zip, files_zip(&screen_files("", "mine", "3.0.0", "c"))).unwrap();
    assert_eq!(
        f.install_file(&zip).await.unwrap_err().key(),
        Some(elsewhere)
    );

    f.svc.check_updates().await.unwrap();
    f.svc.auto_update(Duration::ZERO).await;
    let it = f.item("mine").await;
    assert_eq!(
        (&it["version"], &it["update"]),
        (&json!("1.0.0"), &Value::Null)
    );
    assert_eq!(
        (&it["name"], &it["publisher"]),
        (&json!("Mine"), &Value::Null)
    );
    let c = f.svc.catalog(false).await.unwrap();
    let marks: Vec<&Value> = c["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &i["installed"])
        .collect();
    assert_eq!(marks, [&Value::Null, &json!("1.0.0"), &Value::Null]);

    // 지우고 나면 다른 곳의 것을 깔 수 있다. 앞의 것이 남긴 자료를 쓰게 된다고 알린다
    std::fs::create_dir_all(f.paths.plugin_data_dir("mine")).unwrap();
    f.svc.remove("mine").await.unwrap();
    let two = Outside::Repo("acme/two".into());
    let ask = f.svc.install(Some(&two), "mine", None, None).await.unwrap();
    assert_eq!(ask["kept_data"], true);
    f.install("acme/two", "mine").await.unwrap();
    assert_eq!(f.item("mine").await["version"], "2.0.0");
}

#[tokio::test]
async fn a_version_missed_in_one_place_is_still_tried_from_another() {
    let f = Fixture::new().await;
    f.official(&[]);
    let (v1, v2) = (tool_zip("0.1.0"), tool_zip("0.2.0"));
    let tree = |v: &str| vec![("plugin.json", program(v))];
    let old = [(v1.0.as_str(), v1.1.clone())];
    let both = [(v2.0.as_str(), v2.1.clone()), (v1.0.as_str(), v1.1.clone())];
    f.push("acme/one", "main", &tree("0.1.0"), &old);
    f.push("acme/two", "main", &tree("0.2.0"), &both);
    f.svc.add_source("acme/one").await.unwrap();
    f.svc.add_source("acme/two").await.unwrap();
    f.install("acme/one", "tool").await.unwrap();

    f.push("acme/one", "main", &tree("0.2.0"), &both);
    f.svc.check_updates().await.unwrap();
    f.put("acme/one/releases/assets/0", b"other".to_vec());
    f.svc.auto_update(Duration::ZERO).await;
    let st = tting_task_manager_plugins::state::read(&f.paths);
    assert_eq!(st["tool"].version.as_deref(), Some("0.1.0"));
    assert!(st["tool"].update_error.is_some());

    f.svc.remove("tool").await.unwrap();
    let two = Outside::Repo("acme/two".into());
    let old = Some("0.1.0");
    let ask = f.svc.install(Some(&two), "tool", old, None).await.unwrap();
    let consent = ask["consent"].as_str();
    f.svc
        .install(Some(&two), "tool", old, consent)
        .await
        .unwrap();
    assert_eq!(f.item("tool").await["version"], "0.1.0");
    f.svc.auto_update(Duration::ZERO).await;
    assert_eq!(f.item("tool").await["version"], "0.2.0");
}

#[tokio::test]
async fn the_official_list_does_not_judge_plugins_from_other_places() {
    let f = Fixture::new().await;
    f.official(&[]);
    f.push(
        "acme/one",
        "main",
        &screen_files("", "mine", "1.0.0", "a"),
        &[],
    );
    f.svc.add_source("acme/one").await.unwrap();
    f.install("acme/one", "mine").await.unwrap();
    f.svc.registry(true).await.unwrap();
    let st = tting_task_manager_plugins::state::read(&f.paths);
    assert_eq!(
        (st["mine"].delisted.as_deref(), st["mine"].enabled),
        (None, true)
    );
}

#[tokio::test]
async fn a_zip_file_or_a_folder_is_installed_as_it_was_when_agreed() {
    let f = Fixture::new().await;
    let (name, body) = tool_zip("0.1.0");
    let zip = f.dir(&name);
    std::fs::write(&zip, body).unwrap();
    f.install_file(&zip).await.unwrap();
    assert_eq!(f.item("tool").await["from"], json!({"file": name}));
    assert_eq!(f.repo_of("tool"), None);
    f.svc.call("tool", "greet", json!({})).await.unwrap();
    let same = f.svc.update("tool", None).await.unwrap();
    assert_eq!(same["status"], "current");
    assert_eq!(f.svc.changes("tool").await.unwrap()["items"], json!([]));

    let dir = f.dir("mine");
    write(&dir, &screen_files("", "mine", "1.0.0", "a"));
    let path = dir.to_str().unwrap();
    let ask = f.svc.install_file(path, None, None).await.unwrap();
    assert_eq!(
        (&ask["name"], &ask["from"]),
        (&json!("Mine"), &json!({"file": "mine"}))
    );
    write(&dir, &screen_files("", "mine", "1.0.0", "changed"));
    f.svc
        .install_file(path, Some("mine"), ask["consent"].as_str())
        .await
        .unwrap();
    assert_eq!(f.page("mine", "1.0.0"), "a", "동의할 때 본 것을 설치한다");

    // 같은 버전을 다시 고르면 바꾸고, 낮은 버전도 고른 대로 넣는다
    f.install_file(&dir).await.unwrap();
    assert_eq!(f.page("mine", "1.0.0"), "changed");
    write(&dir, &screen_files("", "mine", "0.9.0", "old"));
    f.install_file(&dir).await.unwrap();
    assert_eq!(f.item("mine").await["version"], "0.9.0");
    let staging = f.paths.plugins_dir().join(".staging");
    assert_eq!(std::fs::read_dir(staging).unwrap().count(), 0);
}

#[tokio::test]
async fn a_file_with_several_plugins_asks_which_one() {
    let f = Fixture::new().await;
    let mut files = screen_files("pack/one/", "one", "1.0.0", "a");
    files.extend(screen_files("pack/two/", "two", "1.0.0", "b"));
    let zip = f.dir("pack.zip");
    std::fs::write(&zip, files_zip(&files)).unwrap();
    let path = zip.to_str().unwrap();
    let ask = f.svc.install_file(path, None, None).await.unwrap();
    assert_eq!(ask["status"], "choose");
    assert_eq!(
        ask["items"][1],
        json!({"id": "two", "version": "1.0.0", "name": "Mine", "description": null, "installed": null})
    );
    let ask = f.svc.install_file(path, Some("two"), None).await.unwrap();
    assert_eq!(
        (&ask["status"], &ask["id"]),
        (&json!("consent_required"), &json!("two"))
    );

    let not_zip = f.dir("notes.zip");
    std::fs::write(&not_zip, "hello").unwrap();
    std::fs::create_dir(f.dir("empty")).unwrap();
    for (path, why) in [
        (f.dir("gone.zip"), "plugin_file_missing"),
        (PathBuf::from("pack.zip"), "plugin_file_missing"),
        (not_zip, "plugin_file_kind"),
        (f.dir("empty"), "plugin_none_found"),
    ] {
        let e = f
            .svc
            .install_file(path.to_str().unwrap(), None, None)
            .await
            .unwrap_err();
        assert_eq!(
            e.key(),
            Some(format!("server.error.{why}").as_str()),
            "{path:?}"
        );
    }
}

#[tokio::test]
async fn a_release_file_that_changed_on_the_way_is_refused() {
    let f = Fixture::new().await;
    let (name, body) = tool_zip("0.1.0");
    f.push(
        "acme/tools",
        "main",
        &[("plugin.json", program("0.1.0"))],
        &[(&name, body)],
    );
    f.svc.add_source("acme/tools").await.unwrap();
    f.put("acme/tools/releases/assets/0", b"other".to_vec());
    let e = f.install("acme/tools", "tool").await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.plugin_hash_mismatch"));
    let c = f.svc.catalog(false).await.unwrap();
    assert_eq!(c["items"][0]["installed"], Value::Null);
}

#[tokio::test]
async fn a_program_without_a_release_file_is_shown_but_not_offered() {
    let f = Fixture::new().await;
    f.push(
        "acme/tools",
        "main",
        &[("plugin.json", program("0.1.0"))],
        &[],
    );
    f.svc.add_source("acme/tools").await.unwrap();
    let c = f.svc.catalog(false).await.unwrap();
    let it = &c["items"][0];
    assert_eq!(
        (&it["available"], &it["unavailable"]),
        (&json!(false), &json!("no_build"))
    );
}
