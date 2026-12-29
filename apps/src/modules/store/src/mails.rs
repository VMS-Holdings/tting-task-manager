//! 메일함: 읽음 · 별표 · 있는 곳(`mail_state`)과 스레드 묶음.
//! 상태가 아직 없는 메일은 받은편지함에 있는 읽은 메일로 본다.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tting_task_manager_base::text::clip_line;
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_db::{Json, RowExt, Store, all, first, like_pattern};

use crate::notices::FROM_PEOPLE;

mod state;

pub use state::{
    At, Folders, Held, Known, Mark, Met, SENT_ID, Set, Uids, Woken, apply, folders, has_number,
    held, known, lost, met, set, set_folders, sought, start, stored, wake,
};

const SNIPPET_MAX: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Inbox,
    Archive,
    /// 사용자가 만든 폴더
    Folder,
    Spam,
    Trash,
    /// 다른 메일 앱에서 옮겼고 아직 찾지 못했다.
    Gone,
}

impl Place {
    fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Archive => "archive",
            Self::Folder => "folder",
            Self::Spam => "spam",
            Self::Trash => "trash",
            Self::Gone => "gone",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "archive" => Self::Archive,
            "folder" => Self::Folder,
            "spam" => Self::Spam,
            "trash" => Self::Trash,
            "gone" => Self::Gone,
            _ => Self::Inbox,
        }
    }
    /// 그 메일함을 열어야만 보인다.
    fn hidden(self) -> bool {
        matches!(self, Self::Spam | Self::Trash)
    }
}

/// 받은편지함의 나눔: 사람이 보낸 메일, 구독 소식, 자동 알림.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    People,
    News,
    Notices,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailBox {
    #[default]
    Inbox,
    Starred,
    /// 다시 알림을 걸어 받은편지함에서 뺀 스레드
    Snoozed,
    Sent,
    All,
    Spam,
    Trash,
    /// 사용자가 만든 폴더나 라벨 하나. 이름은 `ThreadQuery::folder`.
    Folder,
}

