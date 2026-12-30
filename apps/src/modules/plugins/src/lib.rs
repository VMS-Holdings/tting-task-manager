//! 플러그인: 서명된 공식 레지스트리 · 등록한 GitHub 저장소 · 고른 파일에서 설치 · 별도 프로세스 stdio JSON-RPC 로 실행 ·
//! 페이지 서빙 · CLI 심(`tting-task-manager plugin-mcp <id>`).

pub mod access;
mod activity;
mod bundle;
mod confine;
mod db;
mod github;
mod host;
pub mod keys;
mod locale;
mod manifest;
pub mod outside;
mod range;
pub mod registry;
mod router;
mod service;
mod shelf;
pub mod shim;
mod skills;
pub mod state;
mod storage;
mod tree;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tting_task_manager_runtime::{Ctx, PluginTools};
use tting_task_manager_secrets::SecretString;
use tting_task_manager_server_kit::{NoArgs, Rpc, require_screen};

pub use service::PluginService;

/// 앱 기본 화면이 보기 자리에 쓰는 id. 플러그인이 아니라 목록 · 레지스트리 · 설치 · 지우기에 나오지 않는다.
pub const BUILTIN_ID: &str = "window";
/// 앱의 기본 기능이 된 옛 플러그인 (`folders` → Explorer 폴더 화면). 목록에 내지 않고 설치본은 기동 때 지운다.
pub const SUPERSEDED: [&str; 1] = ["folders"];
const TICK_EVERY: Duration = Duration::from_secs(60);
const DEV_EVERY: Duration = Duration::from_secs(1);
const UPDATES_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// 받아 둔 새 버전은 플러그인이 이만큼 쉬었을 때 바꾼다.
const QUIET: Duration = Duration::from_secs(5 * 60);
const BUILTIN_MANIFEST: &str = include_str!("../../../plugins/window/plugin.json");

pub(crate) fn superseded(id: &str) -> bool {
    SUPERSEDED.contains(&id)
}

static SERVICES: OnceLock<Mutex<Vec<(usize, Arc<PluginService>)>>> = OnceLock::new();

fn services() -> std::sync::MutexGuard<'static, Vec<(usize, Arc<PluginService>)>> {
    SERVICES
        .get_or_init(Default::default)
        .lock()
        .expect("plugin services")
}

/// Ctx 하나에 서비스 하나. 서비스가 Ctx 를 들고 있어 같은 주소가 다른 Ctx 로 다시 쓰이지 않는다.
fn service(ctx: &Arc<Ctx>) -> Arc<PluginService> {
    let key = Arc::as_ptr(ctx) as usize;
    let mut all = services();
    if let Some((_, s)) = all.iter().find(|(k, _)| *k == key) {
        return s.clone();
    }
    let keys = keys::REGISTRY_PUBLIC_KEYS
        .iter()
        .map(|k| k.to_string())
        .collect();
    let s = PluginService::new(ctx.clone(), registry::Remote::github(), keys);
    ctx.set_plugin_namer(display_name);
    all.push((key, s.clone()));
    s
}

/// 앱과 함께 나가는 플러그인의 폴더를 정한다. 앱 서버가 플러그인을 띄우기 전에 부른다.
pub fn set_bundled_root(root: std::path::PathBuf) {
    state::set_bundled_root(root);
}

/// 활동 기록에 붙이는 플러그인 표시 이름 (`Ctx::actor_name`).
pub fn display_name(ctx: &Ctx, id: &str) -> Option<String> {
    let lang = ctx.lang();
    let (dir, m, _) = state::current_dir(&ctx.paths, id)?;
    Some(locale::Messages::load(&dir, &lang).text(&m.name))
}

/// 내장 `window` 매니페스트. 버전은 앱 버전을 따른다.
pub(crate) fn builtin_manifest() -> manifest::Manifest {
    let mut m = manifest::parse(BUILTIN_MANIFEST).expect("built-in window manifest");
    m.version = tting_task_manager_base::VERSION.to_string();
    m
}

/// `host.call` 이 부를 앱 RPC. app-server 가 RPC 를 다 만든 뒤 한 번 부른다.
pub fn bind_app_rpc(ctx: &Arc<Ctx>, rpc: &Arc<Rpc>) {
    let svc = service(ctx);
    svc.bind_app_rpc(rpc);
    let tools: Arc<dyn PluginTools> = svc;
    ctx.set_plugin_tools(&tools);
}

/// `/mcp/plugins/<id>`: 켜진 플러그인마다 MCP 서버 하나.
pub fn mcp_router(ctx: &Arc<Ctx>) -> axum::Router {
    let svc = service(ctx);
    tting_task_manager_mcp::mcp_router_by(Arc::new(move |id| svc.tool_server(id)))
}

/// doctor 항목: 마지막 레지스트리 확인 결과. 서명 · 받기 실패면 `Some(이유)`.
pub fn registry_problem() -> Option<String> {
    services().iter().find_map(|(_, s)| s.registry_error())
}

