//! 「비서 세팅」에서 켜는 예약 프롬프트의 DB 시험. claude CLI 는 받은 글을 남기고 정해 둔 답을 하는 가짜 스크립트.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use serde_json::{Value, json};
use tting_task_manager_runs::fake::FakeDriver;
use tting_task_manager_runs::testing::jobs;
use tting_task_manager_runs::{Starter, TICKET_WAIT, service_with, starters_on};
use tting_task_manager_runtime::Ctx;
use tting_task_manager_server_kit::Rpc;
use tting_task_manager_testkit::TestCtx;

struct Claude {
    input: PathBuf,
    args: PathBuf,
    answer: PathBuf,
}

impl Claude {
    fn install(t: &TestCtx) -> Self {
        let at = |name: &str| t.home.path().join(name);
        let (bin, me) = (
            at("fake-claude"),
            Self {
                input: at("input.txt"),
                args: at("args.txt"),
                answer: at("answer.json"),
            },
        );
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\ncat > {}\ncat {}\n",
            me.args.display(),
            me.input.display(),
            me.answer.display()
        );
        std::fs::write(&bin, script).unwrap();
        let chmod = std::process::Command::new("chmod")
            .arg("+x")
            .arg(&bin)
            .status();
        assert!(chmod.unwrap().success());
        // SAFETY: 이 바이너리에서 claude 를 띄우는 시험은 하나뿐이다
        unsafe { std::env::set_var("TTING_TASK_MANAGER_CLAUDE_BIN", &bin) };
        me
    }

    fn answers(&self, text: &str) {
        let v =
            json!({"type": "result", "is_error": false, "result": text, "total_cost_usd": 0.001});
        std::fs::write(&self.answer, format!("{v}\n")).unwrap();
    }
}

async fn save(ctx: &Arc<Ctx>, extra: Value) -> tting_task_manager_base::AppResult<Value> {
    let mut v = json!({
        "title": "협업 제안", "prompt": "제안만 골라 줘", "recur": {"kind": "every", "minutes": 60},
        "tools": "none", "notify": true, "enabled": true,
    });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    jobs::save(ctx, serde_json::from_value(v).unwrap()).await
}