impl MailBox {
    fn shows(self, p: Place) -> bool {
        match self {
            Self::Spam => p == Place::Spam,
            Self::Trash => p == Place::Trash,
            _ => !p.hidden(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ThreadQuery {
    #[serde(rename = "box", default)]
    pub mailbox: MailBox,
    pub account: Option<String>,
    /// 이 계정들만(프로필). 비어 있으면 모두.
    #[serde(default)]
    pub accounts: Vec<String>,
    pub folder: Option<String>,
    pub category: Option<Category>,
    pub q: Option<String>,
    /// 켠 것끼리는 「또는」으로 거른다.
    #[serde(default)]
    pub unread: bool,
    #[serde(default)]
    pub starred: bool,
    /// 이 메일이 든 스레드는 `unread` · `starred` 에 걸리지 않아도 남긴다. 읽는 중인 메일이 목록에서 사라지지 않게 한다.
    #[serde(default)]
    pub keep: Vec<String>,
    #[serde(default)]
    pub limit: usize,
}

impl ThreadQuery {
    /// 이 계정을 보는가.
    pub fn covers(&self, account: &str) -> bool {
        match &self.account {
            Some(a) => a == account,
            None => self.accounts.is_empty() || self.accounts.iter().any(|a| a == account),
        }
    }
}

/// 묶는 데 필요한 것만 읽은 메일 하나.
#[derive(Debug, Clone)]
struct Light {
    id: String,
    account: String,
    thread: String,
    message_id: Option<String>,
    at: DateTime<Utc>,
    seen: bool,
    flagged: bool,
    place: Place,
    category: Category,
    sent: bool,
    /// 내가 보냈다. 나에게 보낸 메일은 받은 것이면서 보낸 것이다.
    mine: bool,
    snoozed_until: Option<DateTime<Utc>>,
    returned_at: Option<DateTime<Utc>>,
    /// 묻는 폴더나 라벨에 있다.
    filed: bool,
    hit: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mail {
    pub id: String,
    pub account: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub url: Option<String>,
    pub source: String,
    pub at: DateTime<Utc>,
    pub from: Option<Value>,
    pub to: Vec<Value>,
    pub cc: Vec<Value>,
    pub bcc: Vec<Value>,
    pub files: Vec<String>,
    pub automated: bool,
    /// 내가 보낸 메일
    pub sent: bool,
    pub seen: bool,
    pub flagged: bool,
    pub place: Place,
    /// `place` 가 `folder` 일 때 그 폴더의 이름
    pub folder: Option<String>,
    pub labels: Vec<String>,
    /// 받은편지함에서 빼 두었다가 이때 다시 알린다.
    pub snoozed_until: Option<DateTime<Utc>>,
    #[serde(skip)]
    pub message_id: Option<String>,
}

/// 목록의 한 줄.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thread {
    /// 이 줄이 보여 주는 메일: 스레드의 가장 최근 메일, 보낸 편지함에서는 내가 보낸 가장 최근 메일
    pub id: String,
    pub ids: Vec<String>,
    pub account: String,
    pub title: Option<String>,
    pub snippet: Option<String>,
    pub at: DateTime<Utc>,
    /// 보낸 사람들, 처음 나온 차례
    pub people: Vec<Sender>,
    /// 이 줄이 보여 주는 메일을 받는 사람들
    pub to: Vec<Value>,
    pub files: Vec<String>,
    /// 가장 최근에 받은 메일. 읽지 않음으로 되돌릴 때 이 메일을 고친다.
    pub last: String,
    pub unread: Vec<String>,
    pub flagged: bool,
    pub place: Place,
    pub folder: Option<String>,
    pub labels: Vec<String>,
    pub category: Category,
    /// 받은편지함에서 빼 두었다가 이때 다시 알린다.
    pub snoozed_until: Option<DateTime<Utc>>,
    /// 다시 알린 때
    pub returned_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sender {
    pub name: Option<String>,
    pub email: String,
    /// 내가 보냈다
    pub me: bool,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unread {
    pub account: String,
    pub category: Category,
    pub threads: usize,
}

fn light_sql() -> String {
    format!(
        "SELECT i.id, COALESCE(i.account, '') AS account,
           COALESCE(json_extract(i.meta, '$.thread_id'), json_extract(i.meta, '$.references[0]'),
                    json_extract(i.meta, '$.message_id'), i.id) AS thread,
           json_extract(i.meta, '$.message_id') AS message_id,
           COALESCE(i.created_at, i.inserted_at) AS at,
           COALESCE(s.seen, 1) AS seen, COALESCE(s.flagged, 0) AS flagged,
           COALESCE(s.place, 'inbox') AS place, s.snoozed_until, s.returned_at,
           json_extract(i.meta, '$.sent') IS NOT NULL AS sent,
           CASE WHEN {FROM_PEOPLE} THEN 'people'
                WHEN json_extract(i.meta, '$.list_id') IS NOT NULL THEN 'news' ELSE 'notices' END AS category,
           ?3 IS NOT NULL AND ((s.place = 'folder' AND s.folder = ?3)
             OR EXISTS (SELECT 1 FROM json_each(s.labels) WHERE value = ?3)) AS filed,
           ?1 IS NULL OR i.title LIKE ?1 ESCAPE '\\' OR i.body LIKE ?1 ESCAPE '\\'
             OR json_extract(i.meta, '$.from') LIKE ?1 ESCAPE '\\'
             OR json_extract(i.meta, '$.to') LIKE ?1 ESCAPE '\\' AS hit
         FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
         WHERE i.kind = 'mail' AND i.invalid_at IS NULL
           AND (?2 IS NULL OR i.account IN (SELECT value FROM json_each(?2)))"
    )
}

fn lights(c: &Connection, q: &ThreadQuery) -> AppResult<Vec<Light>> {
    let text = q.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let accounts = match &q.account {
        Some(a) => Some(vec![a.clone()]),
        None => (!q.accounts.is_empty()).then(|| q.accounts.clone()),
    };
    let bound = params![text.map(like_pattern), accounts.map(Json), q.folder];
    all(c, &light_sql(), bound, |r| {
        let sent = r.get("sent")?;
        Ok(Light {
            id: r.get("id")?,
            account: r.get("account")?,
            thread: r.get("thread")?,
            message_id: r.get("message_id")?,
            at: r.time("at")?,
            seen: r.get("seen")?,
            flagged: r.get("flagged")?,
            place: Place::parse(&r.get::<_, String>("place")?),
            category: match r.get::<_, String>("category")?.as_str() {
                "people" => Category::People,
                "news" => Category::News,
                _ => Category::Notices,
            },
            sent,
            mine: sent,
            snoozed_until: r.time_opt("snoozed_until")?,
            returned_at: r.time_opt("returned_at")?,
            filed: r.get::<_, Option<bool>>("filed")?.unwrap_or(false),
            hit: r.get::<_, Option<bool>>("hit")?.unwrap_or(false),
        })
    })
}

impl Light {
    fn unread(&self) -> bool {
        !self.seen && !self.sent && self.place != Place::Trash
    }
    fn in_inbox(&self) -> bool {
        !self.sent && self.place == Place::Inbox
    }
}

type Threads = HashMap<(String, String), Vec<Light>>;

fn group(rows: Vec<Light>) -> Threads {
    let mut by = Threads::new();
    for r in rows {
        by.entry((r.account.clone(), r.thread.clone()))
            .or_default()
            .push(r);
    }
    for t in by.values_mut() {
        t.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        // 나에게 보낸 메일은 보낸 것과 받은 것 두 통이다. 받은 것만 남긴다.
        let sent: Vec<String> = t
            .iter()
            .filter(|m| m.sent)
            .filter_map(|m| m.message_id.clone())
            .collect();
        for m in t.iter_mut().filter(|m| !m.sent) {
            m.mine = m.message_id.as_ref().is_some_and(|i| sent.contains(i));
        }
        let twice: Vec<String> = t
            .iter()
            .filter(|m| m.mine && !m.sent)
            .filter_map(|m| m.message_id.clone())
            .collect();
        t.retain(|m| !m.sent || m.message_id.as_ref().is_none_or(|i| !twice.contains(i)));
    }
    by
}

/// 받은편지함에 있는 가장 최근 메일. 스레드의 나눔과 다시 알림은 이 메일을 따른다.
fn newest_received(t: &[Light]) -> Option<&Light> {
    t.iter().rev().find(|m| m.in_inbox())
}

fn category_of(t: &[Light]) -> Category {
    newest_received(t)
        .or_else(|| t.iter().rev().find(|m| !m.sent))
        .map_or(Category::People, |m| m.category)
}

/// 다시 알릴 때까지 받은편지함에서 뺀 스레드면 그때. 새 답장이 오면 바로 돌아온다.
fn snoozed(t: &[Light], now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    newest_received(t)?.snoozed_until.filter(|at| *at > now)
}

fn in_box(t: &[Light], b: MailBox, now: DateTime<Utc>) -> bool {
    let mut shown = t.iter().filter(|m| b.shows(m.place));
    match b {
        MailBox::Inbox => shown.any(Light::in_inbox) && snoozed(t, now).is_none(),
        MailBox::Snoozed => snoozed(t, now).is_some(),
        MailBox::Starred => shown.any(|m| m.flagged),
        MailBox::Sent => shown.any(|m| m.mine),
        MailBox::Folder => shown.any(|m| m.filed),
        MailBox::All | MailBox::Spam | MailBox::Trash => shown.next().is_some(),
    }
}

fn wanted(t: &[Light], q: &ThreadQuery, now: DateTime<Utc>) -> bool {
    in_box(t, q.mailbox, now)
        && q.category.is_none_or(|c| category_of(t) == c)
        && t.iter().any(|m| m.hit)
        && (!(q.unread || q.starred)
            || (q.unread && t.iter().any(Light::unread))
            || (q.starred && t.iter().any(|m| m.flagged))
            || t.iter().any(|m| q.keep.contains(&m.id)))
}

const MAIL_COLS: &str =
    "i.id, COALESCE(i.account, '') AS account, i.title, i.body, i.url, i.source,
    COALESCE(i.created_at, i.inserted_at) AS at, i.meta, COALESCE(s.seen, 1) AS seen,
    COALESCE(s.flagged, 0) AS flagged, COALESCE(s.place, 'inbox') AS place, s.folder,
    COALESCE(s.labels, '[]') AS labels, s.snoozed_until";

fn list(meta: &Value, key: &str) -> Vec<Value> {
    meta[key].as_array().cloned().unwrap_or_default()
}

fn mails_in(c: &Connection, ids: &[String]) -> AppResult<HashMap<String, Mail>> {
    let sql = format!(
        "SELECT {MAIL_COLS} FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
         WHERE i.kind = 'mail' AND i.id IN (SELECT value FROM json_each(?1))"
    );
    let rows = all(c, &sql, params![Json(ids)], |r| {
        let meta: Value = r.json("meta")?;
        let text = |v: Value| v.as_str().map(str::to_string);
        Ok(Mail {
            id: r.get("id")?,
            account: r.get("account")?,
            title: r.get("title")?,
            body: r.get("body")?,
            url: r
                .get::<_, Option<String>>("url")?
                .or_else(|| text(meta["url"].clone())),
            source: r.get("source")?,
            at: r.time("at")?,
            from: meta.get("from").filter(|f| !f.is_null()).cloned(),
            to: list(&meta, "to"),
            cc: list(&meta, "cc"),
            bcc: list(&meta, "bcc"),
            files: list(&meta, "files").into_iter().filter_map(text).collect(),
            automated: meta["automated"].as_bool().unwrap_or(false),
            sent: meta["sent"].as_bool().unwrap_or(false),
            seen: r.get("seen")?,
            flagged: r.get("flagged")?,
            place: Place::parse(&r.get::<_, String>("place")?),
            folder: r.get("folder")?,
            labels: r.json("labels")?,
            snoozed_until: r.time_opt("snoozed_until")?,
            message_id: text(meta["message_id"].clone()),
        })
    })?;
    Ok(rows.into_iter().map(|m| (m.id.clone(), m)).collect())
}

fn people(mails: &[&Mail]) -> Vec<Sender> {
    let mut out: Vec<Sender> = Vec::new();
    for m in mails {
        let Some(from) = &m.from else { continue };
        let email = from["email"].as_str().unwrap_or_default().to_string();
        let unread = !m.seen && !m.sent;
        match out.iter_mut().find(|s| s.email == email) {
            Some(s) => s.unread |= unread,
            None => out.push(Sender {
                name: from["name"].as_str().map(str::to_string),
                email,
                me: m.sent,
                unread,
            }),
        }
    }
    out
}

fn each_once<'a>(all: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in all {
        if !out.contains(s) {
            out.push(s.clone());
        }
    }
    out
}

/// 한 스레드의 메일들(오래된 것부터)로 목록의 한 줄을 만든다. `focus` 는 줄이 보여 줄 메일의 자리.
pub fn thread_of(mails: &[&Mail], focus: usize, category: Category) -> Option<Thread> {
    let shown = mails.get(focus)?;
    let received = || mails.iter().filter(|m| !m.sent);
    let place = [
        Place::Inbox,
        Place::Folder,
        Place::Archive,
        Place::Spam,
        Place::Trash,
    ]
    .into_iter()
    .find(|p| received().any(|m| m.place == *p))
    .unwrap_or(Place::Gone);
    Some(Thread {
        id: shown.id.clone(),
        ids: mails.iter().map(|m| m.id.clone()).collect(),
        account: shown.account.clone(),
        title: mails.iter().find_map(|m| m.title.clone()),
        snippet: shown
            .body
            .as_deref()
            .map(|b| clip_line(b, SNIPPET_MAX))
            .filter(|s| !s.is_empty()),
        at: shown.at,
        people: people(mails),
        to: shown.to.clone(),
        files: each_once(mails.iter().flat_map(|m| &m.files)),
        last: received().next_back().unwrap_or(shown).id.clone(),
        unread: received()
            .filter(|m| !m.seen && m.place != Place::Trash)
            .map(|m| m.id.clone())
            .collect(),
        flagged: mails.iter().any(|m| m.flagged),
        place,
        folder: received()
            .find(|m| m.place == place)
            .and_then(|m| m.folder.clone()),
        labels: each_once(received().flat_map(|m| &m.labels)),
        category,
        snoozed_until: None,
        returned_at: None,
    })
}

/// 줄이 보여 줄 메일의 자리.
fn focus(t: &[&Light], b: MailBox) -> usize {
    let last = t.len().saturating_sub(1);
    match b {
        MailBox::Sent => t.iter().rposition(|m| m.mine).unwrap_or(last),
        _ => last,
    }
}

/// 최근 순 스레드와, 더 있는지.
pub async fn threads(store: &Store, q: ThreadQuery) -> AppResult<(Vec<Thread>, bool)> {
    store
        .read(move |c| {
            let (b, now) = (q.mailbox, Utc::now());
            let all = group(lights(c, &q)?);
            let returned = |t: &[Light]| {
                let m = newest_received(t).filter(|_| b == MailBox::Inbox)?;
                m.returned_at.or(m.snoozed_until)
            };
            let shown = |t: &[Light]| -> Vec<Light> {
                t.iter().filter(|m| b.shows(m.place)).cloned().collect()
            };
            // 다시 알릴 것은 이른 것부터, 나머지는 최근 것부터.
            let order = |t: &[Light]| {
                if b == MailBox::Snoozed {
                    return snoozed(t, now).map_or(0, |at| -at.timestamp_millis());
                }
                let of = shown(t);
                let at = of
                    .get(focus(&of.iter().collect::<Vec<_>>(), b))
                    .map(|m| m.at);
                at.max(returned(t)).map_or(0, |at| at.timestamp_millis())
            };
            let mut hits: Vec<(i64, Vec<Light>)> = all
                .into_values()
                .filter(|t| wanted(t, &q, now))
                .map(|t| (order(&t), t))
                .collect();
            hits.sort_by(|(a, t), (b, u)| (b, &u[0].id).cmp(&(a, &t[0].id)));
            let more = hits.len() > q.limit;
            let hits: Vec<(i64, Vec<Light>)> = hits.into_iter().take(q.limit).collect();
            let ids: Vec<String> = hits
                .iter()
                .flat_map(|(_, t)| t)
                .map(|m| m.id.clone())
                .collect();
            let mails = mails_in(c, &ids)?;
            let row = |(_, t): &(i64, Vec<Light>)| {
                let of = shown(t);
                let full: Vec<&Mail> = of.iter().filter_map(|m| mails.get(&m.id)).collect();
                let at = focus(&of.iter().collect::<Vec<_>>(), b);
                Some(Thread {
                    snoozed_until: snoozed(t, now),
                    returned_at: returned(t),
                    ..thread_of(&full, at, category_of(t))?
                })
            };
            Ok((hits.iter().filter_map(row).collect(), more))
        })
        .await
}

/// 받은편지함의 안 읽은 스레드 수.
pub async fn unread(store: &Store) -> AppResult<Vec<Unread>> {
    store
        .read(|c| {
            let now = Utc::now();
            let mut n: BTreeMap<(String, Category), usize> = BTreeMap::new();
            for t in group(lights(c, &ThreadQuery::default())?).into_values() {
                let unread = |m: &Light| m.unread() && !m.place.hidden();
                if in_box(&t, MailBox::Inbox, now) && t.iter().any(unread) {
                    *n.entry((t[0].account.clone(), category_of(&t)))
                        .or_default() += 1;
                }
            }
            Ok(n.into_iter()
                .map(|((account, category), threads)| Unread {
                    account,
                    category,
                    threads,
                })
                .collect())
        })
        .await
}

/// 그 메일이 든 스레드, 오래된 것부터.
pub async fn thread(store: &Store, id: &str) -> AppResult<Vec<Mail>> {
    let id = id.to_string();
    store
        .read(move |c| {
            let account: Option<Option<String>> = first(
                c,
                "SELECT account FROM items WHERE id = ?1 AND kind = 'mail'",
                [&id],
                |r| r.get(0),
            )?;
            let account = account.ok_or_else(|| AppError::not_found(format!("mail {id}")))?;
            let of = ThreadQuery {
                account,
                ..Default::default()
            };
            let rows = lights(c, &of)?;
            let key = rows.iter().find(|m| m.id == id).map(|m| m.thread.clone());
            let key = key.ok_or_else(|| AppError::not_found(format!("mail {id}")))?;
            let rows = rows.into_iter().filter(|m| m.thread == key).collect();
            let ids: Vec<String> = group(rows).into_values().flatten().map(|m| m.id).collect();
            let mut mails = mails_in(c, &ids)?;
            Ok(ids.iter().filter_map(|i| mails.remove(i)).collect())
        })
        .await
}
