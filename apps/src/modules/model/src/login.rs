//! CLI 의 로그인이 만료됐다는 오류 알아채기. 대화 · Run · 뒤 작업이 같은 판단을 쓴다.

use std::sync::LazyLock;

use tokio::sync::broadcast;
use tting_task_manager_base::chat_models::Engine;
use tting_task_manager_base::{AppError, AppResult};

static SEEN: LazyLock<broadcast::Sender<Engine>> = LazyLock::new(|| broadcast::channel(16).0);

/// CLI 가 낸 오류 글이 「다시 로그인해야 한다」이면 그 CLI.
/// 환경 변수에 넣은 토큰이나 키의 오류는 브라우저 로그인으로 풀리지 않아 세지 않는다.
pub fn expired(error: &str) -> Option<Engine> {
    let e = error.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|t| e.contains(t));
    if has(&["claude_code_oauth_token", "anthropic_api_key"]) {
        return None;
    }
    if has(&["please run /login", "run /login to re-authenticate"])
        || (has(&["failed to authenticate: "])
            && has(&["expired", "revoked", "time limit", "sign in", "log in"]))
    {
        return Some(Engine::Claude);
    }
    has(&["please log back in"]).then_some(Engine::Agy)
}

/// 만료 오류를 본 것을 알린다. 몇 번이고 불러도 된다: 한 번만 알리는 일은 듣는 쪽이 한다.
pub fn report(cli: Engine) {
    let _ = SEEN.send(cli);
}

pub fn watch() -> broadcast::Receiver<Engine> {
    SEEN.subscribe()
}

/// 모델 호출의 오류가 로그인 만료이면 알리고, 화면이 앱 언어로 말하게 한다.
pub(crate) fn told<T>(r: AppResult<T>) -> AppResult<T> {
    r.map_err(|e: AppError| match expired(e.text()) {
        Some(cli) => {
            report(cli);
            e.keyed("server.error.agent_account_expired", "cli", cli.name())
        }
        None => e,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_to_renew_is_told_apart_from_other_errors() {
        for e in [
            "Failed to authenticate: OAuth session expired and could not be refreshed",
            "Failed to authenticate: OAuth token revoked. Log in again.",
            "Failed to authenticate: your claude.ai login expired.",
            "Not logged in · Please run /login",
            "Login expired · Please run /login",
            "model error: Session expired. Please run /login to sign in again.",
        ] {
            assert_eq!(expired(e), Some(Engine::Claude), "{e}");
        }
        assert_eq!(
            expired("Authentication expired. Please log back in."),
            Some(Engine::Agy)
        );
        for e in [
            "Failed to authenticate: OAuth token revoked. Set CLAUDE_CODE_OAUTH_TOKEN to a new token from `claude setup-token`, or unset it and run /login.",
            "Your organization has disabled API key authentication · Unset ANTHROPIC_API_KEY and run /login to sign in with your claude.ai account",
            "OAuth access token could not be refreshed: another Claude Code process is holding the refresh lock",
            "API Error: 529 Overloaded",
            "model timed out (60s)",
        ] {
            assert_eq!(expired(e), None, "{e}");
        }
    }

    #[tokio::test]
    async fn an_expired_login_is_reported_and_said_in_the_app_language() {
        let mut seen = watch();
        let e = told::<()>(Err(AppError::unavailable(
            "model error: Not logged in · Please run /login",
        )));
        let e = e.unwrap_err();
        assert_eq!(e.key(), Some("server.error.agent_account_expired"));
        assert_eq!(e.vars()["cli"], "Claude Code");
        assert_eq!(seen.recv().await.unwrap(), Engine::Claude);
        let other = told::<()>(Err(AppError::unavailable("model timed out (60s)")));
        assert_eq!(other.unwrap_err().key(), None);
    }
}