async fn finished(ctx: &Arc<Ctx>, id: &str) -> Value {
    for _ in 0..50 {
        let h = jobs::history(ctx, id, Some(1)).await.unwrap();
        if h[0].state != "running" {
            return json!(h[0]);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("작업이 끝나야 한다");
}

async fn memory(ctx: &Arc<Ctx>, mails: Value) -> Arc<Rpc> {
    let mut r = Rpc::new();
    r.handle(ctx, "memory.mails", move |_c, a: Value| {
        assert!(a["since"].is_string(), "{a}");
        let mails = mails.clone();
        async move { Ok(json!({"items": mails})) }
    });
    Arc::new(r)
}

#[tokio::test]
async fn offers_ask_the_model_only_about_new_mail_and_stay_quiet_when_nothing_is_found() {
    if !tting_task_manager_platform::runs_shebang_scripts() {
        return;
    }
    let mail = json!([{
        "title": "협업 제안드립니다", "body": "3월 캠페인", "created_at": "2026-12-29T01:00:00Z",
        "meta": {"from": {"name": "Mina Park", "email": "mina@acme.example"}},
    }]);
    let t = TestCtx::sqlite("profile:\n  avoid: 주말 회의\n").await;
    let ctx = t.ctx.clone();
    service_with(&ctx, Arc::new(FakeDriver::default()), TICKET_WAIT);
    let claude = Claude::install(&t);
    let none = memory(&ctx, json!([])).await;
    ctx.set_rpc(&none);
    let job = save(&ctx, json!({"starter": "offers", "skip_empty": true}))
        .await
        .unwrap();
    let id = job["id"].as_str().unwrap().to_string();
    assert_eq!(
        (&job["starter"], &job["skip_empty"]),
        (&json!("offers"), &json!(true))
    );
    let later = |h: i64| Utc::now() + chrono::Duration::hours(h);
    assert_eq!(jobs::tick(&ctx, later(2)).await.unwrap(), 0);
    assert!(jobs::history(&ctx, &id, None).await.unwrap().is_empty());

    let t2 = TestCtx::sqlite("profile:\n  avoid: 주말 회의\n").await;
    let ctx = t2.ctx.clone();
    service_with(&ctx, Arc::new(FakeDriver::default()), TICKET_WAIT);
    let some = memory(&ctx, mail).await;
    ctx.set_rpc(&some);
    let job = save(&ctx, json!({"starter": "offers", "skip_empty": true}))
        .await
        .unwrap();
    let id = job["id"].as_str().unwrap().to_string();
    let mut notices = ctx.events.subscribe();
    let mut told = || {
        let mut out = Vec::new();
        while let Ok(e) = notices.try_recv() {
            let v = serde_json::to_value(&e).unwrap();
            if let Some(k) = v["data"]["key"].as_str() {
                out.push((k.to_string(), v["data"]["vars"]["text"].clone()));
            }
        }
        out
    };
    claude.answers("NOTHING_NEW");
    assert_eq!(jobs::tick(&ctx, later(2)).await.unwrap(), 1);
    let run = finished(&ctx, &id).await;
    assert_eq!(
        (&run["state"], &run["output"]),
        (&json!("done"), &json!(null))
    );
    assert!(told().is_empty());
    let input = std::fs::read_to_string(&claude.input).unwrap();
    assert!(input.starts_with("제안만 골라 줘"), "{input}");
    assert!(input.contains("### 협업 제안드립니다\nFrom: Mina Park · mina@acme.example"));
    let args = std::fs::read_to_string(&claude.args).unwrap();
    assert!(args.contains("`NOTHING_NEW`") && args.contains("주말 회의"));

    claude.answers("## 제안\n- **Mina Park** 3월 캠페인");
    assert_eq!(jobs::tick(&ctx, later(4)).await.unwrap(), 1);
    finished(&ctx, &id).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        told(),
        [(
            "server.notice.reminder_result".to_string(),
            json!("Mina Park 3월 캠페인")
        )]
    );

    let t3 = TestCtx::sqlite("{}").await;
    let ctx = t3.ctx.clone();
    service_with(&ctx, Arc::new(FakeDriver::default()), TICKET_WAIT);
    let midnight = json!({"kind": "weekly", "weekdays": [0, 1, 2, 3, 4, 5, 6], "at_minute": 0});
    let brief = save(&ctx, json!({"starter": "brief", "recur": midnight}))
        .await
        .unwrap();
    let own = save(&ctx, json!({"recur": midnight})).await.unwrap();
    let due = (Utc::now().date_naive() + chrono::Duration::days(1))
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc();
    let after = |days, hours| due + chrono::Duration::days(days) + chrono::Duration::hours(hours);
    let last =
        async |job: &Value| finished(&ctx, job["id"].as_str().unwrap()).await["state"].clone();
    assert_eq!(jobs::tick(&ctx, after(0, 3)).await.unwrap(), 1);
    assert_eq!(
        (last(&brief).await, last(&own).await),
        (json!("done"), json!("skipped"))
    );
    assert_eq!(jobs::tick(&ctx, after(1, 5)).await.unwrap(), 0);
    assert_eq!(last(&brief).await, "skipped");
}

#[tokio::test]
async fn each_starter_is_kept_once_and_keeps_what_a_save_leaves_out() {
    let t = TestCtx::sqlite("{}").await;
    let ctx = t.ctx.clone();
    let job = save(&ctx, json!({"starter": "saved", "skip_empty": true}))
        .await
        .unwrap();
    assert_eq!(starters_on(&ctx).await.unwrap(), [Starter::Saved]);
    let again = save(&ctx, json!({"starter": "saved"})).await.unwrap_err();
    assert!(matches!(
        again,
        tting_task_manager_base::AppError::Conflict(_)
    ));
    let off = save(&ctx, json!({"id": job["id"], "enabled": false}))
        .await
        .unwrap();
    assert_eq!(
        (&off["starter"], &off["skip_empty"]),
        (&json!("saved"), &json!(true))
    );
    assert!(starters_on(&ctx).await.unwrap().is_empty());
    // 직접 만든 작업은 몇 개든 된다
    for _ in 0..2 {
        assert_eq!(save(&ctx, json!({})).await.unwrap()["skip_empty"], false);
    }
}
