//! 지금 보는 화면. 자리(`route`)는 셸이 바뀔 때마다 알려 오고, 내용은 필요할 때 셸에 물어 받는다(`screen_ask` → `assistant.screen_answer`).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_runtime::Ctx;
use tting_task_manager_skills::slots;

use crate::{RULES, service};

const ASK_EVENT: &str = "screen_ask";
/// 말을 보낼 때 함께 싣는 화면. 더 필요하면 모델이 `current_screen` 으로 읽는다
const ASIDE_CHARS: usize = 2_000;
const ASIDE_WITHIN: Duration = Duration::from_millis(1_500);
pub(crate) const READ_CHARS: usize = 6_000;
pub(crate) const READ_WITHIN: Duration = Duration::from_secs(8);
/// 누르기는 사람이 확인 창에 답하기를 기다릴 수 있다. 셸은 이보다 먼저 접는다
pub(crate) const USE_WITHIN: Duration = Duration::from_secs(100);

type Answer = Result<Value, String>;

#[derive(Default)]
pub(crate) struct Screen {
    seen: Mutex<Seen>,
    waiting: Mutex<HashMap<String, oneshot::Sender<Answer>>>,
    /// 대화마다 마지막으로 실어 보낸 화면. 그대로면 다시 싣지 않는다
    told: Mutex<HashMap<String, u64>>,
}

#[derive(Default, Clone)]
struct Seen {
    route: Value,
    /// 마지막으로 자리를 알려 온 창. 창이 여럿이어도 이 창만 답한다
    client: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct SeenArgs {
    screen: Value,
    client: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct AnswerArgs {
    id: String,
    value: Option<Value>,
    error: Option<String>,
}

impl Screen {
    pub(crate) fn see(&self, a: SeenArgs) {
        *self.seen.lock().expect("seen lock") = Seen {
            route: a.screen,
            client: a.client,
        };
    }

    pub(crate) fn route(&self) -> Value {
        self.seen.lock().expect("seen lock").route.clone()
    }

    /// 기다리는 물음이 없으면(늦었거나 두 번째 답이면) 버린다.
    pub(crate) fn answer(&self, a: AnswerArgs) -> bool {
        let tx = self.waiting.lock().expect("waiting lock").remove(&a.id);
        let answer = a.error.map_or(Ok(a.value.unwrap_or_default()), Err);
        tx.is_some_and(|tx| tx.send(answer).is_ok())
    }
}

pub(crate) async fn ask(ctx: &Arc<Ctx>, mut args: Value, within: Duration) -> AppResult<Value> {
    let screen = &service(ctx).screen;
    let client = screen.seen.lock().expect("seen lock").client.clone();
    let client =
        client.ok_or_else(|| AppError::unavailable("the tting-task-manager window is not open"))?;
    let id = tting_task_manager_base::ids::new_id();
    let (tx, rx) = oneshot::channel();
    let waiting = Waiting {
        screen,
        id: id.clone(),
    };
    screen
        .waiting
        .lock()
        .expect("waiting lock")
        .insert(id.clone(), tx);
    args["id"] = json!(id);
    args["client"] = json!(client);
    args["ms"] = json!(within.as_millis() as u64);
    ctx.events.emit(ASK_EVENT, args);
    let got = tokio::time::timeout(within, rx).await;
    drop(waiting);
    match got {
        Ok(Ok(Ok(v))) => Ok(v),
        Ok(Ok(Err(why))) => Err(AppError::invalid(why)),
        _ => Err(AppError::unavailable("the screen did not answer in time")),
    }
}

/// 답을 받지 못하고 그만 기다려도 자리를 비운다.
struct Waiting<'a> {
    screen: &'a Screen,
    id: String,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut all = self.screen.waiting.lock().expect("waiting lock");
        all.remove(&self.id);
    }
}

pub(crate) async fn read(
    ctx: &Arc<Ctx>,
    max: usize,
    find: Option<&str>,
    within: Duration,
) -> AppResult<Value> {
    ask(ctx, json!({"op": "read", "max": max, "find": find}), within).await
}

