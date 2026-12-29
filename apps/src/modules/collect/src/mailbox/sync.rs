//! 수집할 때마다 메일 서버에 맞춘다: 받은편지함의 표시, 다른 앱이 옮긴 메일, 다른 앱에서 보낸 메일, 폴더 목록.

use chrono::{Duration, Utc};
use serde_json::json;
use tting_task_manager_base::AppResult;
use tting_task_manager_mail::{Known, Next, Place as On, Server};
use tting_task_manager_secrets::SecretString;
use tting_task_manager_store::mails::{self, At, SENT_ID};
use tting_task_manager_store::{items, ops};

use super::live::place_of;
use crate::env::{Account, CollectEnv, Report};
use crate::imap::{FIRST_DAYS, PER_RUN, SOURCE, cursor, save_mail};

/// 한 회차에 찾아보는, 받은편지함에서 사라진 메일 수.
const LOST_PER_RUN: usize = 40;

type Login = (Server, String, SecretString);

pub(crate) async fn sync(
    env: &CollectEnv,
    acc: &Account,
    at: &Login,
    rep: &mut Report,
) -> AppResult<()> {
    inbox(env, acc, at, rep).await?;
    lost(env, acc, at, rep).await?;
    folders(env, acc, at, rep).await?;
    // 보낸 메일 폴더를 열지 못해도 받은 메일은 모은 것이다.
    match sent(env, acc, at, rep).await {
        Err(e) if e.key() != Some("server.error.mail_no_sent") => {
            tracing::warn!(account = %acc.name, "sent mail not collected: {e}");
        }
        _ => {}
    }
    Ok(())
}

/// 받은편지함의 읽음 · 별표 · 라벨과, 사라진 메일.
async fn inbox(
    env: &CollectEnv,
    acc: &Account,
    (srv, user, password): &Login,
    rep: &mut Report,
) -> AppResult<()> {
    let known = mails::known(&env.store, &acc.name).await?;
    let Some(since) = known.since else {
        return Ok(());
    };
    let started = Utc::now();
    let ask = Known {
        uid_validity: known.uid_validity,
        first_uid: known.first_uid,
        uids: known.uids,
        since: Some(since.date_naive()),
    };
    let found = env
        .mailbox
        .marks(srv, user, password.expose(), &ask)
        .await?;
    let marks = found
        .mails
        .into_iter()
        .map(|m| mails::Mark {
            uid: m.uid,
            seen: m.flags.seen,
            flagged: m.flags.flagged,
            labels: m.flags.labels,
            message_id: m.message_id,
        })
        .collect();
    let n = mails::apply(
        &env.store,
        &acc.name,
        found.uid_validity,
        found.first_uid,
        Some(since),
        marks,
        started,
    )
    .await?;
    if n > 0 {
        rep.add("marked", n as i64);
    }
    Ok(())
}

/// 받은편지함에서 사라진 메일이 어디로 갔는지.
async fn lost(
    env: &CollectEnv,
    acc: &Account,
    (srv, user, password): &Login,
    rep: &mut Report,
) -> AppResult<()> {
    let lost = mails::lost(&env.store, &acc.name, LOST_PER_RUN).await?;
    if lost.is_empty() {
        return Ok(());
    }
    let names: Vec<String> = lost.iter().map(|(_, m)| m.clone()).collect();
    let found = env
        .mailbox
        .locate(srv, user, password.expose(), &names)
        .await?;
    let (mut sets, mut none) = (Vec::new(), Vec::new());
    for ((id, _), found) in lost.into_iter().zip(found) {
        let Some(f) = found else {
            none.push(id);
            continue;
        };
        let (place, folder) = place_of(&f.place, &f.flags);
        let set = mails::Set {
            seen: Some(f.flags.seen),
            flagged: Some(f.flags.flagged),
            at: Some(At {
                place,
                folder,
                uids: Some(f.uids),
            }),
            labels: f.flags.labels,
            snooze: None,
        };
        sets.push((id, set));
    }
    if !sets.is_empty() {
        rep.add("marked", sets.len() as i64);
        mails::set(&env.store, sets).await?;
    }
    mails::sought(&env.store, none).await
}

async fn folders(
    env: &CollectEnv,
    acc: &Account,
    (srv, user, password): &Login,
    rep: &mut Report,
) -> AppResult<()> {
    let got = env.mailbox.folders(srv, user, password.expose()).await?;
    let f = mails::Folders {
        account: acc.name.clone(),
        labels: got.labels,
        items: json!(got.items),
    };
    if mails::set_folders(&env.store, f).await? {
        rep.bump("marked");
    }
    Ok(())
}

/// 다른 메일 앱에서 보낸 메일. 이 앱에서 보낸 메일은 보낼 때 이미 적었다.
async fn sent(
    env: &CollectEnv,
    acc: &Account,
    (srv, user, password): &Login,
    rep: &mut Report,
) -> AppResult<()> {
    let sub =
        ops::ensure_subscription(&env.store, &acc.name, SOURCE, "sent", &acc.name, None).await?;
    let next = Next {
        after: cursor(ops::get_cursor(&env.store, &sub.id).await?.as_deref()),
        since: tting_task_manager_base::time::today_kst() - Duration::days(FIRST_DAYS),
        limit: PER_RUN,
    };
    let batch = env
        .mailbox
        .batch(srv, user, password.expose(), &On::Sent, next)
        .await?;
    for m in &batch.mails {
        if let Some(id) = &m.message_id
            && already_sent(env, &acc.name, id).await?.is_some()
        {
            continue;
        }
        let source_id = match &m.message_id {
            Some(id) => format!("{SENT_ID}{id}"),
            None => format!(
                "{SENT_ID}{}/{}/{}/{}",
                srv.host, acc.name, batch.uid_validity, m.uid
            ),
        };
        let extra = json!({"uid": m.uid, "sent": true});
        save_mail(env, acc, SOURCE, source_id, m, extra, rep).await?;
    }
    let next = format!("{}:{}", batch.uid_validity, batch.last_uid);
    ops::set_sync(&env.store, &sub.id, Some(&next), "ok", None).await
}

/// 이 계정에서 보낸 것으로 이미 적은 메일의 id.
pub(crate) async fn already_sent(
    env: &CollectEnv,
    account: &str,
    message_id: &str,
) -> AppResult<Option<String>> {
    let same = items::same_key(&env.store, "message_id", "mail", message_id).await?;
    let mine =
        |i: &items::Item| i.meta.get("sent").is_some() && i.account.as_deref() == Some(account);
    Ok(same.into_iter().find(mine).map(|i| i.id))
}
