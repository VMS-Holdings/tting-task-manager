//! 터미널에서 띄운 Claude Code 의 승인. hook 이 `terminal.ask` 로 기다리는 동안 터미널의 확인 창도 떠 있고, 먼저 온 답을 쓴다.
//! 묻는 것은 메모리에만 두고, 폰이 목록을 부를 때만 컴퓨터 밖으로 나간다.

mod shown;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_config::EditOp;
use tting_task_manager_runtime::Ctx;
use tting_task_manager_server_kit::{
    NoArgs, NoticeLevel, Rpc, require_person, require_screen, serve_local,
};
use tting_task_manager_skillhub::approval_hook;

use crate::{SCOPE as REMOTE, Service, State, service};
use shown::{Shown, shown};

const SCOPE: &str = "terminal";
/// 자리에 있는 사람은 그 전에 터미널에서 답한다.
const NOTICE_AFTER: Duration = Duration::from_secs(15);
const ASKS_MAX: usize = 50;
/// 고르거나 적어서 답하는 도구라 허용 · 거부로 답할 수 없다.
const ANSWERED_IN_WORDS: [&str; 2] = ["AskUserQuestion", "ExitPlanMode"];

#[derive(Deserialize)]
struct AskArgs {
    session: String,
    #[serde(default)]
    cwd: PathBuf,
    tool: String,
    #[serde(default)]
    input: Value,
}

#[derive(Deserialize)]
struct SettledArgs {
    event: String,
    session: String,
    tool: Option<String>,
    #[serde(default)]
    input: Value,
}

#[derive(Deserialize)]
struct AnswerArgs {
    id: String,
    allow: bool,
    #[serde(default)]
    _via: Value,
}

#[derive(Deserialize)]
struct OnArgs {
    on: bool,
}

#[derive(Clone, Serialize)]
struct Card {
    id: String,
    tool: String,
    project: Option<String>,
    #[serde(flatten)]
    shown: Shown,
    at: DateTime<Utc>,
}

pub(crate) struct Ask {
    card: Card,
    session: String,
    input: Value,
    answer: oneshot::Sender<bool>,
}

fn subject(id: &str) -> String {
    format!("approval:terminal:{id}")
}

impl SettledArgs {
    fn settles(&self, a: &Ask) -> bool {
        if a.session != self.session {
            return false;
        }
        match self.event.as_str() {
            "PostToolUse" | "PostToolUseFailure" => {
                self.tool.as_ref() == Some(&a.card.tool) && self.input == a.input
            }
            _ => true,
        }
    }
}

impl Service {
    fn takes_terminal(&self) -> bool {
        let on = self.ctx.config().remote.terminal_approvals;
        on && self.link() == State::Online
    }

    /// 목록에서 뺀다. 답을 보내지 않고 버리면 hook 은 아무 답 없이 끝나고 터미널의 창만 남는다.
    fn take_asks(&self, gone: impl Fn(&Ask) -> bool) -> Vec<Ask> {
        let mut asks = self.asks.lock().expect("terminal asks lock");
        let taken: Vec<Ask> = asks.extract_if(.., |a| gone(a)).collect();
        drop(asks);
        for a in &taken {
            self.ctx.events.resolved(&subject(&a.card.id));
        }
        if !taken.is_empty() {
            self.ctx.events.changed(SCOPE);
        }
        taken
    }

    pub(crate) fn drop_asks(&self) {
        self.take_asks(|_| true);
    }

    fn cards(&self) -> Vec<Card> {
        let asks = self.asks.lock().expect("terminal asks lock");
        asks.iter().map(|a| a.card.clone()).collect()
    }

    fn answer(&self, id: &str, allow: bool) -> AppResult<()> {
        let late = || {
            AppError::not_found(format!("terminal approval {id}"))
                .with_key("server.error.terminal_answered", Default::default())
        };
        let a = self.take_asks(|a| a.card.id == id).pop().ok_or_else(late)?;
        tracing::info!(tool = %a.card.tool, allow, "terminal approval answered");
        a.answer.send(allow).map_err(|_| late())
    }
}

/// hook 이 끊겨(터미널에서 거부했거나 창을 닫음) 기다리던 일이 버려져도 카드를 거둔다.
struct Waiting {
    svc: Arc<Service>,
    id: String,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.svc.take_asks(|a| a.card.id == self.id);
    }
}

