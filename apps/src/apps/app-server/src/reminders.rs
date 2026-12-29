//! 내일 일정을 전날 `reminders.events.at` 부터 한 번씩 알린다. 뒤늦게 잡힌 일정도 자정 전이면 알린다.
//! 모델을 부르지 않는다. 알린 것은 `<data>/reminders.json` 에 적는다.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Timelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tting_task_manager_base::time::{day_range, local};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_config::minute_of;
use tting_task_manager_runtime::Ctx;
use tting_task_manager_server_kit::NoticeLevel;

const EVERY: Duration = Duration::from_secs(60);
const MEMORY_TIMEOUT: Duration = Duration::from_secs(5);
const FILE: &str = "reminders.json";
const EVENTS_SHOWN: usize = 5;

/// `day` 의 일정 가운데 알린 것.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Told {
    day: Option<NaiveDate>,
    events: Vec<String>,
}

fn file(ctx: &Ctx) -> PathBuf {
    ctx.paths.data_dir().join(FILE)
}

fn told_for(ctx: &Ctx, day: NaiveDate) -> Told {
    std::fs::read(file(ctx))
        .ok()
        .and_then(|b| serde_json::from_slice::<Told>(&b).ok())
        .filter(|t| t.day == Some(day))
        .unwrap_or(Told {
            day: Some(day),
            events: Vec::new(),
        })
}

fn write(ctx: &Ctx, told: &Told) -> AppResult<()> {
    let body = serde_json::to_vec(told)?;
    std::fs::create_dir_all(ctx.paths.data_dir())
        .and_then(|_| std::fs::write(file(ctx), body))
        .map_err(AppError::internal)
}

/// 같은 일정인지: 시각이 바뀌면 다시 알린다.
fn event_key(e: &Value) -> String {
    format!("{} {}", e["start"], e["title"])
}

fn event_label(e: &Value) -> String {
    let title = e["title"].as_str().unwrap_or("-");
    let start = e["start"].as_str().and_then(|s| s.parse().ok());
    match start.filter(|_| e["all_day"] != true) {
        Some(t) => format!("{} {title}", local(t).format("%H:%M")),
        None => title.to_string(),
    }
}

fn is_due(ctx: &Ctx, now: DateTime<Utc>) -> bool {
    let cfg = &ctx.config().reminders.events;
    let now = local(now);
    cfg.enabled && minute_of(&cfg.at).is_some_and(|at| now.hour() * 60 + now.minute() >= at)
}