/// 서버 종료 때 플러그인에 `dispose`.
/// CLI 심(`tting-task-manager plugin-mcp`)이 받아 가는 플러그인 비밀. 키 저장소는 앱 서버만 연다.
pub fn internal_rpc(ctx: Arc<Ctx>) -> Rpc {
    let mut r = Rpc::new();
    r.handle(&ctx, SECRETS_METHOD, |c, a: IdArgs| async move {
        let s = shim::declared_secrets(&c.paths, c.secrets.as_ref(), &a.id).await?;
        Ok(Value::Object(s))
    });
    r
}

pub const SECRETS_METHOD: &str = "plugins.secrets";

pub async fn shutdown(ctx: &Arc<Ctx>) {
    service(ctx).shutdown_all().await;
}

#[derive(Deserialize)]
struct IdArgs {
    id: String,
}
#[derive(Deserialize)]
struct ImageArgs {
    id: String,
    name: String,
}
#[derive(Deserialize)]
struct CatalogArgs {
    #[serde(default)]
    refresh: bool,
}
#[derive(Deserialize)]
struct InstallArgs {
    id: String,
    /// 등록한 저장소. 없으면 공식 저장소
    repo: Option<String>,
    version: Option<String>,
    consent: Option<String>,
}
#[derive(Deserialize)]
struct FileArgs {
    path: String,
    id: Option<String>,
    consent: Option<String>,
}
#[derive(Deserialize)]
struct AddressArgs {
    address: String,
}
#[derive(Deserialize)]
struct RepoArgs {
    repo: String,
}
#[derive(Deserialize)]
struct UpdateArgs {
    id: String,
    consent: Option<String>,
}
#[derive(Deserialize)]
struct ToggleArgs {
    id: String,
    enabled: bool,
}
#[derive(Deserialize)]
struct ConfigureArgs {
    id: String,
    key: String,
    #[serde(default)]
    value: Value,
    revision: Option<String>,
}
#[derive(Deserialize)]
struct SecretArgs {
    id: String,
    key: String,
    value: SecretString,
}
#[derive(Deserialize)]
struct KeyArgs {
    id: String,
    key: String,
}
#[derive(Deserialize)]
struct McpArgs {
    id: String,
    client: String,
}
#[derive(Deserialize)]
struct FrameArgs {
    id: String,
    view: Option<String>,
}
#[derive(Deserialize)]
struct SlotArgs {
    slot: String,
}
#[derive(Deserialize)]
struct ChooseViewArgs {
    slot: String,
    view: String,
    #[serde(rename = "use")]
    using: Option<String>,
}
#[derive(Deserialize)]
struct DropArgs {
    id: String,
    name: String,
}
#[derive(Deserialize)]
struct SaveArgs {
    id: String,
    file: String,
}
#[derive(Deserialize)]
struct GrantArgs {
    id: String,
    scope: String,
    state: Option<String>,
}
#[derive(Deserialize)]
struct CallArgs {
    id: String,
    method: String,
    #[serde(default)]
    args: Value,
}
pub fn rpc(ctx: Arc<Ctx>) -> Rpc {
    let s = service(&ctx);
    let mut r = Rpc::new();
    r.handle(
        &s,
        "plugins.list",
        |c, _: NoArgs| async move { c.list().await },
    );
    r.handle(&s, "plugins.catalog", |c, a: CatalogArgs| async move {
        c.catalog(a.refresh).await
    });
    r.handle(&s, "plugins.about", |c, a: IdArgs| async move {
        c.about(&a.id).await
    });
    r.handle(&s, "plugins.about_image", |c, a: ImageArgs| async move {
        c.about_image(&a.id, &a.name).await
    });
    r.handle(&s, "plugins.install", |c, a: InstallArgs| async move {
        let from = a.repo.map(outside::Outside::Repo);
        if from.is_some() {
            require_screen()?;
        }
        c.install(
            from.as_ref(),
            &a.id,
            a.version.as_deref(),
            a.consent.as_deref(),
        )
        .await
    });
    // 믿을 곳을 정하는 일은 사람이 화면에서만 한다.
    r.handle(&s, "plugins.install_file", |c, a: FileArgs| async move {
        require_screen()?;
        c.install_file(&a.path, a.id.as_deref(), a.consent.as_deref())
            .await
    });
    r.handle(&s, "plugins.add_source", |c, a: AddressArgs| async move {
        require_screen()?;
        c.add_source(&a.address).await
    });
    r.handle(&s, "plugins.remove_source", |c, a: RepoArgs| async move {
        require_screen()?;
        c.remove_source(&a.repo).await
    });
    r.handle(&s, "plugins.update", |c, a: UpdateArgs| async move {
        c.update(&a.id, a.consent.as_deref()).await
    });
    r.handle(&s, "plugins.toggle", |c, a: ToggleArgs| async move {
        c.toggle(&a.id, a.enabled).await
    });
    r.handle(&s, "plugins.changes", |c, a: IdArgs| async move {
        c.changes(&a.id).await
    });
    r.handle(&s, "plugins.remove", |c, a: IdArgs| async move {
        c.remove(&a.id).await
    });
    r.handle(&s, "plugins.configure", |c, a: ConfigureArgs| async move {
        c.configure(&a.id, &a.key, a.value, a.revision.as_deref())
            .await
    });
    r.handle(&s, "plugins.set_secret", |c, a: SecretArgs| async move {
        c.set_secret(&a.id, &a.key, a.value).await
    });
    r.handle(&s, "plugins.delete_secret", |c, a: KeyArgs| async move {
        c.delete_secret(&a.id, &a.key).await
    });
    r.handle(&s, "plugins.mcp_command", |c, a: McpArgs| async move {
        c.mcp_command(&a.id, &a.client).await
    });
    r.handle(&s, "plugins.call", |c, a: CallArgs| async move {
        let args = if a.args.is_null() { json!({}) } else { a.args };
        c.call(&a.id, &a.method, args).await
    });
    r.handle(&s, "plugins.ui_root", |c, a: IdArgs| async move {
        c.ui_root(&a.id).await
    });
    r.handle(&s, "plugins.frame", |c, a: FrameArgs| async move {
        c.frame(&a.id, a.view.as_deref()).await
    });
    r.handle(&s, "plugins.views", |c, a: SlotArgs| async move {
        c.views(&a.slot).await
    });
    r.handle(&s, "plugins.choose_view", |c, a: ChooseViewArgs| async move {
        c.choose_view(&a.slot, &a.view, a.using.as_deref()).await
    });
    r.handle(&s, "plugins.permissions", |c, a: IdArgs| async move {
        c.permissions(&a.id).await
    });
    r.handle(&s, "plugins.grant", |c, a: GrantArgs| async move {
        c.grant(&a.id, &a.scope, a.state.as_deref()).await
    });
    r.handle(&s, "plugins.drop_target", |c, a: DropArgs| async move {
        c.drop_target(&a.id, &a.name).await
    });
    r.handle(&s, "plugins.save_file", |c, a: SaveArgs| async move {
        c.save_file(&a.id, &a.file).await
    });
    // 데스크톱 렌더러만 부른다: 플러그인 화면(iframe)의 `host` 메시지 = 화면에서 시작된 요청.
    r.handle(&s, "plugins.host_call", |c, a: CallArgs| async move {
        let args = if a.args.is_null() { json!({}) } else { a.args };
        c.host_call(&a.id, &a.method, args, access::Origin::Screen)
            .await
    });
    r
}

