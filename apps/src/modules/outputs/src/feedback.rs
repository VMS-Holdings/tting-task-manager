//! tting-task-manager 자체에 대한 불만을 tting-task-manager 팀에: `feedback_lookup` 은 공개 저장소의 이슈 · PR 이 어디까지 왔는지
//! (열림 · 고치는 중 · 머지 · 릴리스) 알려 주고, `feedback_report` 는 tting.ai 를 거쳐 팀 Slack 으로 바로 보낸다. 그림이 있으면 사람이
//! 확인한 뒤에 보낸다([`crate::pictures`]). 절차는 `app-mcp-instructions`.

use std::sync::{Arc, LazyLock};
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Utc};
use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};
use tting_task_manager_base::text::{clip, clip_line};
use tting_task_manager_base::{AppError, AppResult, hash::sha256_hex, ids::new_id};
use tting_task_manager_config::PluginSettings;
use tting_task_manager_db::rusqlite::{Transaction, params};
use tting_task_manager_db::{Json, Ms, RowExt, Store, exec, first};
use tting_task_manager_mcp::{
    ToolOutput, ToolRegistry, arg, array_of, enumeration, integer, req, require_str, str_arg,
    string,
};
use tting_task_manager_runtime::{Ctx, PluginAbout};
use tting_task_manager_scrub::scrub;

use crate::pictures::{self, files_of};
use crate::stand_in::StandIns;
use crate::{send, set_state};

pub(crate) const REPO: &str = "VMS-Holdings/tting-task-manager";
pub(crate) const TARGET: &str = "tting";
pub(crate) const KIND: &str = "task_manager_feedback";
/// 건의사항에 그대로 두는 이름: 앱 · 공개 저장소의 이름과 기본 워크스페이스.
const KEPT_NAMES: [&str; 4] = ["tting", "tting-task-manager", "VMS-Holdings", "default"];
/// 이보다 오래 `sending` 이면 앱이 보내다 꺼진 것으로 보고 다시 보낸다.
const SENDING_STALE: Duration = Duration::minutes(5);
const SEARCH_FIRST: usize = 10;
/// 걸린 PR 을 찾으려고 타임라인을 읽는 열린 이슈 수. 로그인 없는 GitHub API 는 시간당 60번이다.
const LINK_LOOKUPS: usize = 3;
const RELEASE_TAG: &str = "app-v";
const LABELS: [&str; 2] = ["bug", "enhancement"];
/// GitHub 검색이 받는 OR 는 다섯 개까지라 낱말은 여섯까지만.
const OR_WORDS: usize = 6;
const WORD_CHARS: usize = 40;
const TITLE_CHARS: usize = 150;
const BODY_CHARS: usize = 8_000;
const RELATED_MAX: usize = 10;
const EXCERPT_CHARS: usize = 240;
/// 릴리스 목록이나 이슈의 타임라인을 읽지 못한 결과에 붙인다
const UNREAD: &str = ". GitHub did not answer everything, so these may be further along than shown: `open` may already have a pull request, and `merged` may already be released. Say so when you tell me the status";
const TIMEOUT: StdDuration = StdDuration::from_secs(20);

static CLIENT: LazyLock<reqwest::Client> =
    LazyLock::new(|| tting_task_manager_server_kit::http_client(TIMEOUT));

fn github_api() -> String {
    std::env::var("TTING_TASK_MANAGER_GITHUB_API_URL")
        .unwrap_or_else(|_| "https://api.github.com".into())
}

/// 공개 저장소라 토큰 없이 읽는다. GitHub 연결이 있으면 그 토큰으로 상한만 넓힌다.
async fn github_get(path: &str, query: &[(&str, &str)], token: Option<&str>) -> AppResult<Value> {
    let mut rb = CLIENT
        .get(format!("{}/{path}", github_api()))
        .query(query)
        .header("accept", "application/vnd.github+json");
    if let Some(t) = token {
        rb = rb.bearer_auth(t);
    }
    let r = rb
        .send()
        .await
        .map_err(|e| AppError::unavailable(format!("GitHub connection failed: {e}")))?;
    let status = r.status();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    match status.as_u16() {
        200..=299 => Ok(v),
        403 | 429 => Err(AppError::unavailable(
            "GitHub's request limit is used up for now: try again in a few minutes (connecting GitHub in Settings → Connections raises it)",
        )),
        _ => Err(AppError::unavailable(
            tting_task_manager_scrub::scrubbed_line(
                &format!(
                    "GitHub HTTP {status}: {}",
                    v["message"].as_str().unwrap_or_default()
                ),
                300,
            ),
        )),
    }
}

