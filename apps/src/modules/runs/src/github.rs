//! Run 의 저장소에 PR 을 열 수 있는 계정을 찾고, Run 대신 PR 을 연다.
//! 토큰은 이 서버 안에서만 쓴다. Run 의 셸이나 파일로 넘기지 않는다.
//! 열 수 있는 계정이 없으면 제목과 본문을 `runs.pr_ask` 에 남겨 사용자가 단추로 열게 한다.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tting_task_manager_accounts::store::writable;
use tting_task_manager_app::tasks;
use tting_task_manager_base::github::github_repo;
use tting_task_manager_base::{AppError, AppResult, refs::parse_ref};
use tting_task_manager_mcp::{Body, Exchange, Http, LiveHttp, str_arg};
use tting_task_manager_runtime::Ctx;
use tting_task_manager_scrub::{scrub, scrubbed_line};

use crate::model::Run;
use crate::prs::{api_base, headers};
use crate::service::service;
use crate::workspace::{current_branch, default_branch, git};

const SOURCE: &str = "github";
const WAIT: Duration = Duration::from_secs(10);
/// `git ls-remote` · `gh pr create` 를 기다리는 시간.
const COMMAND_WAIT: Duration = Duration::from_secs(30);
/// 열 수 있는 계정을 다시 묻기까지의 시간. 없다는 답은 사용자가 곧 고칠 수 있어 짧게 둔다.
const KNOWN_FOR: Duration = Duration::from_secs(5 * 60);
const NOBODY_FOR: Duration = Duration::from_secs(60);

/// 사용자가 열어 줄 PR. 브랜치는 이미 GitHub 에 있다.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrAsk {
    /// `owner/name`
    pub repo: String,
    pub branch: String,
    pub base: String,
    pub title: String,
    pub body: String,
    pub at: DateTime<Utc>,
}

/// 그 저장소에 PR 을 열 수 있는 계정.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Access {
    /// 쓰기를 켠 연결 계정
    pub account: Option<String>,
    /// 이 컴퓨터에 로그인한 `gh`
    pub gh: bool,
    /// 답을 받지 못한 곳이 있다. 이때는 없다고 말하지 않는다
    pub unsure: bool,
    pub default_branch: Option<String>,
}

impl Access {
    pub fn nobody(&self) -> bool {
        self.account.is_none() && !self.gh && !self.unsure
    }
}

pub struct Opened {
    pub url: String,
    /// 연 연결 계정. `gh` 로 열었거나 이미 있던 PR 이면 없다
    pub account: Option<String>,
}

type FindGh = Box<dyn Fn() -> Option<PathBuf> + Send + Sync>;

/// GitHub 에 닿는 길. 시험은 가짜 HTTP · 고정 토큰을 쓴다.
pub struct GitHub {
    http: Arc<dyn Http>,
    base: String,
    gh: FindGh,
    /// 시험이 정한 `(계정, 토큰)`. 없으면 설정에 연결된 계정
    accounts: Option<Vec<(String, String)>>,
    known: Mutex<HashMap<String, (Instant, Access)>>,
}

static LIVE: LazyLock<Arc<GitHub>> = LazyLock::new(|| {
    Arc::new(GitHub {
        http: Arc::new(LiveHttp::default()),
        base: api_base(),
        gh: Box::new(tting_task_manager_accounts::gh::installed),
        accounts: None,
        known: Mutex::default(),
    })
});

/// 다른 계정으로 바꿔 물으면 달라질 수 있는 답. 요청 한도에 걸린 것은 모르는 것이다.
fn refused(r: &Exchange) -> bool {
    let limited = r.status == 429 || r.header("x-ratelimit-remaining") == Some("0");
    (400..500).contains(&r.status) && !limited
}