fn add(svc: &Arc<Service>, a: AskArgs, answer: oneshot::Sender<bool>) -> Option<Waiting> {
    let id = tting_task_manager_base::ids::new_id();
    let project = a.cwd.file_name().map(|n| n.to_string_lossy().into_owned());
    let card = Card {
        id: id.clone(),
        shown: shown(&a.tool, &a.input, &a.cwd),
        tool: a.tool,
        project,
        at: Utc::now(),
    };
    let mut asks = svc.asks.lock().expect("terminal asks lock");
    if asks.len() >= ASKS_MAX {
        return None;
    }
    asks.push(Ask {
        card,
        session: a.session,
        input: a.input,
        answer,
    });
    drop(asks);
    svc.ctx.events.changed(SCOPE);
    Some(Waiting {
        svc: svc.clone(),
        id,
    })
}

async fn ask(svc: Arc<Service>, a: AskArgs) -> AppResult<Value> {
    let none = json!({"allow": null});
    if !svc.takes_terminal() || ANSWERED_IN_WORDS.contains(&a.tool.as_str()) {
        return Ok(none);
    }
    let folder = a.cwd.file_name().map(|n| n.to_string_lossy().into_owned());
    let (tx, mut rx) = oneshot::channel();
    let Some(waiting) = add(&svc, a, tx) else {
        return Ok(none);
    };
    let allow = match tokio::time::timeout(NOTICE_AFTER, &mut rx).await {
        Ok(answer) => answer.ok(),
        Err(_) => {
            svc.ctx.events.notice_about(
                &subject(&waiting.id),
                NoticeLevel::Info,
                "server.notice.approval_terminal",
                json!({"project": folder.unwrap_or_default()}),
                None,
            );
            let left = approval_hook::WAIT - NOTICE_AFTER;
            let answer = tokio::time::timeout(left, rx).await;
            answer.ok().and_then(Result::ok)
        }
    };
    Ok(json!({"allow": allow}))
}

/// hook 을 넣고 뺀 뒤에 설정을 고친다. 끌 때는 설정이 먼저라 hook 을 못 빼도 더 묻지 않는다.
async fn switch(ctx: &Arc<Ctx>, on: bool) -> AppResult<()> {
    let svc = service(ctx);
    if on {
        write_hook(svc.claude_dir(), true).await?;
    }
    let key = ["remote", "terminal_approvals"];
    tting_task_manager_config::edit_config_file(&ctx.paths, None, &[EditOp::set(&key, on)])?;
    ctx.reload_config()?;
    ctx.events
        .changed_with("settings", json!({"path": key.join(".")}));
    ctx.events.changed(REMOTE);
    if !on {
        svc.drop_asks();
        write_hook(svc.claude_dir(), false).await?;
    }
    Ok(())
}

async fn write_hook(dir: PathBuf, on: bool) -> AppResult<()> {
    let write = move || {
        if on && !dir.is_dir() {
            return Err(AppError::not_found("the Claude Code settings folder")
                .with_key("server.error.no_claude_code", Default::default()));
        }
        approval_hook::set(&dir, on.then(approval_hook::cli).as_deref())
    };
    tokio::task::spawn_blocking(write)
        .await
        .map_err(AppError::internal)?
}

/// 켜 두었는데 앱이 옮겨졌거나 hook 이 빠졌으면 다시 넣는다. 꺼져 있을 때는 다른 사본이 넣은 것일 수 있어 건드리지 않는다.
pub(crate) async fn keep_hook(svc: Arc<Service>) {
    if !svc.ctx.config().remote.terminal_approvals {
        return;
    }
    let dir = svc.claude_dir();
    let current = |d: &Path| approval_hook::is_current(d, &approval_hook::cli());
    if !current(&dir)
        && let Err(e) = write_hook(dir, true).await
    {
        tracing::warn!(error = %e, "the approval hook was not put back");
    }
}

