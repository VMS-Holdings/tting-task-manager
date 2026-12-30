//! 파일 화면과 플러그인 · AI 가 다루는 이 컴퓨터의 폴더. 사용자가 공유한 폴더(`folders`)와 그 아래에서만 일한다.
//! 만들기 · 이름 바꾸기 · 복사 · 옮기기는 있는 것을 덮어쓰지 않고, 지우기는 OS 의 휴지통으로 옮긴다.
//! 기본 폴더(`~/.tting/desktop`)는 공유하지 않아도 늘 있는 앱 자신의 폴더다. 글 파일은 읽고 고쳐 쓸 수 있다.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_config::{DiskFolder, folders_op};
use tting_task_manager_platform::{is_within, plain_path};
use tting_task_manager_runtime::Ctx;
use tting_task_manager_server_kit::{NoArgs, Rpc, require_app, require_screen};

mod items;
mod text;
mod tools;
mod tree;
pub use tools::tools;

const SCOPE: &str = "disk";
/// 한 폴더에서 돌려주는 가장 많은 줄. 넘으면 `more` 로 알린다.
const MAX_ENTRIES: usize = 2000;
/// 기본 폴더의 이름 (셋업 폴더 아래).
const DESKTOP_DIR: &str = "desktop";

/// 공유 목록을 읽고 고쳐 쓰는 동안 다른 고치기가 끼어들지 않게 한다.
static SHARING: Mutex<()> = Mutex::new(());

#[derive(Deserialize)]
pub struct PathArgs {
    pub path: String,
}

#[derive(Deserialize)]
pub struct ListArgs {
    /// 공유한 폴더의 경로 (`disk.roots` 의 `path`)
    root: String,
    /// 그 폴더 아래 자리. 비우면 폴더 자신
    #[serde(default)]
    dir: String,
}

#[derive(Deserialize)]
pub struct ItemArgs {
    root: String,
    /// 공유한 폴더 아래 경로
    path: String,
}

#[derive(Serialize)]
pub struct Root {
    path: String,
    name: String,
    /// 폴더를 지금도 쓸 수 있는가 (옮기거나 지웠으면 false)
    exists: bool,
    /// 앱 자신의 기본 폴더. 공유를 그만둘 수 없다
    builtin: bool,
}

#[derive(Serialize)]
struct Entry {
    name: String,
    /// `dir` · `file`
    kind: &'static str,
    size: u64,
    /// 마지막으로 고친 때 (유닉스 밀리초). 알 수 없으면 0
    modified_ms: u64,
    hidden: bool,
}

pub fn missing(path: &str) -> AppError {
    let e = AppError::invalid("folder not found");
    e.keyed("server.error.project_folder_missing", "path", path)
}

pub fn not_allowed(path: &str) -> AppError {
    let e = AppError::forbidden(format!("folder is not shared with the app: {path}"));
    e.keyed("server.error.disk_not_allowed", "path", path)
}

fn shown(p: &Path) -> String {
    plain_path(p.to_path_buf()).to_string_lossy().to_string()
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| shown(path))
}