/// 기동 시 활성화 + 1분 tick + 새 버전 확인과 자동 업데이트 + 언어 변경 전달.
pub fn spawn_loops(ctx: Arc<Ctx>) {
    let s = service(&ctx);
    let boot = s.clone();
    tokio::spawn(async move {
        boot.load_all().await;
        let dev = boot.clone();
        tting_task_manager_runtime::every("plugins.dev", DEV_EVERY, move || {
            let s = dev.clone();
            async move {
                s.watch_dev().await;
                Ok(())
            }
        });
        spawn_updates(boot);
    });
    let on_change = s.clone();
    let mut rx = ctx.events.subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    if ev.kind == "changed" {
                        on_change.sync_lang().await;
                    }
                    on_change.forward_event(&ev.kind, &ev.data).await;
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => break,
            }
        }
    });
    tting_task_manager_runtime::every("plugins.tick", TICK_EVERY, move || {
        let s = s.clone();
        async move {
            s.tick_all().await;
            Ok(())
        }
    });
}

/// 켤 때는 아직 쓰는 플러그인이 없어 바로 바꾸고, 그 뒤로는 1분마다 쉬는 것부터 바꾼다.
fn spawn_updates(s: Arc<PluginService>) {
    let starting = AtomicBool::new(true);
    let checks = s.clone();
    tting_task_manager_runtime::every("plugins.updates", UPDATES_EVERY, move || {
        let s = checks.clone();
        let quiet = if starting.swap(false, Ordering::SeqCst) {
            Duration::ZERO
        } else {
            QUIET
        };
        async move {
            s.check_updates().await?;
            s.auto_update(quiet).await;
            Ok(())
        }
    });
    tting_task_manager_runtime::every("plugins.auto_update", TICK_EVERY, move || {
        let s = s.clone();
        async move {
            s.auto_update(QUIET).await;
            Ok(())
        }
    });
}

/// `GET|HEAD /plugins/{id}/{*path}` — 플러그인 페이지 (CSP · Range 206).
pub fn router(ctx: Arc<Ctx>) -> axum::Router {
    router::router(service(&ctx))
}
