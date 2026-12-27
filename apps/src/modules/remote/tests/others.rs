//! 다른 컴퓨터를 보고 시키는 쪽: 화면만 부른다 · 목록 · 명령과 실패 · 이벤트를 이어 받기.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tting_task_manager_accounts::oauth::TokenBundle;
use tting_task_manager_accounts::store::{Owner, save_bundle};
use tting_task_manager_server_kit::{Rpc, as_screen};
use tting_task_manager_testkit::{TestCtx, serve};

const PC: &str = "0190a000-0000-7000-8000-000000000001";

#[derive(Default)]
struct Server {
    asked: Mutex<Vec<(String, Value)>>,
    /// 다음 답 (상태, 본문)
    answer: Mutex<Option<(u16, Value)>>,
    /// 이벤트를 열 때마다 온 `Last-Event-ID`
    opened: Mutex<Vec<Option<String>>>,
}

type S = State<Arc<Server>>;

impl Server {
    fn next(&self, or: Value) -> Response {
        let (status, body) = self.answer.lock().unwrap().clone().unwrap_or((200, or));
        (StatusCode::from_u16(status).unwrap(), Json(body)).into_response()
    }
}

async fn computers(State(s): S, h: HeaderMap) -> Response {
    assert_eq!(h["authorization"], "Bearer at-1");
    s.next(json!({"items": [{"id": PC, "name": "집 PC", "platform": "windows", "online": true, "lastSeenAt": null}]}))
}

async fn calls(State(s): S, Path(id): Path<String>, Json(b): Json<Value>) -> Response {
    s.asked.lock().unwrap().push((id, b));
    s.next(json!({"result": {"items": [1]}}))
}

/// 한 번 열 때마다 이벤트 하나를 주고 닫는다.
async fn events(State(s): S, h: HeaderMap) -> Response {
    let last = h
        .get("last-event-id")
        .map(|v| v.to_str().unwrap().to_string());
    let n = {
        let mut opened = s.opened.lock().unwrap();
        opened.push(last);
        opened.len()
    };
    let data = json!({"session": "S1", "data": {"text": "안녕"}, "at": "t"});
    let body = format!(": ping\n\nid: {n}-0\nevent: text\ndata: {data}\n\n");
    ([("content-type", "text/event-stream")], Body::from(body)).into_response()
}

struct Rig {
    server: Arc<Server>,
    t: TestCtx,
    rpc: Rpc,
}

async fn rig(signed_in: bool) -> Rig {
    let server = Arc::new(Server::default());
    let router = Router::new()
        .route("/v1/remote/computers", get(computers))
        .route("/v1/remote/computers/{id}/calls", post(calls))
        .route("/v1/remote/computers/{id}/events", get(events))
        .with_state(server.clone());
    let base = serve(router).await;
    let yml = format!(
        "language: en\naccounts:\n  tting: {{ source: tting, identity: {{ id: \"w-1:u-1\", label: \"\" }} }}\ntting: {{ api_url: \"{base}\", mcp_url: \"{base}/mcp\" }}\n"
    );
    let t = TestCtx::sqlite(&yml).await;
    if signed_in {
        let b = TokenBundle {
            access_token: "at-1".into(),
            token_endpoint: format!("{base}/token"),
            expires_at: Some("2099-01-01T00:00:00Z".into()),
            resource: format!("{base}/mcp"),
            provider: "tting".into(),
            method: "cimd".into(),
            ..Default::default()
        };
        let secrets = t.ctx.secrets.as_ref();
        save_bundle(secrets, &Owner::account("tting"), &b)
            .await
            .unwrap();
    }
    let rpc = tting_task_manager_remote::rpc(t.ctx.clone());
    Rig { server, t, rpc }
}

impl Rig {
    async fn screen(&self, method: &str, args: Value) -> Result<Value, Option<&'static str>> {
        as_screen(self.rpc.call(method, args))
            .await
            .map_err(|e| e.key())
    }
}

#[tokio::test]
async fn only_a_person_at_the_screen_reaches_another_computer() {
    let r = rig(true).await;
    let args = json!({"computer": PC, "method": "chat.rooms"});
    for method in ["remote.computers", "remote.call", "remote.follow"] {
        let agent = r.rpc.call(method, args.clone()).await.unwrap_err();
        assert_eq!(agent.key(), Some("server.error.screen_only"), "{method}");
        let mut plugin = args.clone();
        plugin["_via"] = json!({"plugin": "x"});
        let plugin = r.screen(method, plugin).await.unwrap_err();
        assert_eq!(plugin, Some("server.error.screen_only"), "{method}");
    }
    assert!(r.server.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_list_is_empty_without_a_sign_in_or_a_server_that_has_remote() {
    let out = rig(false).await;
    let none = json!({"items": []});
    assert_eq!(
        out.screen("remote.computers", json!({})).await,
        Ok(none.clone())
    );

    let r = rig(true).await;
    let got = r.screen("remote.computers", json!({})).await.unwrap();
    assert_eq!(got["items"][0]["name"], "집 PC");
    *r.server.answer.lock().unwrap() = Some((503, json!({"code": "REMOTE_UNAVAILABLE"})));
    assert_eq!(r.screen("remote.computers", json!({})).await, Ok(none));
}

#[tokio::test]
async fn a_command_goes_to_that_computer_and_its_failure_comes_back_as_words() {
    let r = rig(true).await;
    let args = json!({"computer": PC, "method": "chat.rooms", "params": {"limit": 20}});
    let got = r.screen("remote.call", args.clone()).await.unwrap();
    assert_eq!(got, json!({"items": [1]}));
    let sent = json!({"method": "chat.rooms", "params": {"limit": 20}});
    assert_eq!(*r.server.asked.lock().unwrap(), [(PC.to_string(), sent)]);

    *r.server.answer.lock().unwrap() = Some((409, json!({"code": "REMOTE_COMPUTER_OFFLINE"})));
    let off = r.screen("remote.call", args).await;
    assert_eq!(off, Err(Some("server.error.remote_offline")));

    let elsewhere = json!({"computer": "../../tickets", "method": "chat.rooms"});
    assert_eq!(r.screen("remote.call", elsewhere).await, Err(None));
    assert_eq!(r.server.asked.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn events_reach_the_screen_and_a_closed_stream_goes_on_where_it_stopped() {
    let r = rig(true).await;
    let mut bus = r.t.ctx.events.subscribe();
    for _ in 0..2 {
        r.screen("remote.follow", json!({"computer": PC}))
            .await
            .unwrap();
    }
    let mut got = Vec::new();
    while got.len() < 4 {
        let e = tokio::time::timeout(Duration::from_secs(10), bus.recv()).await;
        let e = e.expect("an event").unwrap();
        if e.kind == "remote_event" {
            got.push(e.data);
        }
    }
    let kinds: Vec<_> = got.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["open", "text", "open", "text"]);
    assert_eq!(
        got[1],
        json!({"computer": PC, "id": "1-0", "type": "text", "session": "S1", "data": {"text": "안녕"}, "at": "t"})
    );
    let opened = r.server.opened.lock().unwrap().clone();
    assert_eq!(
        opened[..2],
        [None, Some("1-0".to_string())],
        "두 번 불러도 하나만 연다"
    );
}