fn modified_ms(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

fn setup_dir(ctx: &Ctx) -> PathBuf {
    std::fs::canonicalize(&ctx.paths.home).unwrap_or_else(|_| ctx.paths.home.clone())
}

/// 기본 폴더의 실제 경로. 없으면 만든다.
fn desktop(ctx: &Ctx) -> AppResult<PathBuf> {
    let dir = ctx.paths.home.join(DESKTOP_DIR);
    std::fs::create_dir_all(&dir).map_err(AppError::internal)?;
    std::fs::canonicalize(&dir).map_err(AppError::internal)
}

/// 열어 준 폴더 하나의 실제 경로. 경로는 모두 `std::fs::canonicalize` 의 모양으로 견주고(Windows 의 긴 경로도 맞는다), 보일 때만 [`shown`] 을 거친다.
struct Base {
    real: PathBuf,
    /// 비밀값이 든 셋업 폴더. 기본 폴더에서는 비어 있다
    closed: Option<PathBuf>,
}

impl Base {
    /// 부를 때마다 다시 본다: 공유한 뒤에 그 자리가 링크로 바뀌거나, 설정 파일에 셋업 폴더를 품은 경로가 적힐 수 있다.
    fn open(ctx: &Ctx, root: &str) -> AppResult<Base> {
        let home = setup_dir(ctx);
        let desk = desktop(ctx)?;
        if shown(&desk) == root && desk == home.join(DESKTOP_DIR) {
            return Ok(Base {
                real: desk,
                closed: None,
            });
        }
        if !ctx.config().folders.iter().any(|f| f.path == root) {
            return Err(not_allowed(root));
        }
        let real = std::fs::canonicalize(root)
            .ok()
            .filter(|p| p.is_dir())
            .ok_or_else(|| missing(root))?;
        if shown(&real) != root || is_within(&real, &home) || is_within(&home, &real) {
            return Err(not_allowed(root));
        }
        Ok(Base {
            real,
            closed: Some(home),
        })
    }

    fn holds(&self, p: &Path) -> AppResult<()> {
        let inside = p.starts_with(&self.real);
        if inside && !self.closed.as_ref().is_some_and(|c| is_within(p, c)) {
            return Ok(());
        }
        Err(not_allowed(&shown(p)))
    }

    /// 그 아래에 있는 폴더. `..` 나 링크로 밖을 가리키면 거절한다.
    fn dir(&self, rel: &str) -> AppResult<PathBuf> {
        let at = self.real.join(rel.trim_matches(['/', '\\']));
        let real = std::fs::canonicalize(&at)
            .ok()
            .filter(|p| p.is_dir())
            .ok_or_else(|| missing(&shown(&at)))?;
        self.holds(&real)?;
        Ok(real)
    }

    /// 그 아래에 있는 파일 · 폴더. 링크는 풀지 않고 링크 자체를 가리킨다. 공유한 폴더 자신은 고치는 대상이 아니다.
    fn item(&self, rel: &str) -> AppResult<PathBuf> {
        let at = self.real.join(rel.trim_matches(['/', '\\']));
        let (Some(parent), Some(name)) = (at.parent(), at.file_name()) else {
            return Err(not_allowed(rel));
        };
        let real = std::fs::canonicalize(parent)
            .map_err(|_| missing(&shown(&at)))?
            .join(name);
        self.holds(&real)?;
        let holds_setup = self.closed.as_ref().is_some_and(|c| is_within(c, &real));
        if real == self.real || holds_setup {
            return Err(not_allowed(&shown(&real)));
        }
        if std::fs::symlink_metadata(&real).is_err() {
            return Err(missing(&shown(&real)));
        }
        Ok(real)
    }
}

pub fn roots(ctx: &Ctx) -> AppResult<Vec<Root>> {
    let desk = desktop(ctx)?;
    let mut list = vec![Root {
        path: shown(&desk),
        name: name_of(&desk),
        exists: true,
        builtin: true,
    }];
    list.extend(ctx.config().folders.iter().map(|f| Root {
        path: f.path.clone(),
        name: name_of(Path::new(&f.path)),
        exists: Base::open(ctx, &f.path).is_ok(),
        builtin: false,
    }));
    Ok(list)
}

fn save(ctx: &Ctx, list: &[DiskFolder]) -> AppResult<()> {
    tting_task_manager_config::edit_config_file(&ctx.paths, None, &[folders_op(list)])?;
    ctx.reload_config()?;
    ctx.events.changed(SCOPE);
    Ok(())
}

/// 폴더를 공유한다. 설정 폴더(`~/.tting`)를 품거나 그 안에 있는 폴더는 받지 않는다.
fn grant(ctx: &Ctx, path: &str) -> AppResult<Value> {
    let real = std::fs::canonicalize(path.trim())
        .ok()
        .filter(|p| p.is_dir())
        .ok_or_else(|| missing(path))?;
    let home = setup_dir(ctx);
    let path = shown(&real);
    if is_within(&real, &home) || is_within(&home, &real) {
        let e = AppError::invalid("folder holds the setup folder");
        return Err(e.keyed("server.error.project_folder_inside", "path", path.as_str()));
    }
    let _guard = SHARING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut list = ctx.config().folders;
    if !list.iter().any(|f| f.path == path) {
        list.push(DiskFolder { path: path.clone() });
        save(ctx, &list)?;
    }
    Ok(json!(Root {
        name: name_of(&real),
        path,
        exists: true,
        builtin: false,
    }))
}

fn revoke(ctx: &Ctx, path: &str) -> AppResult<()> {
    let _guard = SHARING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut list = ctx.config().folders;
    let before = list.len();
    list.retain(|f| f.path != path);
    if list.len() != before {
        save(ctx, &list)?;
    }
    Ok(())
}

fn entries(real: &Path) -> std::io::Result<(Vec<Entry>, bool)> {
    let mut items = Vec::new();
    let mut more = false;
    for e in std::fs::read_dir(real)? {
        let e = e?;
        // 깨진 링크처럼 읽지 못하는 줄은 건너뛴다
        let Ok(meta) = std::fs::metadata(e.path()) else {
            continue;
        };
        if items.len() == MAX_ENTRIES {
            more = true;
            break;
        }
        let name = e.file_name().to_string_lossy().to_string();
        items.push(Entry {
            hidden: name.starts_with('.'),
            kind: if meta.is_dir() { "dir" } else { "file" },
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified_ms: modified_ms(&meta),
            name,
        });
    }
    items.sort_by(|a, b| {
        (a.kind != "dir", a.name.to_lowercase()).cmp(&(b.kind != "dir", b.name.to_lowercase()))
    });
    Ok((items, more))
}

pub async fn list(ctx: &Arc<Ctx>, a: ListArgs) -> AppResult<Value> {
    let base = Base::open(ctx, &a.root)?;
    let real = base.dir(&a.dir)?;
    let dir = real
        .strip_prefix(&base.real)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let path = shown(&real);
    let (items, more) = tokio::task::spawn_blocking(move || entries(&real))
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)?;
    Ok(json!({"root": a.root, "dir": dir, "path": path, "items": items, "more": more}))
}