pub(crate) fn rpc(ctx: &Arc<Ctx>, r: &mut Rpc) {
    r.handle(ctx, "terminal.approvals", |c, _: NoArgs| async move {
        Ok(json!({"items": service(&c).cards()}))
    });
    r.handle(ctx, "terminal.answer", |c, a: AnswerArgs| async move {
        require_person()?;
        if !a._via["plugin"].is_null() {
            return Err(AppError::forbidden("plugins cannot answer an approval"));
        }
        service(&c).answer(&a.id, a.allow)?;
        Ok(json!({"ok": true}))
    });
    r.handle(
        ctx,
        "remote.set_terminal_approvals",
        |c, a: OnArgs| async move {
            require_screen()?;
            switch(&c, a.on).await?;
            Ok(json!({"ok": true}))
        },
    );
}

pub async fn serve_hook(ctx: Arc<Ctx>) {
    let rpc = Arc::new(hook_rpc(&ctx));
    if let Err(e) = serve_local(&ctx.paths.hook_dir(), rpc).await {
        tracing::warn!(error = %e, "terminal approvals cannot be asked");
    }
}

/// 명령줄 도구의 hook 이 부르는 것. 앱 포트에는 싣지 않는다.
fn hook_rpc(ctx: &Arc<Ctx>) -> Rpc {
    let mut r = Rpc::new();
    r.handle(ctx, "terminal.ask", |c, a: AskArgs| async move {
        ask(service(&c), a).await
    });
    r.handle(ctx, "terminal.settled", |c, a: SettledArgs| async move {
        service(&c).take_asks(|ask| a.settles(ask));
        Ok(json!({"ok": true}))
    });
    r
}

#[cfg(test)]
mod tests {
    use tting_task_manager_server_kit::{as_remote, as_screen};
    use tting_task_manager_testkit::TestCtx;

    use super::*;

    const ON: &str = "remote: { enabled: true, terminal_approvals: true }";

    fn online(yml: &str) -> TestCtx {
        let t = TestCtx::new(yml);
        service(&t.ctx).set(State::Online);
        t
    }

    fn asks(session: &str, command: &str) -> Value {
        json!({
            "session": session, "cwd": "/w/shop",
            "tool": "Bash", "input": {"command": command},
        })
    }

    fn start(t: &TestCtx, args: Value) -> tokio::task::JoinHandle<Value> {
        let r = hook_rpc(&t.ctx);
        tokio::spawn(async move { r.call("terminal.ask", args).await.unwrap() })
    }

    async fn cards(t: &TestCtx, n: usize) -> Vec<Value> {
        for _ in 0..1000 {
            let v = outer(t).call("terminal.approvals", json!({})).await;
            let items = v.unwrap()["items"].as_array().unwrap().clone();
            if items.len() == n {
                return items;
            }
            tokio::task::yield_now().await;
        }
        panic!("never {n} cards");
    }

    fn outer(t: &TestCtx) -> Rpc {
        let mut r = Rpc::new();
        rpc(&t.ctx, &mut r);
        r
    }

    #[tokio::test]
    async fn a_person_on_the_phone_answers_once() {
        let t = online(ON);
        for allow in [true, false] {
            let hook = start(&t, asks("S", "npm test"));
            let card = cards(&t, 1).await.remove(0);
            assert_eq!(
                (&card["tool"], &card["project"], &card["detail"]),
                (&json!("Bash"), &json!("shop"), &json!("npm test"))
            );
            assert_eq!(card["risk"], "high");
            let answer = json!({"id": card["id"], "allow": allow});
            let r = outer(&t);
            let e = r.call("terminal.answer", answer.clone()).await.unwrap_err();
            assert_eq!(
                e.key(),
                Some("server.error.screen_only"),
                "로컬 프로세스는 답하지 못한다"
            );
            let mut plugin = answer.clone();
            plugin["_via"] = json!({"plugin": "x"});
            let e = as_screen(r.call("terminal.answer", plugin))
                .await
                .unwrap_err();
            assert_eq!(e.code(), "forbidden");

            as_remote(r.call("terminal.answer", answer.clone()))
                .await
                .unwrap();
            assert_eq!(hook.await.unwrap(), json!({"allow": allow}));
            let e = as_remote(r.call("terminal.answer", answer))
                .await
                .unwrap_err();
            assert_eq!(
                (e.code(), e.key()),
                ("not_found", Some("server.error.terminal_answered"))
            );
        }
        cards(&t, 0).await;
    }

