//! 공유한 폴더 안의 만들기 · 이름 바꾸기 · 복사 · 옮기기 · 휴지통.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_platform::{
    is_within, move_to_trash, plain_path, rename_new, same_place, valid_file_name,
};
use tting_task_manager_runtime::Ctx;

use crate::{Base, SCOPE, name_of, tree};

#[derive(Deserialize)]
pub struct NewArgs {
    pub(crate) root: String,
    #[serde(default)]
    pub(crate) dir: String,
    pub(crate) name: String,
    /// `dir` · `file`
    pub(crate) kind: String,
}

#[derive(Deserialize)]
pub struct RenameArgs {
    root: String,
    path: String,
    name: String,
}

#[derive(Deserialize)]
pub struct TransferArgs {
    root: String,
    paths: Vec<String>,
    /// 받는 쪽 공유한 폴더. 비우면 `root`
    to_root: Option<String>,
    #[serde(default)]
    to_dir: String,
    /// 참이면 복사, 거짓이면 옮기기
    #[serde(default)]
    copy: bool,
}

#[derive(Deserialize)]
pub struct TrashArgs {
    root: String,
    paths: Vec<String>,
}

fn checked_name(name: &str) -> AppResult<&str> {
    let n = name.trim();
    if valid_file_name(n) {
        return Ok(n);
    }
    let e = AppError::invalid(format!("invalid name: {name}"));
    Err(e.keyed("server.error.disk_name", "name", name))
}

fn exists(name: &str) -> AppError {
    let e = AppError::conflict(format!("already there: {name}"));
    e.keyed("server.error.disk_exists", "name", name)
}

fn failed(name: &str) -> impl Fn(io::Error) -> AppError + '_ {
    move |e| match e.kind() {
        io::ErrorKind::AlreadyExists => exists(name),
        _ => AppError::internal(e),
    }
}

pub(crate) fn create(ctx: &Ctx, a: NewArgs) -> AppResult<Value> {
    let name = checked_name(&a.name)?;
    let target = Base::open(ctx, &a.root)?.dir(&a.dir)?.join(name);
    match a.kind.as_str() {
        "dir" => std::fs::create_dir(&target),
        "file" => std::fs::File::create_new(&target).map(|_| ()),
        other => return Err(AppError::invalid(format!("unknown kind: {other}"))),
    }
    .map_err(failed(name))?;
    ctx.events.changed(SCOPE);
    Ok(json!({"name": name}))
}

pub(crate) fn rename(ctx: &Ctx, a: RenameArgs) -> AppResult<Value> {
    let name = checked_name(&a.name)?;
    let from = Base::open(ctx, &a.root)?.item(&a.path)?;
    let to = from.with_file_name(name);
    if to != from {
        // 대소문자만 바꾸면 macOS · Windows 에서는 새 이름이 이미 자기 자신을 가리킨다
        let same = name_of(&from).to_lowercase() == name.to_lowercase() && same_place(&from, &to);
        if same {
            std::fs::rename(&from, &to)
        } else {
            rename_new(&from, &to)
        }
        .map_err(failed(name))?;
        ctx.events.changed(SCOPE);
    }
    Ok(json!({"name": name}))
}

fn is_there(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// 같은 이름이 있으면 `이름 2`, `이름 3` … 가운데 비어 있는 첫 이름.
fn free_name(dir: &Path, name: &OsStr) -> PathBuf {
    let first = dir.join(name);
    if !is_there(&first) {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().unwrap_or(name).to_string_lossy().to_string();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} {n}{ext}")))
        .find(|c| !is_there(c))
        .unwrap_or(first)
}

/// 하나라도 안 되는 것이 있으면 아무것도 옮기기 전에 거절한다.
fn check_all(from: &[PathBuf], dest: &Path, copy: bool) -> AppResult<()> {
    for f in from {
        let name = name_of(f);
        if is_within(dest, f) {
            let e = AppError::invalid("a folder cannot go into itself");
            return Err(e.keyed("server.error.disk_into_itself", "name", name.as_str()));
        }
        let to = dest.join(f.file_name().unwrap_or_default());
        if !copy && to != *f && is_there(&to) {
            return Err(exists(&name));
        }
    }
    Ok(())
}

fn transfer_one(from: &Path, dest: &Path, copy: bool) -> AppResult<()> {
    let name = from.file_name().unwrap_or_default();
    let to = dest.join(name);
    if copy {
        tree::copy_new(from, &free_name(dest, name))
    } else if to == from {
        Ok(())
    } else {
        tree::move_new(from, &to)
    }
    .map_err(failed(&name.to_string_lossy()))
}

/// 여러 개를 하다가 중간에 실패해도 앞의 것은 이미 바뀌었다: 화면이 다시 읽도록 늘 알린다.
async fn run(ctx: &Ctx, f: impl FnOnce() -> AppResult<()> + Send + 'static) -> AppResult<()> {
    let done = tokio::task::spawn_blocking(f).await;
    ctx.events.changed(SCOPE);
    done.map_err(AppError::internal)?
}

fn items_of(base: &Base, paths: &[String]) -> AppResult<Vec<PathBuf>> {
    paths.iter().map(|p| base.item(p)).collect()
}

pub(crate) async fn transfer(ctx: &Arc<Ctx>, a: TransferArgs) -> AppResult<Value> {
    let dest = Base::open(ctx, a.to_root.as_deref().unwrap_or(&a.root))?.dir(&a.to_dir)?;
    let from = items_of(&Base::open(ctx, &a.root)?, &a.paths)?;
    let count = from.len();
    check_all(&from, &dest, a.copy)?;
    run(ctx, move || {
        from.iter().try_for_each(|f| transfer_one(f, &dest, a.copy))
    })
    .await?;
    Ok(json!({"ok": true, "count": count}))
}

pub(crate) async fn trash(ctx: &Arc<Ctx>, a: TrashArgs) -> AppResult<Value> {
    let items = items_of(&Base::open(ctx, &a.root)?, &a.paths)?;
    let count = items.len();
    run(ctx, move || {
        items
            .into_iter()
            .try_for_each(|p| move_to_trash(&plain_path(p)))
    })
    .await?;
    Ok(json!({"ok": true, "count": count}))
}
