//! 글 파일 읽기와 쓰기. 글이 아닌 것과 읽은 뒤에 바뀐 것은 덮어쓰지 않고, 쓰다가 실패해도 파일의 글을 잃지 않는다.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_runtime::Ctx;

use crate::items::{NewArgs, create};
use crate::{Base, ItemArgs, SCOPE, missing, modified_ms, name_of, shown, tree};

/// 앱이 열어 고치는 글 파일의 가장 큰 크기.
const MAX_TEXT_BYTES: u64 = 1024 * 1024;

#[derive(Deserialize)]
pub struct WriteArgs {
    root: String,
    path: String,
    text: String,
    /// 읽었을 때의 `modified_ms`. 그 뒤에 파일이 바뀌었으면 쓰지 않는다. 빈 파일이 아니면 있어야 한다
    expect_ms: Option<u64>,
}

fn not_text(name: &str) -> AppError {
    let e = AppError::invalid(format!("not text: {name}"));
    e.keyed("server.error.disk_not_text", "name", name)
}

fn checked_size(bytes: u64, name: &str) -> AppResult<()> {
    if bytes <= MAX_TEXT_BYTES {
        return Ok(());
    }
    let e = AppError::invalid(format!("larger than 1 MB: {name}"));
    Err(e.keyed("server.error.disk_too_big", "name", name))
}

/// 읽고 쓸 글 파일. 링크가 공유한 폴더 밖을 가리키면 거절한다.
fn open(ctx: &Ctx, root: &str, path: &str) -> AppResult<(PathBuf, fs::Metadata, String)> {
    let base = Base::open(ctx, root)?;
    let item = base.item(path)?;
    let real = fs::canonicalize(&item).map_err(|_| missing(&shown(&item)))?;
    base.holds(&real)?;
    let name = name_of(&real);
    let meta = fs::metadata(&real).map_err(|_| missing(&shown(&real)))?;
    if !meta.is_file() {
        return Err(not_text(&name));
    }
    checked_size(meta.len(), &name)?;
    let text = fs::read(&real).map_err(AppError::internal)?;
    let text = String::from_utf8(text).map_err(|_| not_text(&name))?;
    Ok((real, meta, text))
}

pub(crate) fn read(ctx: &Ctx, a: ItemArgs) -> AppResult<Value> {
    let (_, meta, text) = open(ctx, &a.root, &a.path)?;
    Ok(json!({"text": text, "modified_ms": modified_ms(&meta), "size": meta.len()}))
}

pub(crate) fn write(ctx: &Ctx, a: WriteArgs) -> AppResult<Value> {
    let (real, meta, text) = open(ctx, &a.root, &a.path)?;
    let name = name_of(&real);
    checked_size(a.text.len() as u64, &name)?;
    let known = a.expect_ms.map(|ms| ms == modified_ms(&meta));
    if !known.unwrap_or(text.is_empty()) {
        let e = AppError::conflict(format!(
            "{name} is not what you last read: read it again and pass its modified_ms as expect_ms"
        ));
        return Err(e.keyed("server.error.disk_changed", "name", name.as_str()));
    }
    replace(&real, &meta, a.text.as_bytes()).map_err(AppError::internal)?;
    let after = fs::metadata(&real).map_err(AppError::internal)?;
    ctx.events.changed(SCOPE);
    Ok(json!({"modified_ms": modified_ms(&after), "size": after.len()}))
}

/// 새 글을 옆에 먼저 다 써 두고 나서 원래 파일에 쓴다. 디스크가 차서 원래 파일이 잘리면 써 둔 것을 그 자리에 놓는다.
/// 늘 바꿔 놓지 않는 까닭: 원래 파일에 붙은 것(Finder 태그 · 하드 링크)이 사라진다.
fn replace(real: &Path, meta: &fs::Metadata, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().write(true).open(real)?;
    let part = tree::part_of(real);
    let spare = write_spare(&part, meta, bytes);
    let done = match &spare {
        // 폴더에 새 파일을 만들 수 없으면 바로 쓴다
        Err(e) if e.kind() != io::ErrorKind::PermissionDenied => {
            Err(io::Error::new(e.kind(), e.to_string()))
        }
        _ => file.set_len(0).and_then(|()| file.write_all(bytes)),
    };
    drop(file);
    match (done, spare) {
        (Err(_), Ok(())) => fs::rename(&part, real),
        (done, _) => {
            let _ = fs::remove_file(&part);
            done
        }
    }
}

fn write_spare(part: &Path, meta: &fs::Metadata, bytes: &[u8]) -> io::Result<()> {
    let mut f = fs::File::create_new(part)?;
    fs::set_permissions(part, meta.permissions())?;
    f.write_all(bytes)
}

/// `write_file` 이 없는 파일에 쓸 때 먼저 만든다. 만들었으면 true. 읽은 적이 있는 파일(`expect_ms`)이 없어졌으면 만들지 않는다.
pub(crate) fn ensure_file(ctx: &Ctx, a: &WriteArgs) -> AppResult<bool> {
    if a.expect_ms.is_some() || Base::open(ctx, &a.root)?.item(&a.path).is_ok() {
        return Ok(false);
    }
    let (dir, name) = a.path.rsplit_once('/').unwrap_or(("", &a.path));
    create(
        ctx,
        NewArgs {
            root: a.root.clone(),
            dir: dir.into(),
            name: name.into(),
            kind: "file".into(),
        },
    )?;
    Ok(true)
}
