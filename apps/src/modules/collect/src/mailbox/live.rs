//! 모아 두지 않는 메일: 스팸함과, 사용자가 만든 폴더(Gmail 은 라벨)의 목록을 메일 서버에서 그때그때 읽는다.
//! 이런 메일의 이름은 `@` 로 시작하고 계정 · 폴더 · 번호 · Message-ID 가 들어 있다. 답장하거나 할 일로 만들 때 원문으로 들인다.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::Utc;
use futures::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tting_task_manager_accounts::names;
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_mail::{Ask, Flags, Key, Mail, Place as On, Uids, parse};
use tting_task_manager_store::items;
use tting_task_manager_store::mails::{self, At, Category, MailBox, Place, Thread, ThreadQuery};

use super::{login, source};
use crate::env::{Account, CollectEnv, Report};
use crate::{imap, store_account};

const MARK: char = '@';
/// 최근에 본 폴더 몇 개의 머리글만 남긴다.
const FOLDERS_KEPT: usize = 12;
const MAILS_KEPT: usize = 3000;

/// 모아 두지 않은 메일 하나가 있는 곳.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Remote(
    pub String,
    pub On,
    pub Option<(u32, u32)>,
    /// Message-ID
    pub Option<String>,
);

impl Remote {
    pub fn id(&self) -> String {
        let text = serde_json::to_string(self).unwrap_or_default();
        format!("{MARK}{}", URL_SAFE_NO_PAD.encode(text))
    }

    pub fn read(id: &str) -> Option<Self> {
        let raw = URL_SAFE_NO_PAD.decode(id.strip_prefix(MARK)?).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    pub fn key(&self) -> Key {
        Key {
            uids: self.2.map(|(v, u)| (v, vec![u])),
            message_id: self.3.clone(),
        }
    }
}

pub(super) fn is_remote(id: &str) -> bool {
    id.starts_with(MARK)
}

type One = (Flags, Arc<Mail>);

#[derive(Debug, Clone, Default)]
struct Folder {
    validity: u32,
    mails: BTreeMap<u32, One>,
}

type Kept = ((String, On), Folder);
static SEEN: Mutex<VecDeque<Kept>> = Mutex::new(VecDeque::new());

fn kept(account: &str, on: &On) -> Folder {
    let seen = SEEN.lock().expect("mail folders");
    let hit = seen.iter().find(|((a, o), _)| a == account && o == on);
    hit.map(|(_, f)| f.clone()).unwrap_or_default()
}

fn keep(account: &str, on: &On, mut f: Folder) {
    while f.mails.len() > MAILS_KEPT {
        f.mails.pop_first();
    }
    let mut seen = SEEN.lock().expect("mail folders");
    seen.retain(|((a, o), _)| !(a == account && o == on));
    seen.push_front(((account.into(), on.clone()), f));
    while seen.len() > FOLDERS_KEPT {
        seen.pop_back();
    }
}

/// 방금 고친 메일을 다음 목록을 받기 전에도 고친 대로 보인다. `None` 이면 그 폴더에서 없앤다.
pub(super) fn touch(r: &Remote, f: impl FnOnce(&mut Flags) -> Option<()>) {
    let Some((v, uid)) = r.2 else { return };
    let mut seen = SEEN.lock().expect("mail folders");
    let mut all = seen.iter_mut();
    let hit = all.find(|((a, o), k)| *a == r.0 && *o == r.1 && k.validity == v);
    if let Some((_, folder)) = hit
        && let Some((flags, _)) = folder.mails.get_mut(&uid)
        && f(flags).is_none()
    {
        folder.mails.remove(&uid);
    }
}

pub(super) fn flags(r: &Remote) -> Option<Flags> {
    let (v, uid) = r.2?;
    let f = kept(&r.0, &r.1);
    (f.validity == v).then(|| f.mails.get(&uid).map(|(f, _)| f.clone()))?
}

/// 서버의 폴더가 앱에서 어디인지. Gmail 의 라벨 폴더에 있는 메일은 받은편지함이나 보관함에 있다.
pub(super) fn place_of(on: &On, flags: &Flags) -> (Place, Option<String>) {
    match on {
        On::Inbox | On::Sent => (Place::Inbox, None),
        On::Archive => (Place::Archive, None),
        On::Trash => (Place::Trash, None),
        On::Spam => (Place::Spam, None),
        On::Folder(_) if flags.inbox => (Place::Inbox, None),
        On::Folder(_) if flags.labels.is_some() => (Place::Archive, None),
        On::Folder(name) => (Place::Folder, Some(name.clone())),
    }
}

fn category(m: &Mail) -> Category {
    match (m.automated, &m.list_id) {
        (false, _) => Category::People,
        (true, Some(_)) => Category::News,
        (true, None) => Category::Notices,
    }
}

/// 스레드를 묶는 이름. 모아 둔 메일과 같은 차례로 고른다.
fn thread_key<'a>(m: &'a Mail, id: &'a str) -> &'a str {
    let first = m.references.first().or(m.in_reply_to.as_ref());
    first.or(m.message_id.as_ref()).map_or(id, String::as_str)
}

/// 폴더 하나와 그 계정의 내 주소.
struct Of<'a> {
    account: &'a str,
    me: Option<String>,
    on: &'a On,
}