/// GitHub 이 받지 않은 까닭 한 줄.
fn reason(v: &Value) -> String {
    let mut out = vec![
        v["message"]
            .as_str()
            .unwrap_or("no reason given")
            .to_string(),
    ];
    for e in v["errors"].as_array().into_iter().flatten() {
        match (e["message"].as_str(), e["field"].as_str()) {
            (Some(m), _) => out.push(m.to_string()),
            (None, Some(f)) => {
                out.push(format!("{f}: {}", e["code"].as_str().unwrap_or("invalid")))
            }
            _ => {}
        }
    }
    scrubbed_line(&out.join(". "), 300)
}

fn not_accepted(why: &str) -> AppError {
    AppError::invalid(format!(
        "GitHub did not accept the pull request: {why}. Fix that and call run_pr again"
    ))
}

fn pr_in(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|w| crate::rules::check_pr_url(w).is_ok())
        .map(String::from)
}

impl GitHub {
    pub fn live() -> Arc<Self> {
        LIVE.clone()
    }

    #[cfg(any(test, feature = "fake"))]
    pub fn fake(http: Arc<dyn Http>, accounts: &[(&str, &str)], gh: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            http,
            base: "https://api.test".into(),
            gh: Box::new(move || gh.clone()),
            accounts: Some(
                accounts
                    .iter()
                    .map(|(n, t)| (n.to_string(), t.to_string()))
                    .collect(),
            ),
            known: Mutex::default(),
        })
    }

    /// 연결한 GitHub 계정의 이름과 토큰. `writes` 면 사용자가 쓰기를 켠 것만.
    async fn tokens(&self, ctx: &Ctx, writes: bool) -> Vec<(String, String)> {
        if let Some(fixed) = &self.accounts {
            return fixed.clone();
        }
        let mut out = Vec::new();
        for name in names(ctx, writes) {
            match tting_task_manager_accounts::access_token(ctx, &name, None).await {
                Ok(t) => out.push((name, t)),
                Err(e) => tracing::debug!(account = %name, error = %e, "no GitHub token"),
            }
        }
        out
    }

    async fn ask(
        &self,
        method: &str,
        token: &str,
        path: &str,
        body: Option<Value>,
    ) -> Option<Exchange> {
        let url = format!("{}/{path}", self.base);
        let headers = headers(token);
        let asked = self
            .http
            .exchange(method, &url, &headers, body.map(Body::Json));
        match tokio::time::timeout(WAIT, asked).await {
            Ok(Ok(r)) => Some(r),
            Ok(Err(e)) => {
                tracing::debug!(path, error = %e, "GitHub did not answer");
                None
            }
            Err(_) => {
                tracing::debug!(path, "GitHub answer timed out");
                None
            }
        }
    }

    /// 이 컴퓨터의 `gh` 를 돌린다. 켜지 못했거나 오래 걸리면 없다.
    async fn run_gh(&self, dir: &Path, args: &[&str], input: &str) -> Option<(bool, String)> {
        let mut cmd = Command::new((self.gh)()?);
        tting_task_manager_platform::prepare_tokio_command(&mut cmd);
        let path = tting_task_manager_platform::user_path(std::env::var_os("PATH").as_deref());
        let mut child = cmd
            .args(args)
            .current_dir(dir)
            .env("PATH", path)
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .inspect_err(|e| tracing::debug!(error = %e, "gh failed to start"))
            .ok()?;
        let done = async {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(input.as_bytes()).await;
            }
            child.wait_with_output().await
        };
        let out = tokio::time::timeout(COMMAND_WAIT, done).await.ok()?.ok()?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        Some((out.status.success(), text.trim().to_string()))
    }

    /// `gh` 로 로그인한 계정이 그 저장소에 쓸 수 있는가. 답을 받지 못했으면 `None`.
    async fn ask_gh(&self, repo: &str) -> Option<bool> {
        if (self.gh)().is_none() {
            return Some(false);
        }
        let args = [
            "api",
            "--hostname",
            "github.com",
            &format!("repos/{repo}"),
            "--jq",
            ".permissions.push and (.archived | not)",
        ];
        let (ok, text) = self.run_gh(&std::env::temp_dir(), &args, "").await?;
        if ok {
            return Some(text.lines().next() == Some("true"));
        }
        // 로그인하지 않았거나 GitHub 이 거절했다. 그 밖(네트워크)은 모르는 것이다
        (text.contains("(HTTP 4") || text.contains("gh auth login")).then_some(false)
    }

    async fn ask_accounts(&self, ctx: &Ctx, repo: &str) -> Access {
        let mut a = Access::default();
        for (name, token) in self.tokens(ctx, true).await {
            match self
                .ask("GET", &token, &format!("repos/{repo}"), None)
                .await
            {
                Some(r) if r.ok() => {
                    let v = r.json();
                    a.default_branch = v["default_branch"].as_str().map(String::from);
                    if v["permissions"]["push"] == true && v["archived"] != true {
                        a.account = Some(name);
                        break;
                    }
                }
                Some(r) if refused(&r) => {}
                _ => a.unsure = true,
            }
        }
        a
    }

    fn known(&self, key: &str) -> Option<Access> {
        let known = self.known.lock().expect("known lock");
        let (at, a) = known.get(key)?;
        let keep = if a.nobody() { NOBODY_FOR } else { KNOWN_FOR };
        (at.elapsed() < keep).then(|| a.clone())
    }

    /// 그 저장소에 PR 을 열 수 있는 계정을 찾는다.
    pub async fn access(&self, ctx: &Ctx, repo: &str) -> Access {
        let key = format!("{repo}\n{}", names(ctx, true).join("\n"));
        if let Some(a) = self.known(&key) {
            return a;
        }
        let (mut a, gh) = tokio::join!(self.ask_accounts(ctx, repo), self.ask_gh(repo));
        a.gh = gh == Some(true);
        a.unsure |= gh.is_none();
        if !a.unsure {
            let mut known = self.known.lock().expect("known lock");
            known.insert(key, (Instant::now(), a.clone()));
        }
        a
    }

    /// 그 브랜치로 열려 있는 PR.
    async fn existing(
        &self,
        tokens: &[(String, String)],
        repo: &str,
        branch: &str,
    ) -> Option<String> {
        let path = crate::prs::pulls_path(repo, branch, "open");
        for (_, t) in tokens {
            if let Some(r) = self.ask("GET", t, &path, None).await
                && r.ok()
            {
                return r.json()[0]["html_url"].as_str().map(String::from);
            }
        }
        None
    }

    async fn open_as(&self, account: &(String, String), ask: &PrAsk) -> AppResult<Option<Opened>> {
        let body =
            json!({"title": ask.title, "head": ask.branch, "base": ask.base, "body": ask.body});
        let path = format!("repos/{}/pulls", ask.repo);
        let Some(r) = self.ask("POST", &account.1, &path, Some(body)).await else {
            return Ok(None);
        };
        let v = r.json();
        if r.ok() {
            return Ok(v["html_url"].as_str().map(|u| Opened {
                url: u.to_string(),
                account: Some(account.0.clone()),
            }));
        }
        let why = reason(&v);
        // 권한이 없으면 다음 계정으로 넘어간다. 그 밖의 422 는 Run 이 고칠 것이다
        if r.status != 422 || why.contains("must be a collaborator") {
            tracing::debug!(repo = %ask.repo, account = %account.0, why, "pull request not opened");
            return Ok(None);
        }
        if why.contains("already exists") {
            let found = self
                .existing(std::slice::from_ref(account), &ask.repo, &ask.branch)
                .await;
            return Ok(found.map(|url| Opened { url, account: None }));
        }
        Err(not_accepted(&why))
    }

    async fn open_with_gh(&self, dir: &Path, ask: &PrAsk) -> AppResult<Option<Opened>> {
        let repo = format!("github.com/{}", ask.repo);
        let args = [
            "pr",
            "create",
            "--repo",
            &repo,
            "--head",
            &ask.branch,
            "--base",
            &ask.base,
            "--title",
            &ask.title,
            "--body-file",
            "-",
        ];
        let Some((ok, text)) = self.run_gh(dir, &args, &ask.body).await else {
            return Ok(None);
        };
        // 이미 있으면 실패하면서 그 주소를 적는다
        if let Some(url) = pr_in(&text) {
            return Ok(Some(Opened { url, account: None }));
        }
        let why = scrubbed_line(&text, 300);
        if !ok && text.contains("No commits between") {
            return Err(not_accepted(&why));
        }
        tracing::debug!(repo = %ask.repo, why, "gh did not open the pull request");
        Ok(None)
    }

    /// 연결 계정, 이 컴퓨터의 `gh` 차례로 연다. 이미 열려 있으면 그 PR 이다. 아무도 열 수 없으면 `None`.
    pub async fn open(&self, ctx: &Ctx, dir: &Path, ask: &PrAsk) -> AppResult<Option<Opened>> {
        let access = self.access(ctx, &ask.repo).await;
        if let Some(name) = &access.account
            && let Some(account) = self.tokens(ctx, true).await.iter().find(|(n, _)| n == name)
            && let Some(opened) = self.open_as(account, ask).await?
        {
            return Ok(Some(opened));
        }
        if (access.gh || access.unsure)
            && let Some(opened) = self.open_with_gh(dir, ask).await?
        {
            return Ok(Some(opened));
        }
        let readers = self.tokens(ctx, false).await;
        let found = self.existing(&readers, &ask.repo, &ask.branch).await;
        Ok(found.map(|url| Opened { url, account: None }))
    }
}

