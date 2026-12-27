//! 조종하는 쪽: 내 다른 컴퓨터의 목록 · 명령 · 이벤트. 토큰은 여기서만 쓰고, 화면에는 결과만 준다.
//! 앱 화면에서 사람이 부른 것만 받는다. 이 컴퓨터의 에이전트 · 플러그인이 다른 컴퓨터로 건너가지 못한다.

use std::collections::hash_map::Entry;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_mcp::{Body, Exchange, Streamed};
use tting_task_manager_runtime::Ctx;
use tting_task_manager_server_kit::{Rpc, require_screen};
use tting_task_manager_tting::paths;

use crate::{Service, service};

pub(crate) const EVENT: &str = "remote_event";
/// 화면은 60초마다 다시 부른다. 그만두면 이만큼 뒤에 닫는다.
const FOLLOW_FOR: Duration = Duration::from_secs(120);
/// 서버는 15초마다 `: ping` 을 보낸다.
const SILENT: Duration = Duration::from_secs(45);
const PAUSE_MIN: Duration = Duration::from_secs(1);
const PAUSE_MAX: Duration = Duration::from_secs(30);
const ID_MAX: usize = 64;

#[derive(Deserialize)]
struct Args {
    #[serde(default)]
    computer: String,
    #[serde(default)]
    method: String,
    #[serde(default)]
    params: Value,
    #[serde(default)]
    _via: Option<Value>,
}

fn from_screen(a: &Args) -> AppResult<()> {
    require_screen()?;
    if a._via.is_some() {
        return Err(AppError::forbidden("plugins cannot reach other computers")
            .with_key("server.error.screen_only", Default::default()));
    }
    Ok(())
}

/// 컴퓨터 id 는 경로에 들어간다. uuid 글자만 받는다.
fn computer(a: &Args) -> AppResult<&str> {
    let valid = |c: char| c.is_ascii_hexdigit() || c == '-';
    let id = a.computer.as_str();
    if id.is_empty() || id.len() > ID_MAX || !id.chars().all(valid) {
        return Err(AppError::invalid("computer must be an id"));
    }
    Ok(id)
}

pub(crate) fn rpc(ctx: &Arc<Ctx>, r: &mut Rpc) {
    r.handle(ctx, "remote.computers", |c, a: Args| async move {
        from_screen(&a)?;
        computers(&c).await
    });
    r.handle(ctx, "remote.call", |c, a: Args| async move {
        from_screen(&a)?;
        call(&c, computer(&a)?, &a.method, &a.params).await
    });
    r.handle(ctx, "remote.follow", |c, a: Args| async move {
        from_screen(&a)?;
        follow(&service(&c), computer(&a)?);
        Ok(json!({"ok": true, "seconds": FOLLOW_FOR.as_secs()}))
    });
}

/// 로그인하지 않았거나 리모트가 없는 서버면 다른 컴퓨터가 없는 것으로 본다.
async fn computers(ctx: &Arc<Ctx>) -> AppResult<Value> {
    let none = json!({"items": []});
    if !tting_task_manager_tting::signed_in(ctx).await {
        return Ok(none);
    }
    let t = tting_task_manager_tting::adapter(ctx);
    let r = t.call("GET", paths::REMOTE_COMPUTERS, &[], None).await;
    let r = r.map_err(unreached)?;
    match r.status {
        200..300 => Ok(r.json()),
        404 | 503 => Ok(none),
        _ => Err(failure(&r)),
    }
}

async fn call(ctx: &Arc<Ctx>, computer: &str, method: &str, params: &Value) -> AppResult<Value> {
    let mut body = json!({"method": method});
    if !params.is_null() {
        body["params"] = params.clone();
    }
    let t = tting_task_manager_tting::adapter(ctx);
    let path = paths::remote_calls(computer);
    let r = t.call("POST", &path, &[], Some(Body::Json(body))).await;
    let r = r.map_err(unreached)?;
    if !r.ok() {
        return Err(failure(&r));
    }
    Ok(r.json()["result"].take())
}