    #[tokio::test]
    async fn nothing_waits_when_it_is_off_or_cannot_be_answered_with_yes_or_no() {
        let off = online("remote: { enabled: true }");
        let unlinked = online(ON);
        service(&unlinked.ctx).set(State::Connecting);
        for t in [&off, &unlinked] {
            let got = start(t, asks("S", "ls")).await.unwrap();
            assert_eq!(got, json!({"allow": null}));
        }
        let t = online(ON);
        for tool in ANSWERED_IN_WORDS {
            let got = start(&t, json!({"session": "S", "tool": tool})).await;
            assert_eq!(got.unwrap(), json!({"allow": null}), "{tool}");
        }
    }

    #[tokio::test]
    async fn an_answer_in_the_terminal_takes_only_its_own_cards_away() {
        let t = online(ON);
        let first = start(&t, asks("S", "ls"));
        cards(&t, 1).await;
        let second = start(&t, asks("S", "pwd"));
        cards(&t, 2).await;
        let third = start(&t, asks("S", "ls -l"));
        cards(&t, 3).await;
        let other = start(&t, asks("S2", "ls"));
        cards(&t, 4).await;

        let settle = async |event: &str, mut args: Value| {
            args["event"] = json!(event);
            let r = hook_rpc(&t.ctx);
            r.call("terminal.settled", args).await.unwrap();
        };
        let none = json!({"allow": null});
        settle("PostToolUse", asks("S", "ls")).await;
        assert_eq!(first.await.unwrap(), none);
        cards(&t, 3).await;
        settle("Stop", json!({"session": "S"})).await;
        assert_eq!(second.await.unwrap(), none);
        assert_eq!(third.await.unwrap(), none);
        cards(&t, 1).await;

        service(&t.ctx).set(State::Off);
        assert_eq!(other.await.unwrap(), none);
        cards(&t, 0).await;
    }

    #[tokio::test]
    async fn a_hook_that_is_gone_takes_its_card_with_it() {
        let t = online(ON);
        let hook = start(&t, asks("S", "ls"));
        cards(&t, 1).await;
        hook.abort();
        cards(&t, 0).await;
    }

    #[tokio::test(start_paused = true)]
    async fn the_phone_is_told_only_when_nobody_answers_at_the_desk() {
        let t = online(ON);
        let mut events = t.ctx.events.subscribe();
        let mut told = || {
            let mut out = Vec::new();
            while let Ok(e) = events.try_recv() {
                if e.kind == "notice" {
                    out.push(e.data["key"].clone());
                }
            }
            out
        };
        let quick = start(&t, asks("S", "ls"));
        cards(&t, 1).await;
        service(&t.ctx).drop_asks();
        quick.await.unwrap();
        assert!(told().is_empty());

        let slow = start(&t, asks("S", "ls"));
        cards(&t, 1).await;
        tokio::time::sleep(NOTICE_AFTER + Duration::from_secs(1)).await;
        assert_eq!(told(), ["server.notice.approval_terminal"]);
        assert_eq!(slow.await.unwrap(), json!({"allow": null}));
        cards(&t, 0).await;
    }

    #[tokio::test]
    async fn the_switch_is_on_the_screen_and_carries_the_hook() {
        let t = online("remote: { enabled: true }");
        let dir = t.home.path().join("claude");
        *service(&t.ctx).claude_dir.lock().unwrap() = dir.clone();
        let r = outer(&t);
        let set = |on: bool| r.call("remote.set_terminal_approvals", json!({"on": on}));
        let e = as_remote(set(true)).await.unwrap_err();
        assert_eq!(e.key(), Some("server.error.screen_only"));
        let e = as_screen(set(true)).await.unwrap_err();
        assert_eq!(e.key(), Some("server.error.no_claude_code"));
        assert!(!t.ctx.config().remote.terminal_approvals);

        std::fs::create_dir(&dir).unwrap();
        as_screen(set(true)).await.unwrap();
        assert!(t.ctx.config().remote.terminal_approvals);
        let cli = approval_hook::cli();
        assert!(approval_hook::is_current(&dir, &cli));

        std::fs::remove_file(dir.join("settings.json")).unwrap();
        keep_hook(service(&t.ctx)).await;
        assert!(approval_hook::is_current(&dir, &cli));

        as_screen(set(false)).await.unwrap();
        assert!(!t.ctx.config().remote.terminal_approvals);
        assert!(!approval_hook::is_current(&dir, &cli));
    }
}
