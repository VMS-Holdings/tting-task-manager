//! Run 이 낸 PR 과 GitHub 에서 읽은 상태(Draft · 열림 · 머지됨 · 닫힘).
//! 상태는 할 일을 열 때 그 할 일의 Run 것만 읽는다(`runs.read_prs`). 주기적으로 읽지 않는다.
//! GitHub 연결이 없거나 읽지 못한 PR 은 상태 없이 둔다. 오류를 띄우지 않는다.
//! 사용자가 열어 주기로 한 PR(`runs.pr_ask`)은 같은 때에 찾아 그 Run 에 붙인다.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tting_task_manager_base::AppResult;
use tting_task_manager_db::rusqlite::{Transaction, params};
use tting_task_manager_db::{Json, Ms, Store, all, exec};
use tting_task_manager_mcp::{Http, LiveHttp};
use tting_task_manager_runtime::Ctx;
use url::form_urlencoded::Serializer;

use crate::github::PrAsk;
use crate::model::{self, Run};

const SOURCE: &str = "github";
/// 한 번에 읽는 PR 수. 넘으면 최근에 낸 것부터 읽는다.
const READ_MAX: i64 = 30;
/// 방금 읽은 PR 은 다시 읽지 않는다 (할 일을 여러 칸에서 함께 열 때).
const FRESH_FOR: chrono::TimeDelta = chrono::TimeDelta::seconds(60);
const WAIT: Duration = Duration::from_secs(10);
/// 이 컴퓨터와 GitHub 의 시계가 어긋날 수 있는 폭.
const CLOCKS_DIFFER: chrono::TimeDelta = chrono::TimeDelta::minutes(5);

static HTTP: LazyLock<LiveHttp> = LazyLock::new(LiveHttp::default);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunPr {
    pub url: String,
    /// `draft` · `open` · `merged` · `closed`. 읽은 적이 없으면 없다
    pub state: Option<String>,
}

fn clean(url: &str) -> &str {
    url.trim().trim_end_matches('/')
}

/// Run 이 낸 PR 을 적는다. 이미 낸 PR 이면 그대로 둔다.
pub fn add_in(tx: &Transaction<'_>, run_id: &str, url: &str) -> AppResult<()> {
    exec(
        tx,
        "INSERT OR IGNORE INTO run_prs (run_id, url, created_at) VALUES (?1, ?2, ?3)",
        params![run_id, clean(url), Ms::now()],
    )?;
    Ok(())
}

pub async fn add(db: &Store, run_id: &str, url: &str) -> AppResult<()> {
    let (run_id, url) = (run_id.to_owned(), url.to_owned());
    db.write(move |tx| add_in(tx, &run_id, &url)).await
}

/// `https://github.com/acme/shop/pull/12` → `repos/acme/shop/pulls/12`
fn api_path(url: &str) -> Option<String> {
    let mut parts = clean(url).strip_prefix("https://github.com/")?.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let number = match (parts.next()?, parts.next()?, parts.next()) {
        ("pull", n, None) => n.parse::<u64>().ok()?,
        _ => return None,
    };
    Some(format!("repos/{owner}/{repo}/pulls/{number}"))
}

/// 그 브랜치로 낸 PR 을 최근 것부터 읽는 주소.
pub(crate) fn pulls_path(repo: &str, branch: &str, state: &str) -> String {
    let owner = repo.split('/').next().unwrap_or_default();
    let query = Serializer::new(String::new())
        .append_pair("head", &format!("{owner}:{branch}"))
        .append_pair("state", state)
        .append_pair("per_page", "5")
        .finish();
    format!("repos/{repo}/pulls?{query}")
}

fn state_of(v: &Value) -> Option<&'static str> {
    let merged = v["merged"] == true || v["merged_at"].is_string();
    match v["state"].as_str()? {
        _ if merged => Some("merged"),
        "closed" => Some("closed"),
        "open" if v["draft"] == true => Some("draft"),
        "open" => Some("open"),
        _ => None,
    }
}

pub(crate) fn api_base() -> String {
    std::env::var("TTING_TASK_MANAGER_GITHUB_API_URL")
        .unwrap_or_else(|_| "https://api.github.com".into())
}

pub(crate) fn headers(token: &str) -> [(String, String); 3] {
    [
        ("Authorization".to_string(), format!("Bearer {token}")),
        (
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        ),
        ("User-Agent".to_string(), "tting-task-manager".to_string()),
    ]
}

