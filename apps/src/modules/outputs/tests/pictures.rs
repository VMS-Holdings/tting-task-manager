//! 그림을 넣은 불만 신고 — 가짜 tting.ai 로 쌓기 → 화면에서 확인 → 보내기. 확인 없이는 글도 그림도 나가지 않는다.

use std::sync::{Arc, Mutex};

use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};
use tting_task_manager_base::AppResult;
use tting_task_manager_db::exec;
use tting_task_manager_mcp::{ToolCtx, ToolRegistry};
use tting_task_manager_outputs::{OutputRow, get, waiting_messages};
use tting_task_manager_server_kit::{Rpc, as_screen};
use tting_task_manager_testkit::{TestCtx, serve};

const SKILLS: [&str; 2] = [
    "app-sessions/app-mcp-tools-outputs",
    "app-sessions/app-mcp-tools-feedback",
];

struct Rig {
    t: TestCtx,
    reg: ToolRegistry,
    rpc: Rpc,
    sent: Arc<Mutex<Vec<Value>>>,
    /// tting.ai 의 답. 200 이면 받은 그림을 모두 붙였다고 답한다.
    answer: Arc<Mutex<u16>>,
}

impl Rig {
    /// 대화 `S1`(할 일 `T1`)에 그림 둘과 문서 하나, 같은 할 일의 다른 대화에 그림 하나, 남의 대화 `S2` 에 그림 하나.
    async fn new() -> Self {
        let sent: Arc<Mutex<Vec<Value>>> = Arc::default();
        let answer = Arc::new(Mutex::new(200));
        let (s, a) = (sent.clone(), answer.clone());
        let take = move |Json(b): Json<Value>| {
            let n = b["images"].as_array().map_or(0, Vec::len);
            s.lock().unwrap().push(b);
            let code = *a.lock().unwrap();
            async move {
                (
                    StatusCode::from_u16(code).unwrap(),
                    Json(json!({"accepted": true, "images": n, "message": "no"})),
                )
            }
        };
        let base = serve(Router::new().route("/v1/task-manager/feedback", post(take))).await;
        let t = TestCtx::sqlite(&format!("tting:\n  api_url: {base}\n")).await;
        let db = t.ctx.app_sqlite().unwrap();
        db.write(|tx| {
            exec(tx, "INSERT INTO items (id, kind, title, source, source_id, workspace) VALUES ('T1', 'task', '정리', 'app', 'T1', 'default')", [])?;
            for (id, task) in [("S1", Some("T1")), ("S2", None)] {
                exec(
                    tx,
                    "INSERT INTO chat_sessions (id, kind, claude_session_id, task_id, date, started_at, last_at)
                     VALUES (?1, 'app', ?1, ?2, '2026-12-30', 1, 1)",
                    (id, task),
                )?;
            }
            for (id, task, session, mime) in [
                ("F1", None, Some("S1"), "image/png"),
                ("F2", None, Some("S1"), "image/webp"),
                ("F3", Some("T1"), None, "image/png"),
                ("DOC", None, Some("S1"), "application/pdf"),
                ("OTHER", None, Some("S2"), "image/png"),
            ] {
                exec(
                    tx,
                    "INSERT INTO files (id, task_id, session_id, name, mime, size, created_at) VALUES (?1, ?2, ?3, ?1 || '.png', ?4, 9, 1)",
                    (id, task, session, mime),
                )?;
            }
            Ok(())
        })
        .await
        .unwrap();
        let mut reg = ToolRegistry::new("tting-task-manager", &SKILLS);
        tting_task_manager_outputs::feedback_tools(&t.ctx, &mut reg).unwrap();
        let rpc = tting_task_manager_outputs::rpc(t.ctx.clone());
        Self {
            t,
            reg,
            rpc,
            sent,
            answer,
        }
    }