type Version = [u64; 3];

/// 고치는 곳: 앱이면 앱 저장소, 플러그인이면 그것을 받아 온 저장소.
struct Place {
    repo: String,
    /// 릴리스 태그에서 버전 앞에 붙는 글
    tag: String,
    installed: Option<Version>,
}

impl Place {
    fn of(plugin: Option<&PluginAbout>) -> AppResult<Self> {
        let Some(p) = plugin else {
            return Ok(Self {
                repo: REPO.into(),
                tag: RELEASE_TAG.into(),
                installed: installed(),
            });
        };
        Ok(Self {
            repo: came_from(p)?.into(),
            tag: format!("{}-v", p.id),
            installed: version(&p.version),
        })
    }
}

fn came_from(p: &PluginAbout) -> AppResult<&str> {
    p.repo.as_deref().ok_or_else(|| {
        AppError::invalid(format!(
            "`{}` was put in from a folder or a file on this computer, not from a repository: fix it where it is made",
            p.id
        ))
    })
}

fn plugin_of(ctx: &Ctx, a: &Value) -> AppResult<Option<PluginAbout>> {
    let Some(id) = str_arg(a, "plugin").filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let known = ctx.plugin_tools().and_then(|t| t.about(id));
    known.map(Some).ok_or_else(|| {
        AppError::invalid(format!(
            "no plugin `{id}` here; leave `plugin` out when the problem is in the app itself"
        ))
    })
}

fn version(s: &str) -> Option<Version> {
    let mut it = s.trim().split('.').map(|p| p.parse::<u64>().ok());
    let v = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(v)
}

fn installed() -> Option<Version> {
    tting_task_manager_base::RELEASE
        .then(|| version(tting_task_manager_base::VERSION))
        .flatten()
}

fn time(v: &Value) -> Option<DateTime<Utc>> {
    let s = v.as_str()?;
    Some(DateTime::parse_from_rfc3339(s).ok()?.with_timezone(&Utc))
}

#[derive(Debug, Clone)]
struct Release {
    tag: String,
    version: Version,
    at: DateTime<Utc>,
}

fn releases(list: &Value, prefix: &str) -> Vec<Release> {
    let mut v: Vec<Release> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["draft"] != true)
        .filter_map(|n| {
            let tag = n["tag_name"].as_str()?;
            Some(Release {
                tag: tag.to_string(),
                version: version(tag.strip_prefix(prefix)?)?,
                at: time(&n["published_at"])?,
            })
        })
        .collect();
    v.sort_by_key(|r| r.at);
    v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Open,
    InProgress,
    Merged,
    Released,
    NotPlanned,
    Closed,
}

#[derive(Debug, Clone, Serialize)]
struct Pr {
    number: i64,
    url: String,
    #[serde(skip)]
    open: bool,
    #[serde(skip)]
    merged_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
struct Hit {
    number: i64,
    kind: &'static str,
    title: String,
    url: String,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pr: Option<Pr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    released_in: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_has_fix: Option<bool>,
    excerpt: String,
}

fn is_open_issue(n: &Value) -> bool {
    n.get("pull_request").is_none() && n["state"] == "open"
}

/// 이슈를 닫는 PR: 타임라인의 교차 참조 중 본문에 닫는 낱말(`Closes #N` 등)이 있는 이 저장소의 PR. 그냥 언급한 PR 은 뺀다.
fn closing_prs(repo: &str, number: i64, timeline: &Value) -> Vec<Pr> {
    let re = Regex::new(&format!(
        r"(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s*:?\s+(?:{repo}#|https://github\.com/{repo}/issues/|#){number}\b",
        repo = regex::escape(repo)
    ))
    .expect("closing keyword pattern");
    timeline
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["event"] == "cross-referenced")
        .map(|e| &e["source"]["issue"])
        .filter(|s| s.get("pull_request").is_some())
        .filter(|s| s["repository"]["full_name"] == repo)
        .filter(|s| re.is_match(s["body"].as_str().unwrap_or_default()))
        .map(|s| Pr {
            number: s["number"].as_i64().unwrap_or_default(),
            url: s["html_url"].as_str().unwrap_or_default().to_string(),
            open: s["state"] == "open",
            merged_at: time(&s["pull_request"]["merged_at"]),
        })
        .collect()
}