fn names(ctx: &Ctx, writes: bool) -> Vec<String> {
    ctx.config()
        .accounts
        .iter()
        .filter(|(_, a)| a.source == SOURCE && (!writes || writable(a)))
        .map(|(n, _)| n.clone())
        .collect()
}

/// `git@github.com-work:acme/shop.git` 처럼 `~/.ssh/config` 의 별명을 쓴 주소의 `(별명, 저장소 경로)`.
fn ssh_alias(url: &str) -> Option<(&str, &str)> {
    let u = url.trim();
    let (host, path) = match u.strip_prefix("ssh://") {
        Some(rest) => rest.split_once('/')?,
        None if u.contains("://") => return None,
        None => u.split_once(':')?,
    };
    let host = host.rsplit('@').next()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    (!host.is_empty() && !host.starts_with('-') && host.chars().all(plain)).then_some((host, path))
}

/// 주소가 가리키는 GitHub 저장소 `owner/name`.
async fn repo_at(url: &str) -> Option<String> {
    if let Some(r) = github_repo(url) {
        return Some(r);
    }
    let (host, path) = ssh_alias(url)?;
    let mut cmd = Command::new(tting_task_manager_platform::resolve_bin("ssh"));
    tting_task_manager_platform::prepare_tokio_command(&mut cmd);
    let asked = cmd
        .args(["-G", host])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(WAIT, asked).await.ok()?.ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let real = text
        .lines()
        .find_map(|l| l.strip_prefix("hostname "))?
        .trim();
    matches!(real, "github.com" | "ssh.github.com")
        .then(|| github_repo(&format!("https://github.com/{path}")))
        .flatten()
}

