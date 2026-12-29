//! 이 컴퓨터에서 도는 프로세스의 RPC (`process.*`). 앱 화면에는 없고, 권한을 받은 플러그인이 쓴다.
//! `process.load` 만은 폰의 「내 컴퓨터」가 쓰고, 프로세스 이름을 싣지 않는다.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_platform::processes::{self, Load, Reader, Snapshot, Target};
use tting_task_manager_scrub::scrubbed_line;
use tting_task_manager_server_kit::{NoArgs, Rpc};

/// 화면과 기록이 거의 같은 때에 읽으면 한 번만 읽는다.
const FRESH: Duration = Duration::from_millis(900);
const CMD_CHARS: usize = 300;
/// 한 번에 끝내거나 늦출 수 있는 수.
const MAX_TARGETS: usize = 500;

#[derive(Default)]
struct Kept {
    reader: Option<Reader>,
    last: Option<(Instant, Snapshot)>,
    /// 비밀값을 가린 명령줄. 명령줄은 바뀌지 않으므로 프로세스마다 한 번만 가린다.
    cmds: HashMap<(u32, u64), String>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn kept() -> MutexGuard<'static, Option<Kept>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn snapshot(max_age: Duration) -> AppResult<Snapshot> {
    let mut all = kept();
    let k = all.get_or_insert_default();
    if let Some((at, s)) = &k.last
        && at.elapsed() < max_age
    {
        return Ok(s.clone());
    }
    if k.reader.is_none() {
        k.reader = Some(Reader::new()?);
    }
    let mut s = k.reader.as_mut().expect("just made").read()?;
    let mut cmds = HashMap::with_capacity(s.items.len());
    for p in &mut s.items {
        let key = (p.pid, p.started);
        let line = k
            .cmds
            .remove(&key)
            .unwrap_or_else(|| scrubbed_line(&p.cmd, CMD_CHARS));
        p.cmd.clone_from(&line);
        cmds.insert(key, line);
    }
    k.cmds = cmds;
    k.last = Some((Instant::now(), s.clone()));
    Ok(s)
}

/// 끝내거나 늦춘 뒤에는 다음 읽기가 새로 읽는다.
fn stale() {
    if let Some(k) = kept().as_mut() {
        k.last = None;
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(AppError::internal)?
}

fn checked(targets: Vec<Target>) -> AppResult<Vec<Target>> {
    if targets.is_empty() || targets.len() > MAX_TARGETS {
        return Err(AppError::invalid(format!(
            "targets: 1 to {MAX_TARGETS} processes"
        )));
    }
    Ok(targets)
}

#[derive(Deserialize)]
struct EndArgs {
    targets: Vec<Target>,
    /// 그 아래에서 도는 것까지.
    #[serde(default)]
    children: bool,
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
struct SlowArgs {
    targets: Vec<Target>,
    on: bool,
}

#[derive(Deserialize)]
struct PathArgs {
    path: PathBuf,
}

async fn list(_: NoArgs) -> AppResult<Snapshot> {
    blocking(|| snapshot(FRESH)).await
}

async fn load(_: NoArgs) -> AppResult<Load> {
    blocking(processes::load).await
}

async fn detail(t: Target) -> AppResult<Value> {
    blocking(move || {
        Ok(json!({
            "slow": processes::is_slow(t.pid)?,
            "slow_sticks": processes::SLOW_STICKS,
        }))
    })
    .await
}

async fn ports(_: NoArgs) -> AppResult<Value> {
    blocking(|| Ok(json!({"items": processes::ports()?}))).await
}

async fn holders(a: PathArgs) -> AppResult<Value> {
    if !a.path.is_absolute() {
        return Err(AppError::invalid("path: give the full path"));
    }
    blocking(move || Ok(json!({"pids": processes::holders(&a.path)?}))).await
}

async fn end(a: EndArgs) -> AppResult<Value> {
    let targets = checked(a.targets)?;
    blocking(move || {
        let now = snapshot(Duration::ZERO)?;
        let items = processes::end(&now.items, &targets, a.children, a.force)?;
        stale();
        Ok(json!({"items": items}))
    })
    .await
}

async fn slow(a: SlowArgs) -> AppResult<Value> {
    let targets = checked(a.targets)?;
    blocking(move || {
        let now = snapshot(Duration::ZERO)?;
        let kept = |t: &Target| now.items.iter().any(|p| p.pid == t.pid && p.guarded);
        if targets.iter().any(kept) {
            return Err(AppError::forbidden(
                "the system or this app needs this process at full speed",
            ));
        }
        Ok(json!({"changed": processes::set_slow(&targets, a.on)?}))
    })
    .await
}

pub fn rpc() -> Rpc {
    let mut rpc = Rpc::new();
    rpc.typed("process.list", list)
        .typed("process.load", load)
        .typed("process.detail", detail)
        .typed("process.ports", ports)
        .typed("process.holders", holders)
        .typed("process.end", end)
        .typed("process.slow", slow);
    rpc
}