    async fn report(&self, images: Value) -> AppResult<Value> {
        let a = json!({"title": "줄 간격이 다르다", "kind": "bug", "body": "표가 어긋난다.", "images": images});
        let tc = ToolCtx {
            session_id: Some("S1".into()),
            ..Default::default()
        };
        let out = self.reg.call("feedback_report", a, tc).await?;
        Ok(json!({"summary": out.summary, "result": out.result}))
    }

    async fn held(&self, images: Value) -> String {
        let out = self.report(images).await.unwrap();
        assert_eq!(out["result"]["state"], "held", "{out}");
        out["result"]["id"].as_str().unwrap().to_string()
    }

    async fn press(&self, id: &str, images: Value) -> AppResult<Value> {
        let a = json!({"id": id, "images": images});
        as_screen(self.rpc.call("outputs.release", a)).await
    }

    async fn row(&self, id: &str) -> OutputRow {
        get(self.t.ctx.app_sqlite().unwrap(), id).await.unwrap()
    }

    fn sent(&self) -> Vec<Value> {
        self.sent.lock().unwrap().clone()
    }
}

fn picture() -> Value {
    json!({"mime": "image/jpeg", "data": "/9j/4AAQ"})
}

#[tokio::test]
async fn a_report_with_pictures_goes_out_only_from_the_screen() {
    let r = Rig::new().await;
    let path = r.t.ctx.paths.files_dir().join("F1").join("F1.png");
    let id = r.held(json!([path, "F2", "F3", "F1"])).await;
    assert!(r.sent().is_empty(), "글도 먼저 나가지 않는다");
    let w = waiting_messages(&r.t.ctx).await.unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(
        (
            w[0].service.as_str(),
            w[0].text.as_str(),
            w[0].room.as_str()
        ),
        ("tting", "줄 간격이 다르다", "")
    );
    let files = &r.row(&id).await.payload["files"];
    assert_eq!(files[0], json!({"id": "F1", "name": "F1.png"}));
    assert_eq!(files.as_array().unwrap().len(), 3, "같은 그림은 한 번");

    // 화면 밖 · 플러그인 · 그림을 모르는 화면은 보내지 못한다
    let a = json!({"id": id, "images": []});
    assert!(r.rpc.call("outputs.release", a).await.is_err());
    let a = json!({"id": id, "images": [], "_via": {"plugin": "p"}});
    let e = as_screen(r.rpc.call("outputs.release", a)).await;
    assert_eq!(e.unwrap_err().key(), Some("server.error.screen_only"));
    let e = as_screen(r.rpc.call("outputs.release", json!({"id": id}))).await;
    assert_eq!(e.unwrap_err().code(), "invalid");
    let e = r.press(&id, json!([{"mime": "image/svg+xml", "data": "PHN2Zz4="}]));
    assert_eq!(e.await.unwrap_err().code(), "invalid");
    assert!(r.sent().is_empty());
    assert_eq!(r.row(&id).await.state, "held");

    // 하나를 뺀 둘만 나가고, 팀에 닿은 수를 돌려준다
    let out = r.press(&id, json!([picture(), picture()])).await.unwrap();
    assert_eq!(out, json!({"ok": true, "images": 2}));
    let sent = r.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["images"], json!([picture(), picture()]));
    assert_eq!(sent[0]["title"], "줄 간격이 다르다");
    assert!(
        sent[0].get("files").is_none(),
        "앱 안의 파일 id 는 싣지 않는다"
    );
    let row = r.row(&id).await;
    assert_eq!(row.state, "sent");
    assert!(
        !row.payload.to_string().contains("/9j/"),
        "그림을 남기지 않는다"
    );
    assert!(waiting_messages(&r.t.ctx).await.unwrap().is_empty());
    assert_eq!(
        r.press(&id, json!([])).await.unwrap_err().code(),
        "conflict"
    );

    let again = r.report(json!(["F1"])).await.unwrap();
    assert!(again["summary"].as_str().unwrap().contains("already sent"));
}

