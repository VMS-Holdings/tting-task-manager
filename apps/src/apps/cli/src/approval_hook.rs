//! `tting-task-manager approval-hook claude`: Claude Code 의 hook 이 부른다. 승인을 물으면 폰의 답을 기다려 내고,
//! 터미널에서 먼저 답했으면 폰의 카드를 거둔다. 앱이 꺼져 있거나 답이 없으면 아무것도 내지 않아 터미널이 그대로 묻는다.

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use tting_task_manager_server_kit::call_local;
use tting_task_manager_skillhub::approval_hook::WAIT;

const INPUT_LIMIT: u64 = 32 * 1024 * 1024;
const ASK: &str = "PermissionRequest";
/// 사람이 터미널에서 쓰는 Claude Code. `claude -p` 와 다른 앱이 띄운 것은 hook 을 기다리느라 멈춘다.
const IN_TERMINAL: &str = "cli";
const SETTLE_TIMEOUT: Duration = Duration::from_secs(5);
/// 앱 서버가 먼저 끝낸다.
const ASK_TIMEOUT: Duration = WAIT.saturating_add(Duration::from_secs(60));
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// Claude Code 의 일을 막지 않게 어떤 경우에도 오류 없이 끝난다.
pub(crate) async fn run(app: &Path) {
    let env = |k: &str| std::env::var(k).ok();
    if env("CLAUDE_CODE_ENTRYPOINT").as_deref() != Some(IN_TERMINAL) {
        return;
    }
    let mut text = String::new();
    let mut input = std::io::stdin().take(INPUT_LIMIT);
    if input.read_to_string(&mut text).is_err() {
        return;
    }
    let event: Value = serde_json::from_str(&text).unwrap_or_default();
    let claude = env("CLAUDE_PID").and_then(|p| p.parse().ok());
    let answer = tokio::select! {
        a = tell(app, &event) => a,
        () = ended(claude, tting_task_manager_platform::pid_alive) => None,
    };
    if let Some(out) = answer {
        println!("{out}");
    }
}

/// hook 이 낼 답. 승인을 묻는 것이 아니거나 폰이 답하지 않았으면 없다.
async fn tell(app: &Path, event: &Value) -> Option<Value> {
    let name = event["hook_event_name"].as_str()?;
    // 하위 에이전트가 물을 때는 hook 이 끝나야 터미널에 확인 창이 뜬다 (2.1.358)
    if !event["agent_id"].is_null() {
        return None;
    }
    let asks = name == ASK;
    let (method, timeout) = if asks {
        ("terminal.ask", ASK_TIMEOUT)
    } else {
        ("terminal.settled", SETTLE_TIMEOUT)
    };
    let args = json!({
        "event": name,
        "session": event["session_id"],
        "cwd": event["cwd"].as_str().unwrap_or_default(),
        "tool": event["tool_name"],
        "input": event["tool_input"],
    });
    let answer = tokio::time::timeout(timeout, call_local(app, method, args)).await;
    let answer = answer.ok()?.ok()??;
    let decision = match answer["allow"].as_bool().filter(|_| asks)? {
        true => json!({"behavior": "allow"}),
        false => json!({"behavior": "deny", "message": "The user denied this from their phone."}),
    };
    Some(json!({"hookSpecificOutput": {"hookEventName": ASK, "decision": decision}}))
}

/// 강제로 끝난 Claude Code 는 hook 을 거두지 않는다.
async fn ended(claude: Option<u32>, alive: impl Fn(u32) -> bool) {
    let Some(pid) = claude else {
        return std::future::pending().await;
    };
    while alive(pid) {
        tokio::time::sleep(LOOK_EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tting_task_manager_server_kit::{Rpc, serve_local};

    use super::*;

    type Asked = Arc<Mutex<Vec<(String, Value)>>>;

    async fn server(allow: Value) -> (tempfile::TempDir, Asked) {
        let asked = Asked::default();
        let mut rpc = Rpc::new();
        for method in ["terminal.ask", "terminal.settled"] {
            let (asked, allow) = (asked.clone(), allow.clone());
            rpc.typed(method, move |args: Value| {
                asked.lock().unwrap().push((method.to_string(), args));
                let allow = allow.clone();
                async move { Ok(json!({"allow": allow})) }
            });
        }
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        tokio::spawn(async move { serve_local(&dir, Arc::new(rpc)).await });
        while !tmp.path().join("endpoint").exists() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        (tmp, asked)
    }

    fn event(name: &str) -> Value {
        json!({
            "hook_event_name": name, "session_id": "S", "cwd": "/w/shop",
            "tool_name": "Bash", "tool_input": {"command": "npm test"}, "tool_response": {"stdout": "long"},
        })
    }

    #[tokio::test]
    async fn the_phone_answer_becomes_the_hook_answer() {
        for (allow, want) in [
            (json!(true), Some("allow")),
            (json!(false), Some("deny")),
            (Value::Null, None),
        ] {
            let (app, asked) = server(allow).await;
            let out = tell(app.path(), &event(ASK)).await;
            let got = out
                .as_ref()
                .map(|o| &o["hookSpecificOutput"]["decision"]["behavior"]);
            assert_eq!(got.and_then(Value::as_str), want);
            let (method, args) = asked.lock().unwrap().pop().unwrap();
            assert_eq!(method, "terminal.ask");
            assert_eq!(
                (&args["session"], &args["input"]["command"]),
                (&json!("S"), &json!("npm test"))
            );
        }
    }

    #[tokio::test]
    async fn an_answered_tool_only_takes_the_card_away() {
        let (app, asked) = server(json!(true)).await;
        assert_eq!(tell(app.path(), &event("PostToolUse")).await, None);
        let (method, args) = asked.lock().unwrap().pop().unwrap();
        assert_eq!(method, "terminal.settled");
        assert_eq!(args["event"], "PostToolUse");
        assert!(
            !args.to_string().contains("long"),
            "도구의 결과는 넘기지 않는다"
        );
    }

    #[tokio::test]
    async fn a_helper_agent_is_left_to_the_terminal() {
        let (app, asked) = server(json!(true)).await;
        for name in [ASK, "PostToolUse"] {
            let mut e = event(name);
            e["agent_id"] = json!("a1");
            assert_eq!(tell(app.path(), &e).await, None);
        }
        assert!(asked.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn nothing_is_said_when_the_app_is_off_or_the_input_is_odd() {
        let off = tempfile::tempdir().unwrap();
        assert_eq!(tell(off.path(), &event(ASK)).await, None);
        assert_eq!(tell(off.path(), &Value::Null).await, None);
    }

    #[tokio::test]
    async fn it_stops_waiting_when_claude_code_is_gone() {
        ended(Some(1), |_| false).await;
        let brief = Duration::from_millis(50);
        for (pid, alive) in [(Some(1), true), (None, false)] {
            let still = tokio::time::timeout(brief, ended(pid, |_| alive)).await;
            assert!(still.is_err());
        }
    }
}