async fn origin(dir: &Path) -> Option<(String, String)> {
    // 적힌 그대로가 먼저다. `insteadOf` 로 줄여 적은 주소는 풀어서 본다
    for args in [
        &["config", "--get", "remote.origin.url"][..],
        &["remote", "get-url", "origin"][..],
    ] {
        if let Ok((true, url)) = git(dir, args).await
            && let Some(repo) = repo_at(&url).await
        {
            return Some((repo, url));
        }
    }
    None
}

/// 작업 폴더의 GitHub 저장소와 그 주소. 이 컴퓨터의 체크아웃을 clone 한 폴더면 그 체크아웃의 것이다.
pub(crate) async fn repo_of(dir: &Path) -> Option<(String, String)> {
    if let Some(o) = origin(dir).await {
        return Some(o);
    }
    let (ok, url) = git(dir, &["config", "--get", "remote.origin.url"])
        .await
        .ok()?;
    let from = PathBuf::from(url.strip_prefix("file://").unwrap_or(&url));
    if ok && from.is_absolute() && from.is_dir() {
        origin(&from).await
    } else {
        None
    }
}

/// 커밋이 모두 GitHub 에 올라갔는지 본다. 물어보지 못했으면 지나간다 (PR 을 열 때 GitHub 이 답한다).
async fn check_pushed(dir: &Path, url: &str, branch: &str) -> AppResult<()> {
    let name = format!("refs/heads/{branch}");
    let args = ["ls-remote", "--heads", url, &name];
    let asked = tokio::time::timeout(COMMAND_WAIT, git(dir, &args)).await;
    let Ok(Ok((true, out))) = asked else {
        tracing::debug!(branch, "could not ask whether the branch is pushed");
        return Ok(());
    };
    let there = out
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(_, r)| r.trim() == name)
        .map(|(sha, _)| sha.trim());
    let here = git(dir, &["rev-parse", "HEAD"]).await?.1;
    let missing = match there {
        Some(sha) if sha == here => return Ok(()),
        Some(_) => "the last commits are",
        None => "the branch is",
    };
    Err(AppError::conflict(format!(
        "{missing} not on GitHub yet. Push with `git push {url} HEAD:{name}` and call run_pr again. If the push is refused, finish with run_done(unfinished=true) and say so"
    )))
}