#[tokio::test]
async fn only_pictures_of_this_chat_or_its_task() {
    let r = Rig::new().await;
    for bad in ["DOC", "OTHER", "NOPE", "/Users/me/Desktop/plan.png"] {
        let e = r.report(json!([bad])).await.unwrap_err();
        assert_eq!(e.code(), "invalid", "{bad}");
    }
    let many = json!(["F1", "F2", "F3", "DOC", "OTHER"]);
    assert_eq!(r.report(many).await.unwrap_err().code(), "invalid");
    assert!(r.sent().is_empty());
}

#[tokio::test]
async fn a_report_that_waited_is_never_sent_without_the_user() {
    let r = Rig::new().await;
    let id = r.held(json!(["F1"])).await;
    assert_eq!(
        r.held(json!([])).await,
        id,
        "그림 없이 다시 불러도 기다린다"
    );
    assert_eq!(r.row(&id).await.payload["files"][0]["id"], "F1");
    assert_eq!(
        r.held(json!(["F2"])).await,
        id,
        "그림을 바꾸면 그 신고를 고친다"
    );
    assert_eq!(r.row(&id).await.payload["files"][0]["id"], "F2");

    let cancel = r.rpc.call("outputs.cancel", json!({"id": id}));
    as_screen(cancel).await.unwrap();
    assert!(waiting_messages(&r.t.ctx).await.unwrap().is_empty());
    assert_eq!(r.held(json!([])).await, id, "지운 신고도 다시 확인받는다");
    assert_eq!(r.held(json!([])).await, id);
    assert!(r.sent().is_empty());

    let out = r.press(&id, json!([])).await.unwrap();
    assert_eq!(out["images"], 0);
    assert!(r.sent()[0].get("images").is_none());
}

#[tokio::test]
async fn a_refused_report_stays_and_can_be_sent_again() {
    let r = Rig::new().await;
    let id = r.held(json!(["F1"])).await;
    *r.answer.lock().unwrap() = 503;
    let e = r.press(&id, json!([picture()])).await.unwrap_err();
    assert_eq!(e.code(), "unavailable");
    assert_eq!(e.key(), Some("server.error.tting_unavailable"));
    *r.answer.lock().unwrap() = 429;
    let e = r.press(&id, json!([picture()])).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.feedback_limit"));
    let w = waiting_messages(&r.t.ctx).await.unwrap();
    let why = w[0].error.as_ref().unwrap();
    assert_eq!(why["key"], "server.error.feedback_limit");

    // 보내던 중에 앱이 꺼졌으면 다시 기다린다
    let key = id.clone();
    let db = r.t.ctx.app_sqlite().unwrap();
    db.write(move |tx| {
        exec(
            tx,
            "UPDATE outputs SET state = 'sending' WHERE id = ?1",
            [key],
        )
    })
    .await
    .unwrap();
    assert!(waiting_messages(&r.t.ctx).await.unwrap().is_empty());
    tting_task_manager_outputs::boot(&r.t.ctx).await;
    assert_eq!(r.row(&id).await.state, "held");

    *r.answer.lock().unwrap() = 200;
    r.press(&id, json!([picture()])).await.unwrap();
    assert_eq!(r.row(&id).await.state, "sent");
}

#[tokio::test]
async fn pictures_can_follow_a_report_sent_without_them() {
    let r = Rig::new().await;
    r.report(json!([])).await.unwrap();
    assert_eq!(r.sent().len(), 1, "그림이 없으면 바로 나간다");
    let id = r.held(json!(["F1"])).await;
    r.press(&id, json!([picture()])).await.unwrap();
    assert_eq!(r.sent().len(), 2);
    let again = r.report(json!(["F1"])).await.unwrap();
    assert!(again["summary"].as_str().unwrap().contains("already sent"));
    let again = r.report(json!([])).await.unwrap();
    assert!(again["summary"].as_str().unwrap().contains("already sent"));
    assert_eq!(r.sent().len(), 2);
}