/// 검색 결과 하나가 어디까지 왔나. 고친 때(머지 · 닫힘) 뒤 처음 나온 릴리스에 들어갔다고 본다 — 릴리스는 main 에서만 딴다.
fn classify(
    n: &Value,
    linked: &[Pr],
    releases: &[Release],
    installed: Option<Version>,
) -> Option<Hit> {
    let is_pr = n.get("pull_request").is_some();
    let open_pr = linked.iter().find(|p| p.open);
    let merged_pr = linked
        .iter()
        .filter(|p| p.merged_at.is_some())
        .max_by_key(|p| p.merged_at);
    let (status, link, fixed_at) = match (is_pr, n["state"].as_str().unwrap_or_default()) {
        (true, "open") => (Status::InProgress, None, None),
        (true, _) => match time(&n["pull_request"]["merged_at"]) {
            Some(at) => (Status::Merged, None, Some(at)),
            None => (Status::Closed, None, None),
        },
        (false, "open") => match (open_pr, merged_pr) {
            (Some(p), _) => (Status::InProgress, Some(p.clone()), None),
            (None, Some(p)) => (Status::Merged, Some(p.clone()), p.merged_at),
            _ => (Status::Open, None, None),
        },
        (false, _) => match n["state_reason"].as_str() {
            Some("not_planned") => (Status::NotPlanned, None, None),
            Some("duplicate") => (Status::Closed, None, None),
            _ => (Status::Merged, None, time(&n["closed_at"])),
        },
    };
    let mut hit = Hit {
        number: n["number"].as_i64()?,
        kind: if is_pr { "pr" } else { "issue" },
        title: n["title"].as_str().unwrap_or_default().to_string(),
        url: n["html_url"].as_str().unwrap_or_default().to_string(),
        status,
        pr: link,
        released_in: None,
        installed_has_fix: None,
        excerpt: clip_line(n["body"].as_str().unwrap_or_default(), EXCERPT_CHARS),
    };
    if let Some(at) = fixed_at
        && let Some(r) = releases.iter().find(|r| r.at >= at)
    {
        hit.status = Status::Released;
        hit.released_in = Some(r.tag.clone());
        hit.installed_has_fix = installed.map(|v| v >= r.version);
    }
    Some(hit)
}

/// 검색어에서 `repo:` · `is:` 같은 한정어와 연산자를 뺀다 — 다른 저장소를 뒤지지 못하게.
fn keywords(q: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in q
        .split_whitespace()
        .filter(|w| !w.contains(':') && !["OR", "AND", "NOT"].contains(w))
        .map(|w| w.trim_matches(|c: char| c == '"' || c == '(' || c == ')'))
        .filter(|w| !w.is_empty() && w.chars().count() <= WORD_CHARS)
    {
        if !out.iter().any(|o| o == w) {
            out.push(w.to_string());
        }
    }
    out.truncate(OR_WORDS);
    out
}

/// GitHub 검색은 조사가 붙은 한국어 낱말을 다른 낱말로 본다 — 모든 낱말이 맞는 것 뒤에 하나라도 맞는 것을 잇는다.
fn merged_items<'a>(all: &'a Value, any: &'a Value) -> Vec<&'a Value> {
    let mut seen = std::collections::HashSet::new();
    [all, any]
        .into_iter()
        .flat_map(|d| d["items"].as_array().into_iter().flatten())
        .filter(|n| seen.insert(n["number"].as_i64()))
        .take(SEARCH_FIRST)
        .collect()
}