/// 연결한 GitHub 계정의 토큰. 계정마다 볼 수 있는 저장소가 달라 모두 쓴다.
async fn tokens(ctx: &Ctx) -> Vec<String> {
    let names: Vec<String> = ctx
        .config()
        .accounts
        .iter()
        .filter(|(_, a)| a.source == SOURCE)
        .map(|(n, _)| n.clone())
        .collect();
    let mut out = Vec::new();
    for n in names {
        match tting_task_manager_accounts::access_token(ctx, &n, None).await {
            Ok(t) => out.push(t),
            Err(e) => tracing::debug!(account = %n, error = %e, "no GitHub token for PR states"),
        }
    }
    out
}

/// 볼 수 있는 계정이 나올 때까지 차례로 물어본다.
async fn read(http: &dyn Http, base: &str, tokens: &[String], url: &str) -> Option<&'static str> {
    let path = api_path(url)?;
    let at = format!("{base}/{path}");
    for t in tokens {
        let headers = headers(t);
        let ask = http.request("GET", &at, &headers, None);
        match tokio::time::timeout(WAIT, ask).await {
            Ok(Ok(v)) => return state_of(&v),
            Ok(Err(e)) => tracing::debug!(pr = url, error = %e, "PR state not read"),
            Err(_) => tracing::debug!(pr = url, "PR state read timed out"),
        }
    }
    None
}

/// 사용자가 PR 을 열어 주기를 기다리는 Run 과 그 PR.
async fn asks(db: &Store, task_id: &str) -> AppResult<Vec<(String, PrAsk)>> {
    let task = task_id.to_owned();
    db.read(move |c| {
        all(
            c,
            "SELECT id, pr_ask FROM runs WHERE task_id = ?1 AND pr_ask IS NOT NULL AND deleted_at IS NULL
             ORDER BY updated_at DESC LIMIT ?2",
            params![task, READ_MAX],
            |r| Ok((r.get(0)?, r.get::<_, Json<PrAsk>>(1)?.0)),
        )
    })
    .await
}

/// 부탁한 PR 인가. 같은 브랜치로 전에 냈다가 닫은 것은 아니다.
fn answers(pr: &Value, ask: &PrAsk) -> bool {
    let made = pr["created_at"]
        .as_str()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok());
    pr["state"] == "open" || made.is_some_and(|t| t.to_utc() > ask.at - CLOCKS_DIFFER)
}

async fn find(http: &dyn Http, base: &str, tokens: &[String], ask: &PrAsk) -> Option<String> {
    let at = format!("{base}/{}", pulls_path(&ask.repo, &ask.branch, "all"));
    for t in tokens {
        let headers = headers(t);
        let asked = http.request("GET", &at, &headers, None);
        match tokio::time::timeout(WAIT, asked).await {
            Ok(Ok(v)) => {
                let pr = v.as_array()?.iter().find(|p| answers(p, ask))?;
                return pr["html_url"].as_str().map(String::from);
            }
            Ok(Err(e)) => {
                tracing::debug!(repo = %ask.repo, error = %e, "PRs of the branch not read")
            }
            Err(_) => tracing::debug!(repo = %ask.repo, "PR search timed out"),
        }
    }
    None
}

/// PR 을 Run 에 붙인다. 열어 달라고 부탁해 둔 것은 지운다.
fn attach_in(tx: &Transaction<'_>, run_id: &str, url: &str) -> AppResult<Run> {
    model::get_in(tx, run_id)?;
    add_in(tx, run_id, url)?;
    model::patch_in(tx, run_id, &json!({"pr_url": clean(url), "pr_ask": null}))
}

/// 사용자가 연 PR 을 GitHub 에서 찾아 붙인다. 붙인 수를 돌려준다.
pub async fn adopt_with(
    db: &Store,
    task_id: &str,
    http: &dyn Http,
    base: &str,
    tokens: &[String],
) -> AppResult<usize> {
    let mut found = 0;
    for (run_id, ask) in asks(db, task_id).await? {
        if let Some(url) = find(http, base, tokens, &ask).await {
            db.write(move |tx| attach_in(tx, &run_id, &url)).await?;
            found += 1;
        }
    }
    Ok(found)
}

/// `runs.add_pr`: 사용자가 직접 연 PR 을 그 Run 에 붙인다. 끝난 Run 도 받는다.
pub async fn attach(ctx: &Arc<Ctx>, run_id: &str, url: &str) -> AppResult<Run> {
    crate::rules::check_pr_url(url)?;
    let (id, url) = (run_id.to_owned(), url.to_owned());
    let run = ctx
        .app_sqlite()?
        .write(move |tx| attach_in(tx, &id, &url))
        .await?;
    crate::service::service(ctx).emit(&run);
    let (ctx, task) = (ctx.clone(), run.task_id.clone());
    tokio::spawn(async move {
        if let Err(e) = refresh(&ctx, &task).await {
            tracing::debug!(error = %e, "PR state not read");
        }
    });
    Ok(run)
}

