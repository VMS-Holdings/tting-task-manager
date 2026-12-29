//! 「비서 세팅」에서 켜는 예약 프롬프트: 아침 브리핑 · 협업 제안 · 저장한 링크 · 주간 정리.
//! 정한 때에 컴퓨터가 꺼져 있었으면 `late` 안에 켰을 때 돌고, 협업 제안은 새 메일이 있을 때만 모델을 부른다.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tting_task_manager_base::text::{clip, clip_line};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_db::{RowExt, all, first};
use tting_task_manager_runtime::Ctx;

const MEMORY_TIMEOUT: Duration = Duration::from_secs(5);
const MAILS_MAX: usize = 50;
/// 오래 꺼 두었다 켜면 그동안의 메일을 다 보지 않는다
const LOOK_BACK: chrono::Duration = chrono::Duration::days(3);
const MAIL_BODY_CHARS: usize = 600;
const HEADLINE_CHARS: usize = 120;
/// 알릴 것이 없을 때의 답 (`batch/prompt-job` `## skip-empty`)
const NOTHING: &str = "NOTHING_NEW";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Starter {
    Brief,
    Offers,
    Saved,
    Weekly,
}

impl Starter {
    pub(crate) const ALL: [Self; 4] = [Self::Brief, Self::Offers, Self::Saved, Self::Weekly];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Brief => "brief",
            Self::Offers => "offers",
            Self::Saved => "saved",
            Self::Weekly => "weekly",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|x| x.as_str() == s)
    }

    /// 이만큼 늦어도 건너뛰지 않고 돈다.
    pub(crate) fn late(self) -> chrono::Duration {
        chrono::Duration::hours(match self {
            Self::Brief => 4,
            Self::Offers | Self::Saved | Self::Weekly => 12,
        })
    }
}

pub async fn starters_on(ctx: &Ctx) -> AppResult<Vec<Starter>> {
    let found: Vec<String> = ctx
        .app_sqlite()?
        .read(|c| {
            all(
                c,
                "SELECT starter FROM batch_jobs WHERE starter IS NOT NULL AND enabled",
                [],
                |r| r.get(0),
            )
        })
        .await?;
    Ok(found.iter().filter_map(|s| Starter::parse(s)).collect())
}

/// 아직 보지 않은 메일의 시작: 마지막으로 끝까지 본 때. 실패한 회차의 메일은 다음에 다시 본다.
pub(crate) async fn unread_since(
    ctx: &Ctx,
    job: &str,
    created_at: DateTime<Utc>,
) -> AppResult<DateTime<Utc>> {
    let job = job.to_owned();
    let last = ctx
        .app_sqlite()?
        .read(move |c| {
            first(
                c,
                "SELECT started_at FROM batch_job_runs WHERE job_id = ?1 AND state = 'done' ORDER BY started_at DESC LIMIT 1",
                [job],
                |r| r.time("started_at"),
            )
        })
        .await?;
    Ok(last.unwrap_or(created_at).max(Utc::now() - LOOK_BACK))
}

pub(crate) async fn new_mails(ctx: &Arc<Ctx>, since: DateTime<Utc>) -> AppResult<Vec<Value>> {
    let args = json!({"since": since, "limit": MAILS_MAX});
    let found = ctx
        .call_rpc_within("memory.mails", args, MEMORY_TIMEOUT)
        .await?
        .ok_or_else(|| AppError::unavailable("collected mail is not readable right now"))?;
    Ok(found["items"].as_array().cloned().unwrap_or_default())
}

pub(crate) fn mail_lines(mails: &[Value]) -> String {
    let one = |m: &Value| {
        let from = &m["meta"]["from"];
        let who: Vec<&str> = [&from["name"], &from["email"]]
            .into_iter()
            .filter_map(Value::as_str)
            .collect();
        format!(
            "### {}\nFrom: {}\nReceived: {}\n{}",
            clip_line(m["title"].as_str().unwrap_or("-"), HEADLINE_CHARS),
            who.join(" · "),
            m["created_at"].as_str().unwrap_or("-"),
            clip(
                m["body"].as_str().unwrap_or_default().trim(),
                MAIL_BODY_CHARS
            ),
        )
    };
    mails.iter().map(one).collect::<Vec<_>>().join("\n\n")
}

pub(crate) fn is_nothing(text: &str) -> bool {
    text.trim_matches(|c: char| !c.is_alphanumeric()) == NOTHING
}

/// 알림에 싣는 한 줄: 제목 줄이 아닌 첫 줄. 제목뿐이면 그 제목.
pub(crate) fn headline(text: &str) -> String {
    let lines = || text.lines().map(str::trim).filter(|l| !l.is_empty());
    let line = lines()
        .find(|l| !l.starts_with('#'))
        .or_else(|| lines().next())
        .unwrap_or_default();
    let plain = line.trim_start_matches(['#', '-', '*', '>', ' ']);
    clip_line(&plain.replace("**", ""), HEADLINE_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_line_skips_headings_and_marks() {
        assert_eq!(
            headline("# 브리핑\n\n- **10시** 주간 회의"),
            "10시 주간 회의"
        );
        assert_eq!(headline("## 제목뿐"), "제목뿐");
        assert_eq!(headline(" \n"), "");
    }

    #[test]
    fn only_the_bare_answer_means_nothing_to_tell() {
        assert!(is_nothing("NOTHING_NEW"));
        assert!(is_nothing("\n`NOTHING_NEW`.\n"));
        assert!(!is_nothing("NOTHING_NEW 외에 제안 1건"));
        assert!(!is_nothing(""));
    }

    #[test]
    fn mails_become_text_with_the_sender() {
        let got = mail_lines(&[json!({
            "title": "협업 제안", "body": "  함께 해요  ", "created_at": "2026-12-29T01:00:00Z",
            "meta": {"from": {"name": "Mina", "email": "mina@acme.example"}}
        })]);
        assert_eq!(
            got,
            "### 협업 제안\nFrom: Mina · mina@acme.example\nReceived: 2026-12-29T01:00:00Z\n함께 해요"
        );
    }
}