/// 모델에게 가는 말 뒤에 붙일 화면. 화면을 못 읽으면 자리만 알리고, 자리도 모르면 붙이지 않는다.
pub(crate) async fn aside(ctx: &Arc<Ctx>, session: &str) -> AppResult<Option<Aside>> {
    let screen = &service(ctx).screen;
    let now = match read(ctx, ASIDE_CHARS, None, ASIDE_WITHIN).await {
        Ok(v) if v["hidden"] == true => return Ok(None),
        Ok(v) => v,
        Err(e) => {
            tracing::debug!(error = %e, "the screen was not read for the message");
            json!({})
        }
    };
    let route = screen.route();
    if route.is_null() {
        return Ok(None);
    }
    let title = now["title"].as_str().filter(|s| !s.is_empty());
    let text = now["text"].as_str().filter(|s| !s.is_empty());
    let mut h = DefaultHasher::new();
    (route.to_string(), title, text).hash(&mut h);
    let mark = h.finish();
    let skills = ctx.skills.get();
    let same = screen.told.lock().expect("told lock").get(session) == Some(&mark);
    let text = if same {
        skills.render(RULES, "screen-same", &slots! {})?
    } else {
        skills.render(
            RULES,
            "screen",
            &slots! {
                "route" => route.to_string(),
                "title" => title,
                "content" => text,
            },
        )?
    };
    Ok(Some(Aside { text, mark }))
}

pub(crate) struct Aside {
    pub(crate) text: String,
    mark: u64,
}

/// 실어 보낸 뒤에 적는다. 보내지 못했으면 다음 말에 다시 싣는다.
pub(crate) fn told(ctx: &Arc<Ctx>, session: &str, aside: &Aside) {
    let screen = &service(ctx).screen;
    let mut told = screen.told.lock().expect("told lock");
    told.insert(session.to_string(), aside.mark);
}

#[cfg(test)]
mod tests {
    use tting_task_manager_testkit::TestCtx;

    use super::*;

    fn see(ctx: &Arc<Ctx>, route: Value) {
        service(ctx).screen.see(SeenArgs {
            screen: route,
            client: Some("W1".into()),
        });
    }

    fn answer_all(ctx: &Arc<Ctx>, view: Value) {
        let (mut events, c) = (ctx.events.subscribe(), ctx.clone());
        tokio::spawn(async move {
            while let Ok(ev) = events.recv().await {
                if ev.kind == ASK_EVENT {
                    service(&c).screen.answer(AnswerArgs {
                        id: ev.data["id"].as_str().unwrap().to_string(),
                        value: Some(view.clone()),
                        error: None,
                    });
                }
            }
        });
    }

    #[tokio::test]
    async fn a_message_carries_the_screen_once_until_it_changes() {
        let t = TestCtx::new("{}");
        let c = &t.ctx;
        assert!(aside(c, "S1").await.unwrap().is_none(), "아는 화면이 없다");
        see(c, json!({"screen": "plugin", "key": "ledger"}));
        answer_all(
            c,
            json!({"title": "가계부", "text": "tab \"예산\" [a1] selected"}),
        );
        let first = aside(c, "S1").await.unwrap().unwrap();
        for part in [
            "[My screen]",
            "\"key\":\"ledger\"",
            "가계부",
            "tab \"예산\" [a1] selected",
        ] {
            assert!(first.text.contains(part), "{part} in {}", first.text);
        }
        assert_eq!(aside(c, "S1").await.unwrap().unwrap().text, first.text);
        told(c, "S1", &first);
        let again = aside(c, "S1").await.unwrap().unwrap();
        assert!(again.text.contains("The same as with my last message"));
        assert_eq!(aside(c, "S2").await.unwrap().unwrap().text, first.text);
        see(c, json!({"screen": "tasks"}));
        let moved = aside(c, "S1").await.unwrap().unwrap();
        assert!(moved.text.contains("\"screen\":\"tasks\""));
    }

    #[tokio::test]
    async fn a_silent_or_hidden_window_does_not_hold_the_message() {
        let t = TestCtx::new("{}");
        see(&t.ctx, json!({"screen": "today"}));
        let place = aside(&t.ctx, "S1").await.unwrap().unwrap().text;
        assert!(place.contains("\"screen\":\"today\""));
        assert!(!place.contains("Showing:"), "{place}");
        assert!(service(&t.ctx).screen.waiting.lock().unwrap().is_empty());
        answer_all(&t.ctx, json!({"hidden": true}));
        assert!(aside(&t.ctx, "S1").await.unwrap().is_none());
    }
}