async fn lookup(ctx: &Ctx, a: &Value) -> AppResult<ToolOutput> {
    let words = keywords(require_str(a, "query")?);
    let Place {
        repo,
        tag,
        installed,
    } = Place::of(plugin_of(ctx, a)?.as_ref())?;
    if words.is_empty() {
        return Err(AppError::invalid("query needs keywords"));
    }
    let token = tting_task_manager_accounts::source_token(ctx, "github", None)
        .await
        .ok()
        .flatten();
    let tok = token.as_deref();
    let per_page = SEARCH_FIRST.to_string();
    let q_all = format!("repo:{repo} {}", words.join(" "));
    let q_any = format!("repo:{repo} {}", words.join(" OR "));
    let releases_path = format!("repos/{repo}/releases");
    let all_q = [("q", q_all.as_str()), ("per_page", per_page.as_str())];
    let any_q = [("q", q_any.as_str()), ("per_page", per_page.as_str())];
    // 로그인 없이 읽는 한도는 검색과 나머지가 따로라, 나머지를 다 써도 찾은 것은 알려 준다
    let (found, rels) = tokio::join!(
        async {
            tokio::try_join!(
                github_get("search/issues", &all_q, tok),
                github_get("search/issues", &any_q, tok),
            )
        },
        github_get(&releases_path, &[("per_page", "100")], tok),
    );
    let (all, any) = found?;
    let mut unread = rels.is_err();
    let items = merged_items(&all, &any);
    let mut linked: Vec<Vec<Pr>> = vec![Vec::new(); items.len()];
    for (i, n) in items
        .iter()
        .enumerate()
        .filter(|(_, n)| is_open_issue(n))
        .take(LINK_LOOKUPS)
    {
        let num = n["number"].as_i64().unwrap_or_default();
        let path = format!("repos/{repo}/issues/{num}/timeline");
        match github_get(&path, &[("per_page", "100")], tok).await {
            Ok(t) => linked[i] = closing_prs(&repo, num, &t),
            Err(e) => {
                unread = true;
                tracing::debug!(issue = num, error = %e, "timeline not read");
            }
        }
    }
    let releases = releases(&rels.unwrap_or_default(), &tag);
    let hits: Vec<Hit> = items
        .iter()
        .zip(&linked)
        .filter_map(|(n, l)| classify(n, l, &releases, installed))
        .collect();
    let listed: Vec<String> = hits
        .iter()
        .map(|h| {
            let s = serde_json::to_value(h.status).unwrap_or_default();
            format!("#{} {}", h.number, s.as_str().unwrap_or_default())
        })
        .collect();
    let words = words.join(" ");
    let summary = if hits.is_empty() {
        format!("nothing in {repo} matches \"{words}\"")
    } else {
        let list = format!("{} matches in {repo}: {}", hits.len(), listed.join(", "));
        format!("{list}{}", if unread { UNREAD } else { "" })
    };
    Ok(ToolOutput::new(
        summary,
        json!({
            "repo": repo,
            "installed": installed.map(|v| format!("{}.{}.{}", v[0], v[1], v[2])),
            "latest_release": releases.last().map(|r| r.tag.clone()),
            "matches": hits,
        }),
    ))
}

enum Claim {
    Sent(Value),
    Send(String),
    /// 사람이 확인해야 나간다. `true` 면 이번에 쌓았다.
    Held(String, bool),
}

struct Prior {
    id: String,
    state: String,
    result: Option<Value>,
    payload: Value,
    at: DateTime<Utc>,
}

fn prior(tx: &Transaction<'_>, key: &str) -> AppResult<Option<Prior>> {
    first(
        tx,
        "SELECT id, state, result, payload, created_at FROM outputs WHERE idempotency_key = ?1",
        [key],
        |r| {
            Ok(Prior {
                id: r.get("id")?,
                state: r.get("state")?,
                result: r.json_opt("result")?,
                payload: r.json("payload")?,
                at: r.time("created_at")?,
            })
        },
    )
}

/// 같은 키가 이미 나갔으면 그 결과, 아니면 `sending` 으로 잡는다. 하루 상한은 tting.ai 만 센다.
/// 그림이 있으면 `held` 로 쌓는다. 한 번 확인을 기다렸던 신고는 그림 없이 다시 불러도 확인을 거친다.
async fn claim(db: &Store, payload: Value, key: String) -> AppResult<Claim> {
    db.write(move |tx| {
        let mut key = key;
        let mut old = prior(tx, &key)?;
        // 글만 나간 신고에 그림을 더 보내려는 것은 새 신고로 센다
        if let Some(p) = old.as_ref().filter(|p| p.state == "sent")
            && files_of(&payload)
                .iter()
                .any(|f| !files_of(&p.payload).contains(f))
        {
            let ids = json!(files_of(&payload)).to_string();
            key = format!("{key}:{}", &sha256_hex(ids)[..24]);
            old = prior(tx, &key)?;
        }
        let mut confirm = !files_of(&payload).is_empty();
        if let Some(p) = &old {
            match p.state.as_str() {
                "sent" => return Ok(Claim::Sent(p.result.clone().unwrap_or_default())),
                "sending" if Utc::now() - p.at < SENDING_STALE => {
                    return Err(AppError::conflict("this report is being sent right now"));
                }
                "held" if !confirm => return Ok(Claim::Held(p.id.clone(), false)),
                state => {
                    confirm |= matches!(state, "held" | "canceled");
                    confirm |= !files_of(&p.payload).is_empty();
                }
            }
        }
        let state = if confirm { "held" } else { "sending" };
        let tries = i64::from(!confirm);
        let id = if let Some(p) = old {
            exec(
                tx,
                "UPDATE outputs SET state = ?2, attempts = attempts + ?3, payload = ?4, created_at = ?5, last_error = NULL, result = NULL
                  WHERE id = ?1",
                params![p.id, state, tries, Json(&payload), Ms::now()],
            )?;
            p.id
        } else {
            let id = new_id();
            exec(
                tx,
                "INSERT INTO outputs (id, target, kind, payload, state, idempotency_key, attempts, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![id, TARGET, KIND, Json(&payload), state, key, tries, Ms::now()],
            )?;
            id
        };
        Ok(if confirm { Claim::Held(id, true) } else { Claim::Send(id) })
    })
    .await
}

