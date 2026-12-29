//! IMAP 받은편지함(네이버 · Gmail 앱 비밀번호 · 다른 서버). 계정 `server` · `username` 과 앱 서버가 내주는 비밀번호로 읽는다.
//! 보낸 사람은 명부 사람이면 `from` 으로 잇는다. 이어 읽을 자리는 `UIDVALIDITY:UID` 커서.

use async_trait::async_trait;
use chrono::Duration;
use serde_json::json;
use tting_task_manager_base::AppResult;
use tting_task_manager_mail::{Mail, Next, Place};
use tting_task_manager_store::items::{self, NewItem};
use tting_task_manager_store::{mails, ops};

use crate::common::{save, seen_person, taken};
use crate::env::{Account, CollectEnv, Report};
use crate::{Collector, mailbox};

pub(crate) const SOURCE: &str = "imap";
/// 처음 읽을 때 거슬러 올라가는 날수.
pub(crate) const FIRST_DAYS: i64 = 14;
/// 한 회차에 읽는 메일 수. 넘치면 다음 회차에 이어 읽는다.
pub(crate) const PER_RUN: usize = 200;

pub struct Imap;

pub(crate) fn cursor(s: Option<&str>) -> Option<(u32, u32)> {
    let (v, u) = s?.split_once(':')?;
    Some((v.parse().ok()?, u.parse().ok()?))
}

#[async_trait]
impl Collector for Imap {
    fn source(&self) -> &'static str {
        SOURCE
    }

    async fn collect(&self, env: &CollectEnv, acc: &Account, rep: &mut Report) -> AppResult<()> {
        let at = mailbox::login(env, acc).await?;
        let (srv, user, password) = &at;
        let sub =
            ops::ensure_subscription(&env.store, &acc.name, SOURCE, "account", &acc.name, None)
                .await?;
        let next = Next {
            after: cursor(ops::get_cursor(&env.store, &sub.id).await?.as_deref()),
            since: tting_task_manager_base::time::today_kst() - Duration::days(FIRST_DAYS),
            limit: PER_RUN,
        };
        let batch = env
            .mailbox
            .batch(srv, user, password.expose(), &Place::Inbox, next)
            .await?;
        for m in &batch.mails {
            // Message-ID 가 없으면 번호가 이름이다.
            if m.message_id.is_none()
                && mails::has_number(&env.store, &acc.name, batch.uid_validity, m.uid).await?
            {
                continue;
            }
            let source_id = match &m.message_id {
                Some(id) => id.clone(),
                None => format!("{}/{}/{}/{}", srv.host, acc.name, batch.uid_validity, m.uid),
            };
            save_mail(env, acc, SOURCE, source_id, m, json!({"uid": m.uid}), rep).await?;
        }
        let next = format!("{}:{}", batch.uid_validity, batch.last_uid);
        ops::set_sync(&env.store, &sub.id, Some(&next), "ok", None).await?;
        mailbox::sync(env, acc, &at, rep).await
    }
}

/// 메일 하나 → `kind=mail`. `extra` 는 소스마다 다른 meta(UID · 스레드 등).
/// 저장한 원문의 id. 다른 연결이 같은 메일을 이미 모았으면 `None`.
pub(crate) async fn save_mail(
    env: &CollectEnv,
    acc: &Account,
    source: &str,
    source_id: String,
    m: &Mail,
    extra: serde_json::Value,
    rep: &mut Report,
) -> AppResult<Option<String>> {
    // 자동 메일의 보낸 주소는 사람이 아니다: 명부에 있을 때만 잇는다
    let from = match &m.from {
        Some(a) if m.automated => items::person_for(&env.store, "email", &a.email).await?,
        Some(a) => {
            let (mail, name) = (Some(a.email.as_str()), a.name.as_deref());
            seen_person(&env.store, acc, "email", &a.email, None, name, mail).await?
        }
        None => None,
    };
    let at = m.date.unwrap_or_else(chrono::Utc::now);
    // References 를 쓰지 않는 메일 앱의 답장도 같은 스레드로 묶이게 한다.
    let references = match (&m.references[..], &m.in_reply_to) {
        ([], Some(id)) => vec![id.clone()],
        (all, _) => all.to_vec(),
    };
    let body = m.text.as_deref().map(tting_task_manager_scrub::scrub);
    let mut meta = json!({
        "from": m.from,
        "to": m.to,
        "cc": m.cc,
        "message_id": m.message_id,
        "references": references,
        "list_id": m.list_id,
        "automated": m.automated,
        "account": acc.name,
        "files": m.files,
    });
    if !m.bcc.is_empty() {
        meta["bcc"] = json!(m.bcc);
    }
    if let (Some(meta), serde_json::Value::Object(more)) = (meta.as_object_mut(), extra) {
        meta.extend(more);
    }
    let item = NewItem {
        kind: "mail".into(),
        title: m.subject.clone(),
        body,
        source: source.into(),
        source_id,
        account: Some(acc.name.clone()),
        meta,
        created_at: Some(at),
        updated_at: Some(at),
        ..Default::default()
    };
    if let Some(id) = m.message_id.as_deref().filter(|i| i.contains('@'))
        && item.meta.get("sent").is_none()
        && taken(env, &item, "message_id", "mail", id).await?
    {
        rep.bump("drop:duplicate");
        return Ok(None);
    }
    let verb = match item.meta.get("sent") {
        Some(_) => "sent",
        None => "received",
    };
    let item = save(&env.store, acc, rep, item, from.as_deref(), verb, at).await?;
    if let Some(seen) = m.seen {
        mails::start(&env.store, &item.id, seen, m.flagged).await?;
    }
    if m.automated {
        rep.bump("automated");
    }
    Ok(Some(item.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors() {
        assert_eq!(cursor(Some("7:120")), Some((7, 120)));
        assert_eq!(cursor(Some("bad")), None);
        assert_eq!(cursor(None), None);
    }
}