fn path(ctx: &Ctx, a: ItemArgs) -> AppResult<Value> {
    let base = Base::open(ctx, &a.root)?;
    let real = if a.path.trim_matches(['/', '\\']).is_empty() {
        base.real
    } else {
        base.item(&a.path)?
    };
    Ok(json!({"path": shown(&real)}))
}

/// 공유 · 옮기기 · 휴지통은 사람이 화면에서만 한다. 나머지는 플러그인도 제 권한만큼 부른다.
pub fn rpc(ctx: Arc<Ctx>) -> Rpc {
    let mut r = Rpc::new();
    r.handle(&ctx, "disk.roots", |c, _: NoArgs| async move {
        require_app()?;
        Ok(json!({"items": roots(&c)?}))
    });
    r.handle(&ctx, "disk.grant", |c, a: PathArgs| async move {
        require_screen()?;
        grant(&c, &a.path)
    });
    r.handle(&ctx, "disk.revoke", |c, a: PathArgs| async move {
        require_screen()?;
        revoke(&c, &a.path)?;
        Ok(json!({"ok": true}))
    });
    r.handle(&ctx, "disk.list", |c, a: ListArgs| async move {
        require_app()?;
        list(&c, a).await
    });
    r.handle(&ctx, "disk.path", |c, a: ItemArgs| async move {
        require_app()?;
        path(&c, a)
    });
    r.handle(&ctx, "disk.read", |c, a: ItemArgs| async move {
        require_app()?;
        text::read(&c, a)
    });
    r.handle(&ctx, "disk.write", |c, a: text::WriteArgs| async move {
        require_app()?;
        text::write(&c, a)
    });
    r.handle(&ctx, "disk.create", |c, a: items::NewArgs| async move {
        require_app()?;
        items::create(&c, a)
    });
    r.handle(&ctx, "disk.rename", |c, a: items::RenameArgs| async move {
        require_app()?;
        items::rename(&c, a)
    });
    r.handle(
        &ctx,
        "disk.transfer",
        |c, a: items::TransferArgs| async move {
            require_screen()?;
            items::transfer(&c, a).await
        },
    );
    r.handle(&ctx, "disk.trash", |c, a: items::TrashArgs| async move {
        require_screen()?;
        items::trash(&c, a).await
    });
    r
}