impl<'a> Of<'a> {
    fn new(env: &CollectEnv, account: &'a str, on: &'a On) -> Self {
        Self {
            account,
            me: names::email_of(&env.config, account).map(|e| e.to_lowercase()),
            on,
        }
    }
}

fn row(of: &Of<'_>, id: String, (flags, m): &One) -> mails::Mail {
    let (place, folder) = place_of(of.on, flags);
    let people = |all: &[_]| all.iter().map(|a| json!(a)).collect();
    mails::Mail {
        id,
        account: of.account.into(),
        title: m.subject.clone(),
        body: m.text.as_deref().map(tting_task_manager_scrub::scrub),
        url: None,
        source: imap::SOURCE.into(),
        at: m.date.unwrap_or_else(Utc::now),
        from: m.from.as_ref().map(|a| json!(a)),
        to: people(&m.to),
        cc: people(&m.cc),
        bcc: people(&m.bcc),
        files: m.files.clone(),
        automated: m.automated,
        sent: of.me.is_some() && m.from.as_ref().map(|a| &a.email) == of.me.as_ref(),
        seen: flags.seen,
        flagged: flags.flagged,
        place,
        folder,
        labels: flags.labels.clone().unwrap_or_default(),
        snoozed_until: None,
        message_id: m.message_id.clone(),
    }
}

type Group = Vec<(mails::Mail, Category)>;

/// 받아 둔 폴더의 메일을 스레드로 묶는다. 모아 둔 메일은 그 id 를 쓴다.
fn groups(of: &Of<'_>, f: &Folder, have: &HashMap<String, String>) -> Vec<Group> {
    let mut by: HashMap<&str, Group> = HashMap::new();
    let ids: Vec<(String, &One)> = f
        .mails
        .iter()
        .map(|(uid, one)| {
            let message_id = one.1.message_id.clone();
            let own = message_id.as_ref().and_then(|m| have.get(m)).cloned();
            let uids = Some((f.validity, *uid));
            let new = || Remote(of.account.into(), of.on.clone(), uids, message_id);
            (own.unwrap_or_else(|| new().id()), one)
        })
        .collect();
    for (id, one) in &ids {
        let g = by.entry(thread_key(&one.1, id)).or_default();
        // 같은 메일이 두 통 들어 있으면 하나만 보인다.
        if one.1.message_id.is_none() || g.iter().all(|(m, _)| m.message_id != one.1.message_id) {
            g.push((row(of, id.clone(), one), category(&one.1)));
        }
    }
    let mut out: Vec<Group> = by.into_values().collect();
    for g in &mut out {
        g.sort_by(|(a, _), (b, _)| (a.at, &a.id).cmp(&(b.at, &b.id)));
    }
    out
}

fn message_ids(f: &Folder) -> Vec<String> {
    let all = f.mails.values();
    all.filter_map(|(_, m)| m.message_id.clone()).collect()
}