/// 화면은 `unavailable` 을 앱 서버가 꺼진 것으로 보고 2초마다 다시 부른다. 계정의 명령 한도를 쓰지 않게 다른 코드로 준다.
fn unreached(e: AppError) -> AppError {
    match e {
        AppError::Unavailable(_) => state("server.error.remote_unreached", e.text()),
        e => e,
    }
}

fn state(key: &'static str, why: &str) -> AppError {
    AppError::conflict(why).with_key(key, Map::new())
}

fn failure(r: &Exchange) -> AppError {
    let body = r.json();
    let code = body["code"].as_str().unwrap_or_default();
    match code {
        "REMOTE_COMPUTER_OFFLINE" => state("server.error.remote_offline", code),
        "REMOTE_COMPUTER_TIMEOUT" => state("server.error.remote_timeout", code),
        "REMOTE_RATE_LIMITED" | "RATE_LIMITED" => state("server.error.remote_busy", code),
        "REMOTE_COMPUTER_NOT_FOUND" => {
            AppError::not_found(code).with_key("server.error.remote_not_found", Map::new())
        }
        "REMOTE_CALL_FAILED" => refused_there(body["detail"].as_str().unwrap_or_default()),
        _ => {
            tracing::debug!(status = r.status, code, "remote request failed");
            state("server.error.remote_unreached", code)
        }
    }
}

/// `detail` 은 그 컴퓨터가 준 `{ code, message }` 의 JSON 글이다.
fn refused_there(detail: &str) -> AppError {
    let d: Value = serde_json::from_str(detail).unwrap_or_default();
    let message = d["message"].as_str().unwrap_or_default();
    match d["code"].as_str().unwrap_or_default() {
        "method_not_allowed" => state("server.error.remote_old", message),
        "response_too_large" => state("server.error.remote_too_large", message),
        _ => AppError::conflict(message).keyed("server.error.remote_refused", "message", message),
    }
}

fn follow(svc: &Arc<Service>, computer: &str) {
    let until = Instant::now() + FOLLOW_FOR;
    let mut all = svc.following.lock().expect("remote following lock");
    match all.entry(computer.to_string()) {
        Entry::Occupied(mut e) => *e.get_mut() = until,
        Entry::Vacant(e) => {
            e.insert(until);
            tokio::spawn(receive(svc.clone(), computer.to_string()));
        }
    }
}

impl Service {
    /// 끝났으면 자리를 비운다. 그 뒤의 `follow` 는 새로 연다.
    fn following(&self, computer: &str) -> bool {
        let mut all = self.following.lock().expect("remote following lock");
        let on = all.get(computer).is_some_and(|u| *u > Instant::now());
        if !on {
            all.remove(computer);
        }
        on
    }

    fn unfollow(&self, computer: &str) {
        let mut all = self.following.lock().expect("remote following lock");
        all.remove(computer);
    }
}

async fn receive(svc: Arc<Service>, computer: String) {
    let mut last = None;
    let mut pause = PAUSE_MIN;
    while svc.following(&computer) {
        match open(&svc, &computer, last.as_deref()).await {
            Ok(s) if s.status == 200 => {
                pause = PAUSE_MIN;
                // 열기 전에 지나간 것이 있을 수 있어 화면이 다시 읽게 한다.
                emit(&svc, &computer, "open", &Value::Null, None);
                relay(&svc, &computer, s, &mut last).await;
            }
            Ok(s) if s.status == 404 => return svc.unfollow(&computer),
            Err(AppError::Forbidden(_)) => return svc.unfollow(&computer),
            Ok(s) => tracing::debug!(status = s.status, "remote events not opened"),
            Err(e) => tracing::debug!(error = %e, "remote events not opened"),
        }
        tokio::time::sleep(pause).await;
        pause = (pause * 2).min(PAUSE_MAX);
    }
}

async fn open(svc: &Service, computer: &str, last: Option<&str>) -> AppResult<Streamed> {
    let resume: Vec<_> = last
        .map(|id| ("Last-Event-ID".to_string(), id.to_string()))
        .into_iter()
        .collect();
    let t = tting_task_manager_tting::adapter(&svc.ctx);
    t.stream(&paths::remote_events(computer), &resume).await
}

