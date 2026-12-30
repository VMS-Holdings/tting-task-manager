//! 화면 도구와 `assistant.*` RPC. 대화를 실제로 보내는 길은 chat 크레이트의 엔진 시험이 본다.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tting_task_manager_base::AppResult;
use tting_task_manager_mcp::{ToolCtx, ToolRegistry};
use tting_task_manager_model::{JsonModel, ModelCall, ModelOutput};
use tting_task_manager_server_kit::{Rpc, as_screen};
use tting_task_manager_testkit::TestCtx;

const SKILLS: [&str; 1] = ["app-sessions/app-mcp-tools-screen"];

#[tokio::test]
async fn screen_tools_tell_and_open_the_screen() {
    let t = TestCtx::new("{}");
    let c = t.ctx.clone();
    let mut reg = ToolRegistry::new("tting-task-manager", &SKILLS);
    tting_task_manager_assistant::tools(c.clone(), &mut reg).unwrap();
    let mut names = reg.names();
    names.sort();
    assert_eq!(names, ["current_screen", "open_screen", "use_screen"]);

    let unknown = reg
        .call("current_screen", json!({}), ToolCtx::default())
        .await
        .unwrap();
    assert!(unknown.result["screen"].is_null());

    let rpc = tting_task_manager_assistant::rpc(c.clone());
    rpc.call(
        "assistant.screen",
        json!({"screen": {"screen": "settings", "tab": "models"}}),
    )
    .await
    .unwrap();
    let now = reg
        .call("current_screen", json!({}), ToolCtx::default())
        .await
        .unwrap();
    assert_eq!(
        now.result["screen"],
        json!({"screen": "settings", "tab": "models"})
    );
    assert!(now.summary.contains("settings"));

    assert!(
        now.result["not_read"].is_string(),
        "대화 밖에는 자리만 알린다"
    );

    let plugin = json!({"screen": "plugin", "plugin": "ledger"});
    let out = reg
        .call("open_screen", plugin, ToolCtx::default())
        .await
        .unwrap();
    assert_eq!(
        out.result["route"],
        json!({"screen": "plugin", "key": "ledger"})
    );
    let no_id = json!({"screen": "plugin"});
    assert!(
        reg.call("open_screen", no_id, ToolCtx::default())
            .await
            .is_err()
    );

    let mut events = c.events.subscribe();
    let out = reg
        .call(
            "open_screen",
            json!({"screen": "settings", "tab": " assistant ", "task": ""}),
            ToolCtx::default(),
        )
        .await
        .unwrap();
    let route = json!({"screen": "settings", "tab": "assistant"});
    assert_eq!(out.result["route"], route);
    let ev = events.recv().await.unwrap();
    assert_eq!(
        (ev.kind.as_str(), &ev.data["route"]),
        ("open_screen", &route)
    );

    assert!(
        reg.call(
            "open_screen",
            json!({"screen": "nowhere"}),
            ToolCtx::default()
        )
        .await
        .is_err()
    );
}

/// 셸 대신 `screen_ask` 에 답한다. 받은 물음을 모두 적어 둔다.
fn shell(t: &TestCtx, rpc: &Arc<Rpc>, answer: Value) -> Arc<Mutex<Vec<Value>>> {
    let asked: Arc<Mutex<Vec<Value>>> = Arc::default();
    let (mut events, rpc, log) = (t.ctx.events.subscribe(), rpc.clone(), asked.clone());
    tokio::spawn(async move {
        while let Ok(ev) = events.recv().await {
            if ev.kind != "screen_ask" {
                continue;
            }
            let mut reply = answer.clone();
            reply["id"] = ev.data["id"].clone();
            log.lock().unwrap().push(ev.data);
            rpc.call("assistant.screen_answer", reply).await.unwrap();
        }
    });
    asked
}