/// PR 이 들어갈 브랜치: Run 이 준 것 → project 설정 → GitHub 의 기본 브랜치 → `origin/HEAD` → `main`.
async fn base_of(ctx: &Ctx, run: &Run, dir: &Path, given: Option<&str>, access: &Access) -> String {
    if let Some(b) = given.map(str::trim).filter(|b| !b.is_empty()) {
        return b.to_string();
    }
    let cfg = ctx.config();
    if let Some((w, p)) = run.project.as_deref().and_then(|r| cfg.project(r)) {
        return default_branch(&ctx.paths.project_git_main(&w.name, &p.name), p).await;
    }
    if let Some(b) = &access.default_branch {
        return b.clone();
    }
    match git(
        dir,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    )
    .await
    {
        Ok((true, out)) => out.trim_start_matches("origin/").to_string(),
        _ => "main".into(),
    }
}

/// `run_pr` 이 주소 대신 제목과 본문을 받았을 때의 결과.
pub(crate) enum Handed {
    Pr(Opened),
    Ask(PrAsk),
}

pub(crate) async fn hand_in(ctx: &Arc<Ctx>, run: &Run, a: &Value) -> AppResult<Handed> {
    let title = str_arg(a, "title").map_or("", str::trim);
    if title.is_empty() {
        return Err(AppError::invalid(
            "pass `pr_url`, or `title` and `body` to have the app open the pull request",
        ));
    }
    let dir = run
        .worktree
        .as_deref()
        .map(PathBuf::from)
        .filter(|d| d.join(".git").exists())
        .ok_or_else(|| {
            AppError::conflict("this run has no working folder. Call run_workspace first")
        })?;
    let (repo, url) = repo_of(&dir).await.ok_or_else(|| {
        AppError::invalid(format!(
            "`origin` of {} is not a GitHub repository",
            dir.display()
        ))
    })?;
    let branch = current_branch(&dir)
        .await
        .ok_or_else(|| AppError::conflict("the working folder is not on a branch"))?;
    check_pushed(&dir, &url, &branch).await?;
    let github = service(ctx).github();
    let access = match &github {
        Some(g) => g.access(ctx, &repo).await,
        None => Access::default(),
    };
    let base = base_of(ctx, run, &dir, str_arg(a, "base"), &access).await;
    crate::rules::check_branch(&base)?;
    if base == branch {
        return Err(AppError::invalid(format!(
            "`{branch}` cannot be merged into itself. Put the commits on their own branch and push that"
        )));
    }
    let ask = PrAsk {
        repo,
        branch,
        base,
        title: scrub(title),
        body: scrub(str_arg(a, "body").map_or("", str::trim)),
        at: Utc::now(),
    };
    let opened = match &github {
        Some(g) => g.open(ctx, &dir, &ask).await?,
        None => None,
    };
    Ok(opened.map_or(Handed::Ask(ask), Handed::Pr))
}