async fn one_account(
    env: &CollectEnv,
    acc: &Account,
    on: &On,
    q: &ThreadQuery,
) -> AppResult<(Vec<Thread>, bool)> {
    let started = Utc::now();
    let (srv, user, password) = login(env, acc).await?;
    let mut f = kept(&acc.name, on);
    let text = q.q.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let ask = Ask {
        q: text.map(str::to_string),
        unread: q.unread,
        starred: q.starred,
        limit: q.limit,
        have: Some((f.validity, f.mails.keys().copied().collect())),
    };
    let got = env
        .mailbox
        .list(&srv, &user, password.expose(), on, &ask)
        .await?;
    if f.validity != got.uid_validity {
        f = Folder {
            validity: got.uid_validity,
            ..Default::default()
        };
    }
    let listed: HashSet<u32> = got.mails.iter().map(|(u, ..)| *u).collect();
    if text.is_none() && !q.unread && !q.starred {
        // 받은 범위 안에서 사라진 메일은 다른 곳으로 옮긴 것이다.
        let from = match got.more {
            true => listed.iter().min().copied().unwrap_or(0),
            false => 0,
        };
        f.mails.retain(|u, _| *u < from || listed.contains(u));
    }
    let mut met = Vec::new();
    for (uid, flags, mail) in got.mails {
        let mail = mail.map(Arc::new);
        let Some(mail) = mail.or_else(|| f.mails.get(&uid).map(|(_, m)| m.clone())) else {
            continue;
        };
        met.extend(mail.message_id.clone().map(|message_id| mails::Met {
            message_id,
            seen: flags.seen,
            flagged: flags.flagged,
            labels: flags.labels.clone(),
        }));
        f.mails.insert(uid, (flags, mail));
    }
    keep(&acc.name, on, f.clone());
    let at = place_of(on, &met_flags(&met));
    mails::met(&env.store, &acc.name, at, met, started).await?;
    let have = mails::stored(&env.store, &acc.name, message_ids(&f)).await?;
    let shown: HashSet<String> = listed
        .iter()
        .filter_map(|u| f.mails.get(u))
        .filter_map(|(_, m)| m.message_id.clone())
        .collect();
    let wanted = |g: &Group| {
        g.iter().any(|(m, _)| {
            q.keep.contains(&m.id)
                || m.message_id.as_ref().is_some_and(|i| shown.contains(i))
                || Remote::read(&m.id)
                    .is_some_and(|r| r.2.is_some_and(|(_, u)| listed.contains(&u)))
        })
    };
    let rows = groups(&Of::new(env, &acc.name, on), &f, &have)
        .into_iter()
        .filter(wanted)
        .filter_map(|g| {
            let kind = g.last()?.1;
            let of: Vec<&mails::Mail> = g.iter().map(|(m, _)| m).collect();
            mails::thread_of(&of, of.len() - 1, kind)
        })
        .collect();
    Ok((rows, got.more))
}

/// 만난 메일이 라벨을 가진 서버의 것인지만 본다.
fn met_flags(met: &[mails::Met]) -> Flags {
    Flags {
        labels: met.iter().find_map(|m| m.labels.clone()),
        ..Default::default()
    }
}

/// 메일함 이름이 가리키는 서버의 폴더. 모아 둔 메일로 보일 수 있는 메일함이면 `None`.
pub(super) fn folder_of(q: &ThreadQuery) -> AppResult<Option<On>> {
    match (q.mailbox, &q.folder, &q.account) {
        (MailBox::Spam, ..) => Ok(Some(On::Spam)),
        (MailBox::Folder, Some(name), Some(_)) => Ok(Some(On::Folder(name.clone()))),
        (MailBox::Folder, ..) => Err(AppError::invalid("folder: account and folder are needed")),
        _ => Ok(None),
    }
}

/// 서버의 폴더에서 읽은 스레드, 더 있는지, 읽지 못한 연결의 이름. 하나도 읽지 못했으면 오류다.
pub(super) async fn threads(
    env: &CollectEnv,
    on: &On,
    q: &ThreadQuery,
) -> AppResult<(Vec<Thread>, bool, Vec<String>)> {
    let accounts: Vec<Account> = env
        .config
        .accounts
        .iter()
        .filter(|(k, a)| a.source == imap::SOURCE && q.covers(k))
        .map(|(k, a)| Account::from_config(k, a))
        .collect();
    let all = join_all(accounts.iter().map(|a| one_account(env, a, on, q))).await;
    let (mut rows, mut more, mut failed, mut read) = (Vec::new(), false, Vec::new(), 0);
    let mut error = None;
    for (acc, got) in accounts.iter().zip(all) {
        match got {
            Ok((r, m)) => {
                rows.extend(r);
                more |= m;
                read += 1;
            }
            // 스팸함이 없는 서버도 있다.
            Err(e) if e.key() == Some("server.error.mail_no_spam") => read += 1,
            Err(e) => {
                tracing::warn!(account = %acc.name, "mail folder not read: {e}");
                failed.push(names::of_account(&env.config, &acc.name));
                error = error.or(Some(e));
            }
        }
    }
    if let Some(e) = error.filter(|_| read == 0) {
        return Err(e);
    }
    rows.sort_by(|a, b| (b.at, &b.id).cmp(&(a.at, &a.id)));
    more |= rows.len() > q.limit;
    let rows = rows.into_iter().take(q.limit).collect();
    Ok((rows, more, failed))
}