async fn tick(ctx: &Arc<Ctx>, now: DateTime<Utc>) -> AppResult<()> {
    if !is_due(ctx, now) {
        return Ok(());
    }
    let Some(tomorrow) = local(now).date_naive().succ_opt() else {
        return Ok(());
    };
    let (from, to) = day_range(tomorrow);
    let args = json!({"from": from, "to": to});
    let Some(found) = ctx
        .call_rpc_within("memory.events", args, MEMORY_TIMEOUT)
        .await?
    else {
        return Ok(());
    };
    // 며칠짜리 일정은 시작하는 날 전날에만 알린다
    let starts = |e: &&Value| {
        let start = e["start"].as_str().and_then(|s| s.parse().ok());
        start.is_some_and(|t: DateTime<Utc>| t >= from)
    };
    let mut told = told_for(ctx, tomorrow);
    let new: Vec<&Value> = found["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(starts)
        .filter(|e| !told.events.contains(&event_key(e)))
        .collect();
    if new.is_empty() {
        return Ok(());
    }
    told.events.extend(new.iter().map(|e| event_key(e)));
    write(ctx, &told)?;
    let mut shown: Vec<String> = new
        .iter()
        .take(EVENTS_SHOWN)
        .map(|e| event_label(e))
        .collect();
    if new.len() > EVENTS_SHOWN {
        shown.push(format!("+{}", new.len() - EVENTS_SHOWN));
    }
    ctx.events.notice(
        NoticeLevel::Info,
        "server.notice.reminder_events",
        json!({"events": shown.join(" · ")}),
        Some(json!({"screen": "today"})),
    );
    Ok(())
}

pub fn spawn_loops(ctx: Arc<Ctx>) {
    tting_task_manager_runtime::every("reminders.events", EVERY, move || {
        let c = ctx.clone();
        async move { tick(&c, Utc::now()).await }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::broadcast::Receiver;
    use tting_task_manager_server_kit::{Rpc, ServerEvent};
    use tting_task_manager_testkit::TestCtx;

    const ON: &str = "reminders:\n  events: { enabled: true, at: \"18:00\" }\n";

    fn at(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn events(rx: &mut Receiver<ServerEvent>) -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(e) = rx.try_recv() {
            let v = serde_json::to_value(&e).unwrap();
            if let Some(s) = v["data"]["vars"]["events"].as_str() {
                out.push(s.to_string());
            }
        }
        out
    }

    fn memory(t: &TestCtx, items: Value) -> Arc<Rpc> {
        let mut r = Rpc::new();
        r.handle(&t.ctx, "memory.events", move |_c, _: Value| {
            let items = items.clone();
            async move { Ok(json!({"items": items})) }
        });
        Arc::new(r)
    }

    #[tokio::test]
    async fn tomorrow_is_told_once_after_the_hour() {
        let t = TestCtx::sqlite(ON).await;
        let mut rx = t.ctx.events.subscribe();
        let meeting =
            json!({"title": "주간 회의", "start": "2026-12-30T01:00:00Z", "all_day": false});
        let trip = json!({"title": "출장", "start": "2026-12-28T15:00:00Z", "all_day": true});
        let day_off = json!({"title": "휴가", "start": "2026-12-29T15:00:00Z", "all_day": true});
        let r = memory(&t, json!([meeting, trip, day_off]));
        t.ctx.set_rpc(&r);
        tick(&t.ctx, at("2026-12-29T08:59:00Z")).await.unwrap();
        assert!(events(&mut rx).is_empty());
        tick(&t.ctx, at("2026-12-29T09:00:00Z")).await.unwrap();
        assert_eq!(events(&mut rx), ["10:00 주간 회의 · 휴가"]);
        tick(&t.ctx, at("2026-12-29T09:01:00Z")).await.unwrap();
        assert!(events(&mut rx).is_empty());
    }

    #[tokio::test]
    async fn only_the_event_added_later_is_told_again() {
        let t = TestCtx::sqlite(ON).await;
        let mut rx = t.ctx.events.subscribe();
        let told = Told {
            day: "2026-12-30".parse().ok(),
            events: vec!["\"2026-12-30T01:00:00Z\" \"주간 회의\"".into()],
        };
        write(&t.ctx, &told).unwrap();
        let old = json!({"title": "주간 회의", "start": "2026-12-30T01:00:00Z"});
        let new = json!({"title": "치과", "start": "2026-12-30T05:30:00Z"});
        let r = memory(&t, json!([old, new]));
        t.ctx.set_rpc(&r);
        tick(&t.ctx, at("2026-12-29T10:00:00Z")).await.unwrap();
        assert_eq!(events(&mut rx), ["14:30 치과"]);
    }

    #[tokio::test]
    async fn nothing_is_told_or_marked_when_off_or_unreadable() {
        let off = TestCtx::sqlite("{}").await;
        assert!(!is_due(&off.ctx, at("2026-12-29T10:00:00Z")));
        let t = TestCtx::sqlite(ON).await;
        let mut r = Rpc::new();
        r.handle(&t.ctx, "memory.events", |_c, _: Value| async move {
            Err::<Value, _>(AppError::unavailable("memory is starting"))
        });
        let r = Arc::new(r);
        t.ctx.set_rpc(&r);
        tick(&t.ctx, at("2026-12-29T10:00:00Z")).await.unwrap();
        assert!(!file(&t.ctx).exists());
    }
}