async fn relay(svc: &Service, computer: &str, mut s: Streamed, last: &mut Option<String>) {
    let mut frames = Frames::default();
    while let Ok(Some(Ok(chunk))) = tokio::time::timeout(SILENT, s.body.next()).await {
        for f in frames.push(&chunk) {
            emit(svc, computer, &f.kind, &f.data, f.id.as_deref());
            *last = f.id.or(last.take());
        }
        if !svc.following(computer) {
            return;
        }
    }
}

fn emit(svc: &Service, computer: &str, kind: &str, payload: &Value, id: Option<&str>) {
    let event = json!({
        "computer": computer, "id": id, "type": kind,
        "session": payload["session"], "data": payload["data"], "at": payload["at"],
    });
    svc.ctx.events.emit(EVENT, event);
}

struct Frame {
    id: Option<String>,
    kind: String,
    data: Value,
}

/// SSE 본문을 프레임으로. 글자가 조각 사이에서 잘려 와도 되게 바이트로 모은다.
#[derive(Default)]
struct Frames(Vec<u8>);

impl Frames {
    fn push(&mut self, chunk: &[u8]) -> Vec<Frame> {
        self.0.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some(i) = self.0.windows(2).position(|w| w == b"\n\n") {
            let block: Vec<u8> = self.0.drain(..i + 2).collect();
            out.extend(frame(&String::from_utf8_lossy(&block)));
        }
        out
    }
}

/// 주석(`: ping`)과 읽지 못하는 자료는 `None`.
fn frame(block: &str) -> Option<Frame> {
    let field = |name: &str| {
        let mut lines = block.lines();
        lines.find_map(|l| l.strip_prefix(name)?.strip_prefix(':').map(str::trim))
    };
    Some(Frame {
        id: field("id").map(str::to_string),
        kind: field("event")?.to_string(),
        data: serde_json::from_str(field("data")?).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_survive_being_cut_anywhere_and_pings_are_skipped() {
        let body = "id: 1-0\nevent: text\ndata: {\"session\":\"S\",\"data\":{\"text\":\"안녕\"},\"at\":\"t\"}\n\n: ping\n\nid: 2-0\nevent: done\ndata: {}\n\n";
        for size in [1, 3, 7, body.len()] {
            let mut frames = Frames::default();
            let got: Vec<_> = body
                .as_bytes()
                .chunks(size)
                .flat_map(|c| frames.push(c))
                .collect();
            let kinds: Vec<_> = got.iter().map(|f| f.kind.as_str()).collect();
            assert_eq!(kinds, ["text", "done"], "{size}");
            assert_eq!(got[0].data["data"]["text"], "안녕");
            assert_eq!(got[1].id.as_deref(), Some("2-0"));
        }
    }

    #[test]
    fn each_failure_says_what_to_do() {
        let of = |code: &str, detail: Value| {
            let body = json!({"code": code, "detail": detail.to_string()}).to_string();
            let e = failure(&Exchange {
                status: 409,
                body,
                ..Default::default()
            });
            assert_ne!(e.code(), "unavailable", "화면이 2초마다 다시 부르게 된다");
            e.key().unwrap()
        };
        let none = Value::Null;
        assert_eq!(
            of("REMOTE_COMPUTER_OFFLINE", none.clone()),
            "server.error.remote_offline"
        );
        assert_eq!(
            of("REMOTE_COMPUTER_TIMEOUT", none.clone()),
            "server.error.remote_timeout"
        );
        assert_eq!(
            of("REMOTE_RATE_LIMITED", none.clone()),
            "server.error.remote_busy"
        );
        assert_eq!(of("INTERNAL_ERROR", none), "server.error.remote_unreached");
        let there = |code: &str| of("REMOTE_CALL_FAILED", json!({"code": code, "message": "m"}));
        assert_eq!(there("method_not_allowed"), "server.error.remote_old");
        assert_eq!(there("response_too_large"), "server.error.remote_too_large");
        assert_eq!(there("not_found"), "server.error.remote_refused");
        assert_eq!(
            unreached(AppError::unavailable("x")).key(),
            Some("server.error.remote_unreached")
        );
    }
}