/// 폴더의 목록에서 연 스레드. 모아 둔 메일이 섞여 있으면 그 스레드의 나머지 메일도 함께 낸다.
pub async fn thread(
    env: &CollectEnv,
    id: &str,
    at: Option<(String, On)>,
) -> AppResult<Vec<mails::Mail>> {
    let remote = Remote::read(id);
    let at = remote.as_ref().map(|r| (r.0.clone(), r.1.clone())).or(at);
    let mut out: Vec<mails::Mail> = Vec::new();
    if let Some((account, on)) = &at {
        let f = kept(account, on);
        let have = mails::stored(&env.store, account, message_ids(&f)).await?;
        let all = groups(&Of::new(env, account, on), &f, &have);
        let hit = all.into_iter().find(|g| g.iter().any(|(m, _)| m.id == id));
        out = hit.into_iter().flatten().map(|(m, _)| m).collect();
    }
    let own = match &remote {
        None => Some(id.to_string()),
        Some(_) => out.iter().map(|m| &m.id).find(|i| !is_remote(i)).cloned(),
    };
    if let Some(own) = own {
        let more = mails::thread(&env.store, &own).await?;
        let same = |a: &mails::Mail, b: &mails::Mail| {
            a.id == b.id || (a.message_id.is_some() && a.message_id == b.message_id)
        };
        out.retain(|m| more.iter().all(|x| !same(x, m)));
        out.extend(more);
    }
    if let (true, Some(r)) = (out.is_empty(), &remote) {
        // 앱을 다시 켰거나 방금 옮긴 메일이다.
        let raw = source(env, id).await?.ok_or_else(super::moved_away)?;
        let one = (
            flags(r).unwrap_or(SEEN_MAIL),
            Arc::new(parse(0, &raw, None)),
        );
        out.push(row(&Of::new(env, &r.0, &r.1), id.into(), &one));
    }
    out.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
    Ok(out)
}

const SEEN_MAIL: Flags = Flags {
    seen: true,
    flagged: false,
    labels: None,
    inbox: false,
};

/// 모아 두지 않은 메일을 원문으로 들이고 그 id 를 돌려준다. 이미 모아 둔 메일이면 그대로.
pub async fn adopt(env: &CollectEnv, id: &str) -> AppResult<String> {
    let Some(r) = Remote::read(id) else {
        return Ok(id.to_string());
    };
    let Remote(account, on, uid, _) = &r;
    let acc = store_account(&env.config, account)?;
    let raw = source(env, id).await?.ok_or_else(super::moved_away)?;
    let mail = parse(uid.map_or(0, |(_, u)| u), &raw, None);
    if let Some(m) = &mail.message_id {
        let have = mails::stored(&env.store, account, vec![m.clone()]).await?;
        if let Some(own) = have.into_values().next() {
            return Ok(own);
        }
    }
    let source_id = match (&mail.message_id, uid) {
        (Some(m), _) => m.clone(),
        (None, Some((v, u))) => {
            let folder = URL_SAFE_NO_PAD.encode(serde_json::to_string(on)?);
            format!("{account}/{folder}/{v}/{u}")
        }
        (None, None) => return Err(super::moved_away()),
    };
    let flags = flags(&r).unwrap_or(SEEN_MAIL);
    let mut rep = Report::new(&acc);
    let extra = json!({"uid": mail.uid});
    let saved = imap::save_mail(env, &acc, imap::SOURCE, source_id, &mail, extra, &mut rep).await?;
    let Some(own) = saved else {
        // 다른 연결이 같은 메일을 이미 모았다.
        let name = mail.message_id.unwrap_or_default();
        let same = items::same_key(&env.store, "message_id", "mail", &name).await?;
        let mut same = same.into_iter().filter(|i| i.meta.get("sent").is_none());
        return same.next().map(|i| i.id).ok_or_else(super::moved_away);
    };
    let labels = is_labels(env, account).await?;
    let known = Flags {
        labels: flags.labels.clone().or(labels.then(Vec::new)),
        ..flags.clone()
    };
    let (place, folder) = place_of(on, &known);
    // 라벨 폴더의 번호는 받은편지함이나 보관함의 번호가 아니다.
    let own_folder = !(labels && matches!(on, On::Folder(_)));
    let uids: Option<Uids> = uid.filter(|_| own_folder).map(|(v, u)| (v, vec![u]));
    let set = mails::Set {
        seen: Some(flags.seen),
        flagged: Some(flags.flagged),
        at: Some(At {
            place,
            folder,
            uids,
        }),
        labels: flags.labels,
        snooze: None,
    };
    mails::set(&env.store, vec![(own.clone(), set)]).await?;
    Ok(own)
}

/// 이 계정의 폴더가 라벨인지(Gmail).
pub(super) async fn is_labels(env: &CollectEnv, account: &str) -> AppResult<bool> {
    let all = mails::folders(&env.store).await?;
    Ok(all.iter().any(|f| f.account == account && f.labels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_mails_that_are_not_kept() {
        let r = Remote(
            "work_imap".into(),
            On::Folder("거래처/ACME".into()),
            Some((7, 12)),
            Some("m1@a".into()),
        );
        let id = r.id();
        assert!(
            is_remote(&id)
                && id[1..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        );
        assert_eq!(Remote::read(&id), Some(r));
        for bad in ["01JABC", "@", "@!!", "@e30"] {
            assert_eq!(Remote::read(bad), None, "{bad}");
        }
    }
}