/// Run 이 `gh` 로 PR 을 열 수 없는 저장소면 어떻게 낼지 알려 준다. 열 수 있거나 모르면 없다.
pub(crate) async fn how_to_hand_in(ctx: &Arc<Ctx>, dir: &Path) -> Option<String> {
    let github = service(ctx).github()?;
    let (repo, _) = repo_of(dir).await?;
    let access = github.access(ctx, &repo).await;
    if access.gh || access.unsure {
        return None;
    }
    let then = match access.account {
        Some(_) => "the app opens the pull request with the connected GitHub account",
        None => {
            "the user gets a button to open the pull request, because no GitHub account on this computer can"
        }
    };
    Some(format!(
        "`gh` on this computer cannot open a pull request in {repo}. Push the branch and call run_pr with `title` and `body` instead of `pr_url`: {then}"
    ))
}

/// 할 일의 project 저장소에 PR 을 열 계정이 없으면 그 저장소.
pub(crate) async fn closed_repo(ctx: &Arc<Ctx>, task: &str) -> AppResult<Option<String>> {
    let Some(github) = service(ctx).github() else {
        return Ok(None);
    };
    let item = tasks::get(ctx.app_sqlite()?, &parse_ref(task)?).await?;
    let cfg = ctx.config();
    let url = crate::projects::project_of(&cfg, &item)
        .and_then(|(_, p)| p.git)
        .map(|g| g.url);
    let Some(repo) = repo_at(url.as_deref().unwrap_or_default()).await else {
        return Ok(None);
    };
    let access = github.access(ctx, &repo).await;
    Ok(access.nobody().then_some(repo))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_aliases_are_read() {
        assert_eq!(
            ssh_alias("git@github.com-work:acme/shop.git"),
            Some(("github.com-work", "acme/shop.git"))
        );
        assert_eq!(
            ssh_alias("ssh://git@work/acme/shop"),
            Some(("work", "acme/shop"))
        );
        assert_eq!(ssh_alias("https://gitlab.com/acme/shop"), None);
        assert_eq!(ssh_alias("/Users/me/shop"), None);
        // `ssh` 의 옵션으로 읽힐 이름은 넘기지 않는다
        assert_eq!(ssh_alias("-oProxyCommand=x:acme/shop"), None);
    }

    #[test]
    fn refusals_read_as_one_line() {
        let v = json!({"message": "Validation Failed", "errors": [
            {"resource": "PullRequest", "field": "head", "code": "invalid"},
            {"message": "No commits between main and x"}
        ]});
        assert_eq!(
            reason(&v),
            "Validation Failed. head: invalid. No commits between main and x"
        );
    }

    #[test]
    fn limits_are_not_refusals() {
        let r = |status, left: &str| Exchange {
            status,
            headers: vec![("x-ratelimit-remaining".into(), left.into())],
            ..Default::default()
        };
        assert!(refused(&r(404, "50")));
        assert!(!refused(&r(403, "0")));
        assert!(!refused(&r(429, "50")));
        assert!(!refused(&r(502, "50")));
    }

    #[test]
    fn an_unanswered_question_is_not_nobody() {
        assert!(Access::default().nobody());
        let unsure = Access {
            unsure: true,
            ..Default::default()
        };
        assert!(!unsure.nobody());
    }
}