fn talk(session: &str) -> ToolCtx {
    ToolCtx {
        session_id: Some(session.into()),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_conversation_reads_the_window_and_only_the_assistant_presses_it() {
    let t = TestCtx::sqlite("{}").await;
    let c = t.ctx.clone();
    let rpc = Arc::new(tting_task_manager_assistant::rpc(c.clone()));
    let mut reg = ToolRegistry::new("tting-task-manager", &SKILLS);
    tting_task_manager_assistant::tools(c.clone(), &mut reg).unwrap();
    let chat = tting_task_manager_chat::create_room(&c, None, None, None, None)
        .await
        .unwrap();

    let read = || reg.call("current_screen", json!({"find": "식비"}), talk(&chat.id));
    let none = read().await.unwrap();
    assert_eq!(
        none.result["not_read"],
        "the tting-task-manager window is not open"
    );

    let route = json!({"screen": "plugin", "key": "ledger"});
    let here = json!({"screen": route, "client": "W1"});
    rpc.call("assistant.screen", here).await.unwrap();
    let view = json!({"title": "가계부", "text": "button \"식비\" [a1]", "label": "식비", "asked": "refused"});
    let asked = shell(&t, &rpc, json!({"value": view}));
    let got = read().await.unwrap().result;
    assert_eq!(
        got,
        json!({"screen": route, "title": "가계부", "content": "button \"식비\" [a1]"})
    );
    let first = asked.lock().unwrap()[0].clone();
    assert_eq!(
        (&first["client"], &first["op"], &first["find"]),
        (&json!("W1"), &json!("read"), &json!("식비"))
    );

    let press = json!({"ref": "a1", "action": "press"});
    let err = reg
        .call("use_screen", press.clone(), talk(&chat.id))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("only the AI assistant"), "{err}");
    assert_eq!(asked.lock().unwrap().len(), 1, "셸까지 가지 않는다");

    let id = chat.id.clone();
    let db = c.app_sqlite().unwrap();
    db.write(move |tx| {
        tting_task_manager_db::exec(
            tx,
            "INSERT INTO assistant_sessions (session_id, at) VALUES (?1, 0)",
            [&id],
        )
    })
    .await
    .unwrap();
    let out = reg.call("use_screen", press, talk(&chat.id)).await.unwrap();
    assert!(out.summary.contains("식비") && out.summary.contains("refused"));
    assert_eq!(out.result["content"], "button \"식비\" [a1]");
    let empty = json!({"ref": "a1", "action": "fill", "value": ""});
    reg.call("use_screen", empty, talk(&chat.id)).await.unwrap();
    assert_eq!(asked.lock().unwrap()[2]["value"], "");
    let bare = json!({"ref": "a1", "action": "fill"});
    assert!(reg.call("use_screen", bare, talk(&chat.id)).await.is_err());
}

#[tokio::test]
async fn what_the_shell_could_not_do_is_told_to_the_model() {
    let t = TestCtx::sqlite("{}").await;
    let c = t.ctx.clone();
    let rpc = Arc::new(tting_task_manager_assistant::rpc(c.clone()));
    let mut reg = ToolRegistry::new("tting-task-manager", &SKILLS);
    tting_task_manager_assistant::tools(c.clone(), &mut reg).unwrap();
    let chat = tting_task_manager_chat::create_room(&c, None, None, None, None)
        .await
        .unwrap();
    rpc.call(
        "assistant.screen",
        json!({"screen": {"screen": "today"}, "client": "W1"}),
    )
    .await
    .unwrap();
    shell(&t, &rpc, json!({"error": "read the screen again"}));
    let got = reg
        .call("current_screen", json!({}), talk(&chat.id))
        .await
        .unwrap();
    assert_eq!(got.result["not_read"], "read the screen again");
    let late = json!({"id": "gone", "value": {}});
    let late = rpc.call("assistant.screen_answer", late).await.unwrap();
    assert_eq!(late["ok"], false);
}

#[tokio::test]
async fn only_an_assistant_conversation_can_be_continued() {
    let t = TestCtx::sqlite("{}").await;
    let rpc = tting_task_manager_assistant::rpc(t.ctx.clone());
    let err = rpc
        .call(
            "assistant.send",
            json!({"session": "S-NOT-OURS", "text": "open settings"}),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not an assistant conversation"));
    // 글 없이 첨부만도 받는다
    let args = json!({"session": "S-NOT-OURS", "files": ["f1"]});
    let err = rpc.call("assistant.send", args).await.unwrap_err();
    assert!(err.to_string().contains("not an assistant conversation"));
}

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><circle cx="48" cy="48" r="40" fill="orange"/></svg>"#;

/// 받은 입력을 적어 두고 정해 둔 답을 돌려주는 모델.
struct Painter {
    answer: Value,
    seen: Mutex<Vec<Value>>,
}

#[async_trait::async_trait]
impl JsonModel for Painter {
    async fn run(&self, call: ModelCall<'_>) -> AppResult<ModelOutput> {
        self.seen
            .lock()
            .unwrap()
            .push(serde_json::from_str(call.input).unwrap());
        Ok(ModelOutput {
            value: self.answer.clone(),
            cost_usd: 0.0,
            engine: tting_task_manager_base::chat_models::Engine::Claude,
        })
    }
}

async fn made(rpc: &Rpc) -> Value {
    as_screen(rpc.call("assistant.make_character", json!({})))
        .await
        .unwrap();
    for _ in 0..200 {
        let v = rpc.call("assistant.get", json!({})).await.unwrap();
        if v["making"] == false {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the character was not made in time");
}

#[tokio::test]
async fn the_character_is_made_from_the_persona_and_my_files() {
    let t = TestCtx::new("assistant:\n  name: 띵이\n  look: 둥근 로봇\n");
    let c = t.ctx.clone();
    let painter = Arc::new(Painter {
        answer: Value::Null,
        seen: Mutex::new(vec![]),
    });
    tting_task_manager_assistant::with_painter(&c, painter.clone());
    let rpc = tting_task_manager_assistant::rpc(c.clone());

    let none = rpc.call("assistant.get", json!({})).await.unwrap();
    assert_eq!(
        (&none["sources"], &none["character"], &none["making"]),
        (&json!([]), &Value::Null, &json!(false))
    );
    assert!(
        rpc.call("assistant.make_character", json!({}))
            .await
            .is_err(),
        "only the screen may spend the model"
    );

    let put = |v: Value| rpc.call("assistant.source_put", v);
    let png = put(json!({"name": "me.png", "mime": "image/png", "offset": 0, "data": STANDARD.encode(b"PNG")}))
        .await
        .unwrap();
    assert_eq!((&png["name"], &png["size"]), (&json!("me.png"), &json!(3)));
    let clip = put(json!({"name": "wave.mp4", "mime": "video/mp4", "offset": 0, "data": STANDARD.encode(b"MP4")}))
        .await
        .unwrap();
    put(json!({"id": clip["id"], "offset": 0, "data": STANDARD.encode(b"STILL"), "poster": true}))
        .await
        .unwrap();

    let failed = made(&rpc).await;
    assert!(failed["character"].is_null());
    assert!(
        failed["error"]
            .as_str()
            .unwrap()
            .contains("no usable character")
    );
    let input = painter.seen.lock().unwrap()[0].clone();
    assert_eq!(
        (&input["name"], &input["look"]),
        (&json!("띵이"), &json!("둥근 로봇"))
    );
    let paths: Vec<&str> = input["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert!(
        paths[0].ends_with("me.png") && paths[1].ends_with("poster.png"),
        "{paths:?}"
    );
}

#[tokio::test]
async fn made_moods_are_my_file_or_a_drawn_picture() {
    let t = TestCtx::new("{}");
    let c = t.ctx.clone();
    let rpc = {
        // 파일 id 를 알아야 답을 정할 수 있어 먼저 파일을 넣는다
        let dir = c.paths.assistant_dir();
        std::fs::create_dir_all(dir.join("source/F1")).unwrap();
        std::fs::write(dir.join("source/F1/me.png"), b"PNG").unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            json!({"sources": [{"id": "F1", "name": "me.png", "mime": "image/png", "size": 3}]})
                .to_string(),
        )
        .unwrap();
        let answer = json!({"moods": {
            "idle": {"source": "F1", "svg": null},
            "called": {"source": null, "svg": SVG},
            "listen": {"source": null, "svg": "<svg onload=\"x()\"></svg>"},
            "think": {"source": null, "svg": null},
            "speak": {"source": null, "svg": SVG},
        }});
        tting_task_manager_assistant::with_painter(
            &c,
            Arc::new(Painter {
                answer,
                seen: Mutex::new(vec![]),
            }),
        );
        tting_task_manager_assistant::rpc(c.clone())
    };
    let mut events = c.events.subscribe();
    let v = made(&rpc).await;
    assert!(v["error"].is_null());
    assert_eq!(
        v["character"]["moods"],
        json!({"idle": {"kind": "source", "source": "F1"}, "called": {"kind": "svg"}, "speak": {"kind": "svg"}})
    );
    assert_eq!(events.recv().await.unwrap().data["scope"], "assistant");

    let read = |v: Value| rpc.call("assistant.media_read", v);
    let drawn = read(json!({"mood": "called"})).await.unwrap();
    assert_eq!(drawn["mime"], "image/svg+xml");
    assert_eq!(
        STANDARD.decode(drawn["data"].as_str().unwrap()).unwrap(),
        SVG.as_bytes()
    );
    let mine = read(json!({"mood": "idle"})).await.unwrap();
    assert_eq!(
        (&mine["mime"], &mine["size"]),
        (&json!("image/png"), &json!(3))
    );
    assert!(read(json!({"mood": "listen"})).await.is_err());

    rpc.call("assistant.source_delete", json!({"id": "F1"}))
        .await
        .unwrap();
    let after = rpc.call("assistant.get", json!({})).await.unwrap();
    assert_eq!(after["sources"], json!([]));
    assert!(after["character"]["moods"].get("idle").is_none());
}