/// 다시 읽을 PR: `(run, url, 지금 적힌 상태)`. 머지된 PR 은 더 바뀌지 않으니 읽지 않는다.
type Due = (String, String, Option<String>);

async fn due(db: &Store, task_id: &str) -> AppResult<Vec<Due>> {
    let task = task_id.to_owned();
    let stale = Ms(Utc::now() - FRESH_FOR);
    db.read(move |c| {
        all(
            c,
            "SELECT p.run_id, p.url, p.state FROM run_prs p JOIN runs r ON r.id = p.run_id
             WHERE r.task_id = ?1 AND r.deleted_at IS NULL AND COALESCE(p.state, '') <> 'merged'
               AND COALESCE(p.checked_at, 0) < ?2
             ORDER BY p.created_at DESC, p.rowid DESC LIMIT ?3",
            params![task, stale, READ_MAX],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    })
    .await
}

/// 할 일의 Run 이 낸 PR 의 상태를 읽어 적는다. 바뀐 수를 돌려준다.
pub async fn refresh_with(
    db: &Store,
    task_id: &str,
    http: &dyn Http,
    base: &str,
    tokens: &[String],
) -> AppResult<usize> {
    let mut changed = 0;
    for (run_id, url, before) in due(db, task_id).await? {
        let Some(state) = read(http, base, tokens, &url).await else {
            continue;
        };
        if before.as_deref() != Some(state) {
            changed += 1;
        }
        db.write(move |tx| {
            exec(
                tx,
                "UPDATE run_prs SET state = ?3, checked_at = ?4 WHERE run_id = ?1 AND url = ?2",
                params![run_id, url, state, Ms::now()],
            )?;
            Ok(())
        })
        .await?;
    }
    Ok(changed)
}

/// `runs.read_prs`: 할 일을 열 때 화면이 부른다. 상태가 바뀌었으면 Run 목록을 다시 읽게 한다.
pub async fn refresh(ctx: &Arc<Ctx>, task: &str) -> AppResult<Value> {
    let task_id = tting_task_manager_base::refs::parse_ref(task)?;
    let db = ctx.app_sqlite()?;
    if due(db, &task_id).await?.is_empty() && asks(db, &task_id).await?.is_empty() {
        return Ok(json!({"changed": 0}));
    }
    let (tokens, base) = (tokens(ctx).await, api_base());
    let found = adopt_with(db, &task_id, &*HTTP, &base, &tokens).await?;
    let changed = found + refresh_with(db, &task_id, &*HTTP, &base, &tokens).await?;
    if changed > 0 {
        ctx.events.changed("runs");
    }
    Ok(json!({"changed": changed}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pr_urls_become_api_paths() {
        assert_eq!(
            api_path("https://github.com/acme/shop/pull/12/").as_deref(),
            Some("repos/acme/shop/pulls/12")
        );
        assert_eq!(api_path("https://github.com/acme/shop/issues/12"), None);
        assert_eq!(api_path("https://github.com/acme/shop/pull/12/files"), None);
        assert_eq!(api_path("https://example.com/acme/shop/pull/12"), None);
    }

    #[test]
    fn the_branch_is_escaped() {
        assert_eq!(
            pulls_path("acme/shop", "feat/a&b", "all"),
            "repos/acme/shop/pulls?head=acme%3Afeat%2Fa%26b&state=all&per_page=5"
        );
    }

    #[test]
    fn an_old_closed_pr_of_the_branch_is_not_the_answer() {
        let ask = PrAsk {
            repo: "acme/shop".into(),
            branch: "feat/x".into(),
            base: "main".into(),
            title: "T".into(),
            body: String::new(),
            at: "2026-12-30T10:00:00Z".parse().unwrap(),
        };
        let pr = |state: &str, at: &str| json!({"state": state, "created_at": at});
        assert!(answers(&pr("open", "2026-12-01T00:00:00Z"), &ask));
        assert!(answers(&pr("closed", "2026-12-30T10:20:00Z"), &ask));
        assert!(!answers(&pr("closed", "2026-12-01T00:00:00Z"), &ask));
    }

    #[test]
    fn states_follow_github() {
        let s = |v: Value| state_of(&v);
        assert_eq!(s(json!({"state": "open", "draft": true})), Some("draft"));
        assert_eq!(s(json!({"state": "open", "draft": false})), Some("open"));
        assert_eq!(
            s(json!({"state": "closed", "merged": true})),
            Some("merged")
        );
        assert_eq!(
            s(json!({"state": "closed", "merged_at": "2026-12-22T05:20:00Z"})),
            Some("merged")
        );
        assert_eq!(
            s(json!({"state": "closed", "merged": false, "merged_at": null})),
            Some("closed")
        );
        assert_eq!(s(json!({"message": "Not Found"})), None);
    }
}