fn build() -> String {
    if tting_task_manager_base::RELEASE {
        tting_task_manager_base::VERSION.to_string()
    } else {
        format!("{}-dev", tting_task_manager_base::VERSION)
    }
}

fn app_info() -> Value {
    json!({"version": build(), "os": std::env::consts::OS, "arch": std::env::consts::ARCH})
}

/// tting 이 올린 플러그인만 tting 에 알린다. 이 컴퓨터의 폴더 · 파일에서 넣은 것과 다른 저장소의 것은 고칠 사람이 따로 있다.
fn from_tting(p: &PluginAbout, official: &str) -> AppResult<()> {
    let repo = came_from(p)?;
    if repo != official {
        return Err(AppError::invalid(format!(
            "`{}` comes from {repo}, not from tting: offer to open an issue at https://github.com/{repo}/issues",
            p.id
        )));
    }
    Ok(())
}

/// tting.ai 에 보낼 본문과, 같은 것을 한 번만 보내는 키. 비밀을 가리고 앱이 아는 실제 이름을 바꾼 뒤의 글로 만든다.
fn prepare(
    a: &Value,
    names: &StandIns,
    plugin: Option<&PluginAbout>,
) -> AppResult<(Value, String)> {
    let safe = |s: &str| names.apply(&scrub(s.trim()));
    let body = clip(&safe(require_str(a, "body")?), BODY_CHARS);
    let title = clip_line(&safe(str_arg(a, "title").unwrap_or_default()), TITLE_CHARS);
    if body.is_empty() || title.is_empty() {
        return Err(AppError::invalid("title and body are required"));
    }
    let kind = str_arg(a, "kind")
        .filter(|k| LABELS.contains(k))
        .ok_or_else(|| AppError::invalid("kind must be bug or enhancement"))?;
    let issue = a["issue"].as_i64().filter(|n| *n > 0);
    let mut related: Vec<i64> = a["related"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .filter(|n| *n > 0 && Some(*n) != issue)
        .collect();
    related.dedup();
    related.truncate(RELATED_MAX);
    let place = plugin.map_or(String::new(), |p| format!("{}:", p.id));
    let key = match issue {
        Some(n) => format!("{KIND}:{place}{n}:{}", &sha256_hex(&body)[..24]),
        None => format!("{KIND}:{place}{}", &sha256_hex(title.to_lowercase())[..24]),
    };
    let body = match plugin {
        Some(p) => format!("Plugin: {} {}\n\n{body}", p.id, p.version),
        None => body,
    };
    let mut payload = json!({
        "kind": kind,
        "title": title,
        "body": body,
        "app": app_info(),
    });
    if let Some(n) = issue {
        payload["issue"] = json!(n);
    }
    if !related.is_empty() {
        payload["related"] = json!(related);
    }
    Ok((payload, key))
}

/// 신고를 보내고 나간 것으로 적는다. 못 보낸 것은 부르는 쪽이 적는다.
pub(crate) async fn deliver(ctx: &Ctx, id: &str, mut payload: Value) -> AppResult<Value> {
    if let Some(device) = tting_task_manager_accounts::install_id(&ctx.paths.home).await {
        payload["device"] = json!(device);
    }
    let api = ctx.config().tting.api_url;
    let result = send::tting_task_manager_feedback(&api, &payload).await?;
    set_state(ctx.app_sqlite()?, id, "sent", None, Some(result.clone())).await?;
    Ok(result)
}

async fn report(ctx: &Ctx, a: &Value, session: Option<&str>) -> AppResult<ToolOutput> {
    let names = StandIns::of(&ctx.config(), &KEPT_NAMES);
    let plugin = plugin_of(ctx, a)?;
    if let Some(p) = &plugin {
        from_tting(p, &PluginSettings::default().repo)?;
    }
    let (mut payload, key) = prepare(a, &names, plugin.as_ref())?;
    let db = ctx.app_sqlite()?;
    let given: Vec<&str> = a["images"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .collect();
    let files = pictures::attached(db, session, &given).await?;
    if !files.is_empty() {
        payload["files"] = json!(files);
    }
    let id = match claim(db, payload.clone(), key).await? {
        Claim::Sent(result) => {
            return Ok(ToolOutput::new(
                "this report was already sent to the tting-task-manager team",
                result,
            ));
        }
        Claim::Held(id, new) => {
            if new {
                pictures::told(ctx, &id);
            }
            return Ok(ToolOutput::new(
                "not sent yet: waiting for the user to look over the report and its pictures in tting-task-manager → Today and send it",
                json!({"id": id, "state": "held", "images": files.len()}),
            ));
        }
        Claim::Send(id) => id,
    };
    let result = send_claimed(ctx, &id, payload).await?;
    Ok(ToolOutput::new(
        "sent to the tting-task-manager team (they read it in Slack)",
        result,
    ))
}

/// `sending` 으로 잡아 둔 것을 보낸다. 못 보냈으면 까닭을 적어 다시 보낼 수 있게 둔다.
async fn send_claimed(ctx: &Ctx, id: &str, payload: Value) -> AppResult<Value> {
    match deliver(ctx, id, payload).await {
        Ok(result) => {
            ctx.events.changed("outputs");
            Ok(result)
        }
        Err(e) => {
            let msg = tting_task_manager_scrub::scrubbed_line(&e.to_string(), 300);
            set_state(ctx.app_sqlite()?, id, "failed", Some(&msg), None).await?;
            Err(e)
        }
    }
}

/// 사람이 플러그인 화면에서 적은 요청의 본문과 키. 사람이 보고 보내는 글이라 비밀만 가리고 이름은 적은 그대로 둔다.
fn plugin_request(want: &str, detail: &str) -> AppResult<(Value, String)> {
    let want = clip_line(&scrub(want.trim()), TITLE_CHARS);
    if want.is_empty() {
        return Err(AppError::invalid("say which plugin is needed"));
    }
    let detail = clip(&scrub(detail.trim()), BODY_CHARS);
    let text = format!("{want}\n{detail}").to_lowercase();
    let key = format!("{KIND}:request:{}", &sha256_hex(text)[..24]);
    let body = if detail.is_empty() { &want } else { &detail };
    let payload = json!({
        "kind": "enhancement",
        "title": clip_line(&format!("Plugin request: {want}"), TITLE_CHARS),
        "body": body,
        "app": app_info(),
    });
    Ok((payload, key))
}

pub(crate) async fn request_plugin(ctx: &Ctx, want: &str, detail: &str) -> AppResult<Value> {
    let (payload, key) = plugin_request(want, detail)?;
    match claim(ctx.app_sqlite()?, payload.clone(), key).await? {
        Claim::Sent(result) => Ok(result),
        Claim::Send(id) => send_claimed(ctx, &id, payload).await,
        Claim::Held(..) => Err(AppError::conflict("this request is waiting in Today")),
    }
}

pub(crate) fn tools(ctx: &Arc<Ctx>, reg: &mut ToolRegistry) -> AppResult<()> {
    let skills = ctx.skills.get();
    reg.define_with(
        ctx,
        &skills,
        "feedback_lookup",
        vec![req("query", string()), arg("plugin", string())],
        |c, a, _| async move { lookup(&c, &a).await },
    )?;
    reg.define_with(
        ctx,
        &skills,
        "feedback_report",
        vec![
            req("title", string()),
            req("body", string()),
            req("kind", enumeration(&LABELS)),
            arg("plugin", string()),
            arg("issue", integer()),
            arg("related", array_of(integer())),
            arg("images", array_of(string())),
        ],
        |c, a, tc| async move { report(&c, &a, tc.session_id.as_deref()).await },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, at: &str) -> Value {
        json!({"tag_name": tag, "published_at": at, "draft": false})
    }

    fn all() -> Value {
        json!([
            rel("app-v0.1.67", "2026-12-18T20:00:00Z"),
            rel("app-v0.1.66", "2026-12-18T19:00:00Z"),
            {"tag_name": "app-v0.1.68", "published_at": "2026-12-19T00:00:00Z", "draft": true},
            rel("hello-v0.2.1", "2026-12-18T21:00:00Z"),
        ])
    }

    fn list() -> Vec<Release> {
        releases(&all(), RELEASE_TAG)
    }

    fn status(n: Value, linked: &[Pr], installed: Option<Version>) -> Hit {
        classify(&n, linked, &list(), installed).unwrap()
    }

    fn pr(number: i64, open: bool, merged_at: Option<&str>) -> Pr {
        Pr {
            number,
            url: format!("u/{number}"),
            open,
            merged_at: merged_at.and_then(|s| time(&json!(s))),
        }
    }

    #[test]
    fn releases_keep_app_tags_oldest_first() {
        let tags: Vec<String> = list().into_iter().map(|r| r.tag).collect();
        assert_eq!(tags, ["app-v0.1.66", "app-v0.1.67"]);
        let hello = releases(&all(), "hello-v");
        assert_eq!(hello[0].tag, "hello-v0.2.1");
    }

    #[test]
    fn open_issue_by_linked_prs() {
        let issue = json!({"number": 187, "state": "open"});
        assert_eq!(status(issue.clone(), &[], None).status, Status::Open);
        let h = status(issue.clone(), &[pr(220, true, None)], None);
        assert_eq!(h.status, Status::InProgress);
        assert_eq!(h.pr.unwrap().number, 220);
        let h = status(issue, &[pr(221, false, Some("2026-12-20T07:00:00Z"))], None);
        assert_eq!(h.status, Status::Merged);
    }

    #[test]
    fn closed_issue_is_released_in_the_next_release() {
        let issue = json!({"number": 170, "state": "closed", "state_reason": "completed",
            "closed_at": "2026-12-18T19:30:00Z"});
        let h = status(issue.clone(), &[], Some([0, 1, 66]));
        assert_eq!(h.status, Status::Released);
        assert_eq!(h.released_in.as_deref(), Some("app-v0.1.67"));
        assert_eq!(h.installed_has_fix, Some(false));
        assert_eq!(
            status(issue.clone(), &[], Some([0, 1, 67])).installed_has_fix,
            Some(true)
        );
        assert_eq!(status(issue, &[], None).installed_has_fix, None);
    }

    #[test]
    fn pull_requests_by_state() {
        let p = |state: &str, merged: Value| {
            status(
                json!({"number": 1, "state": state, "pull_request": {"merged_at": merged}}),
                &[],
                Some([0, 1, 67]),
            )
            .status
        };
        assert_eq!(p("open", Value::Null), Status::InProgress);
        assert_eq!(p("closed", json!("2026-12-20T07:00:00Z")), Status::Merged);
        assert_eq!(p("closed", json!("2026-12-18T19:20:00Z")), Status::Released);
        assert_eq!(p("closed", Value::Null), Status::Closed);
    }

    #[test]
    fn closed_issues_by_reason() {
        let closed = |reason: &str| {
            status(
                json!({"number": 1, "state": "closed", "state_reason": reason,
                       "closed_at": "2026-12-20T06:51:22Z"}),
                &[],
                None,
            )
            .status
        };
        assert_eq!(closed("not_planned"), Status::NotPlanned);
        assert_eq!(closed("duplicate"), Status::Closed);
        assert_eq!(closed("completed"), Status::Merged);
    }

    #[test]
    fn only_closing_references_link_a_pr() {
        let ev = |n: i64, body: &str, repo: &str| {
            json!({"event": "cross-referenced", "source": {"issue": {
                "number": n, "html_url": format!("u/{n}"), "state": "open", "body": body,
                "pull_request": {"merged_at": null}, "repository": {"full_name": repo}}}})
        };
        let t = json!([
            ev(219, "Closes #187", REPO),
            ev(223, "#187 in_progress (PR #219)", REPO),
            ev(230, "fixes #1870", REPO),
            ev(231, "Fixes https://github.com/VMS-Holdings/tting-task-manager/issues/187", REPO),
            ev(232, "Closes #187", "someone/fork"),
            {"event": "closed"},
        ]);
        let got: Vec<i64> = closing_prs(REPO, 187, &t)
            .iter()
            .map(|p| p.number)
            .collect();
        assert_eq!(got, [219, 231]);
    }

    #[test]
    fn keywords_drop_qualifiers_and_operators() {
        assert_eq!(
            keywords("로그인  repo:other/secret is:open OR \"취소\" 로그인"),
            ["로그인", "취소"]
        );
        assert_eq!(keywords("a b c d e f g h").len(), OR_WORDS);
    }

    #[test]
    fn all_matches_come_before_any_matches() {
        let all = json!({"items": [{"number": 2}]});
        let any = json!({"items": [{"number": 1}, {"number": 2}, {"number": 3}]});
        let order: Vec<i64> = merged_items(&all, &any)
            .iter()
            .filter_map(|n| n["number"].as_i64())
            .collect();
        assert_eq!(order, [2, 1, 3]);
    }

    #[test]
    fn versions_parse_three_parts() {
        assert_eq!(version("0.1.67"), Some([0, 1, 67]));
        assert_eq!(version("0.1"), None);
        assert_eq!(version("0.1.6.7"), None);
        assert!(version("0.1.100").unwrap() > version("0.1.99").unwrap());
    }

    fn names() -> StandIns {
        let cfg = serde_json::from_value(json!({
            "workspaces": [{"name": "brightmart", "projects": [{"name": "tting-task-manager"}]}],
        }))
        .unwrap();
        StandIns::of(&cfg, &KEPT_NAMES)
    }

    #[test]
    fn report_masks_secrets_and_keeps_links() {
        // 시험용 가짜 비밀은 레포 비밀 검사에 걸리지 않게 실행 중에 조립한다.
        let (p, _) = prepare(
            &json!({
                "title": "Cancel is missing in Brightmart",
                "kind": "bug",
                "body": format!("{}=abcdef123456 shown to kim@brightmart.io in tting-task-manager", "token"),
                "issue": 187,
                "related": [187, 173, -1],
            }),
            &names(),
            None,
        )
        .unwrap();
        assert_eq!(p["title"], "Cancel is missing in workspace-1");
        let body = p["body"].as_str().unwrap();
        assert!(!body.contains("abcdef123456"));
        assert!(body.ends_with("shown to person@company.example in tting-task-manager"));
        assert_eq!(p["issue"], 187);
        assert_eq!(p["related"], json!([173]));
        assert_eq!(p["kind"], "bug");
        assert!(p["app"]["version"].as_str().unwrap().ends_with("-dev"));
    }

    #[test]
    fn a_plugin_report_says_which_plugin_and_goes_apart_from_the_app() {
        let a = json!({"title": "Export is empty", "kind": "bug", "body": "Pressed Export."});
        let shop = |repo: Option<&str>| PluginAbout {
            id: "shop".into(),
            version: "0.3.0".into(),
            repo: repo.map(String::from),
        };
        let store = shop(Some("acme/plugins"));
        let (p, key) = prepare(&a, &names(), Some(&store)).unwrap();
        assert_eq!(p["body"], "Plugin: shop 0.3.0\n\nPressed Export.");
        assert_ne!(key, prepare(&a, &names(), None).unwrap().1);
        let at = Place::of(Some(&store)).unwrap();
        assert_eq!(
            (at.repo.as_str(), at.tag.as_str()),
            ("acme/plugins", "shop-v")
        );
        assert_eq!(at.installed, Some([0, 3, 0]));

        assert!(from_tting(&store, "acme/plugins").is_ok());
        let other = from_tting(&store, "tting/plugins").unwrap_err().to_string();
        assert!(other.contains("https://github.com/acme/plugins/issues"));
        let mine = shop(None);
        let fix = from_tting(&mine, "acme/plugins").unwrap_err().to_string();
        assert!(fix.contains("fix it where it is made"));
        assert!(Place::of(Some(&mine)).is_err());
    }

    #[test]
    fn report_needs_title_body_and_kind() {
        let refused = |a: Value| prepare(&a, &names(), None).is_err();
        assert!(refused(json!({"body": "x", "kind": "bug"})));
        assert!(refused(
            json!({"body": "x", "title": "t", "kind": "question"})
        ));
        assert!(refused(json!({"body": " ", "title": "t", "kind": "bug"})));
    }
}
