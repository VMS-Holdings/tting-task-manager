//! 메일함: 읽음 · 별표 · 있는 곳(`mail_state`)과 스레드 묶음.
//! 상태가 아직 없는 메일은 받은편지함에 있는 읽은 메일로 본다.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tting_task_manager_base::text::clip_line;
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_db::{Json, Ms, RowExt, Store, all, exec, first, like_pattern, scalar};

use crate::notices::FROM_PEOPLE;

const SNIPPET_MAX: usize = 240;
/// 받은편지함의 표시를 처음 맞춰 볼 때 거슬러 올라가는 상한.
const LOOK_BACK: TimeDelta = TimeDelta::days(365);
/// 받은 시각과 메일에 적힌 시각이 다를 수 있어 넉넉히 잡는다.
const DATE_SLACK: TimeDelta = TimeDelta::days(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Inbox,
    Archive,
    Trash,
    /// 다른 메일 앱에서 옮겼다.
    Gone,
}

impl Place {
    fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Archive => "archive",
            Self::Trash => "trash",
            Self::Gone => "gone",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "archive" => Self::Archive,
            "trash" => Self::Trash,
            "gone" => Self::Gone,
            _ => Self::Inbox,
        }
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
    All,
    Trash,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ThreadQuery {
    #[serde(rename = "box", default)]
    pub mailbox: MailBox,
    pub account: Option<String>,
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

/// 묶는 데 필요한 것만 읽은 메일 하나.
#[derive(Debug, Clone)]
struct Light {
    id: String,
    account: String,
    thread: String,
    at: DateTime<Utc>,
    seen: bool,
    flagged: bool,
    place: Place,
    category: Category,
    sent: bool,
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
    pub files: Vec<String>,
    pub automated: bool,
    /// 이 앱에서 보낸 메일
    pub sent: bool,
    pub seen: bool,
    pub flagged: bool,
    pub place: Place,
}

/// 목록의 한 줄.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thread {
    /// 스레드의 가장 최근 메일
    pub id: String,
    pub ids: Vec<String>,
    pub account: String,
    pub title: Option<String>,
    pub snippet: Option<String>,
    pub at: DateTime<Utc>,
    /// 보낸 사람들, 처음 나온 차례
    pub people: Vec<Sender>,
    pub files: Vec<String>,
    /// 가장 최근에 받은 메일. 읽지 않음으로 되돌릴 때 이 메일을 고친다.
    pub last: String,
    pub unread: Vec<String>,
    pub flagged: bool,
    pub place: Place,
    pub category: Category,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sender {
    pub name: Option<String>,
    pub email: String,
    /// 내가 이 앱에서 보냈다
    pub me: bool,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unread {
    pub account: String,
    pub category: Category,
    pub threads: usize,
}

/// 폴더의 `UIDVALIDITY` 와 그 메일의 UID 들. 같은 메일이 한 폴더에 두 통 있을 수 있다.
pub type Uids = (u32, Vec<u32>);

/// 메일 서버에서 그 메일을 찾을 단서와 지금 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub source: String,
    pub account: String,
    pub uids: Option<Uids>,
    pub message_id: Option<String>,
    pub place: Place,
    pub sent: bool,
}

/// 받은편지함의 표시를 맞춰 보려고 미리 아는 것.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub uid_validity: Option<u32>,
    pub first_uid: u32,
    pub uids: HashSet<u32>,
    /// 가장 오래된 메일의 날짜. 모아 둔 메일이 없으면 `None`.
    pub since: Option<DateTime<Utc>>,
}

/// 받은편지함에 있는 메일 하나의 표시.
#[derive(Debug, Clone)]
pub struct Mark {
    pub uid: u32,
    pub seen: bool,
    pub flagged: bool,
    pub message_id: Option<String>,
}

fn light_sql() -> String {
    format!(
        "SELECT i.id, COALESCE(i.account, '') AS account,
           COALESCE(json_extract(i.meta, '$.thread_id'), json_extract(i.meta, '$.references[0]'),
                    json_extract(i.meta, '$.message_id'), i.id) AS thread,
           COALESCE(i.created_at, i.inserted_at) AS at,
           COALESCE(s.seen, 1) AS seen, COALESCE(s.flagged, 0) AS flagged,
           COALESCE(s.place, 'inbox') AS place,
           json_extract(i.meta, '$.sent') IS NOT NULL AS sent,
           CASE WHEN {FROM_PEOPLE} THEN 'people'
                WHEN json_extract(i.meta, '$.list_id') IS NOT NULL THEN 'news' ELSE 'notices' END AS category,
           ?1 IS NULL OR i.title LIKE ?1 ESCAPE '\\' OR i.body LIKE ?1 ESCAPE '\\'
             OR json_extract(i.meta, '$.from') LIKE ?1 ESCAPE '\\'
             OR json_extract(i.meta, '$.to') LIKE ?1 ESCAPE '\\' AS hit
         FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
         WHERE i.kind = 'mail' AND i.invalid_at IS NULL AND (?2 IS NULL OR i.account = ?2)"
    )
}

fn lights(c: &Connection, q: Option<&str>, account: Option<&str>) -> AppResult<Vec<Light>> {
    let q = q.map(str::trim).filter(|q| !q.is_empty()).map(like_pattern);
    all(c, &light_sql(), params![q, account], |r| {
        Ok(Light {
            id: r.get("id")?,
            account: r.get("account")?,
            thread: r.get("thread")?,
            at: r.time("at")?,
            seen: r.get("seen")?,
            flagged: r.get("flagged")?,
            place: Place::parse(&r.get::<_, String>("place")?),
            category: match r.get::<_, String>("category")?.as_str() {
                "people" => Category::People,
                "news" => Category::News,
                _ => Category::Notices,
            },
            sent: r.get("sent")?,
            hit: r.get::<_, Option<bool>>("hit")?.unwrap_or(false),
        })
    })
}

impl Light {
    fn unread(&self) -> bool {
        !self.seen && !self.sent && self.place != Place::Trash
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
    }
    by
}

/// 스레드의 나눔: 받은편지함에 있는 가장 최근 메일을 따른다.
fn category_of(t: &[Light]) -> Category {
    let received = || t.iter().rev().filter(|m| !m.sent);
    received()
        .find(|m| m.place == Place::Inbox)
        .or_else(|| received().next())
        .map_or(Category::People, |m| m.category)
}

fn in_box(t: &[Light], b: MailBox) -> bool {
    match b {
        MailBox::Inbox => t.iter().any(|m| !m.sent && m.place == Place::Inbox),
        MailBox::Starred => t.iter().any(|m| m.flagged && m.place != Place::Trash),
        MailBox::All => t.iter().any(|m| m.place != Place::Trash),
        MailBox::Trash => t.iter().any(|m| m.place == Place::Trash),
    }
}

fn wanted(t: &[Light], q: &ThreadQuery) -> bool {
    in_box(t, q.mailbox)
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
    COALESCE(s.flagged, 0) AS flagged, COALESCE(s.place, 'inbox') AS place";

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
            files: list(&meta, "files").into_iter().filter_map(text).collect(),
            automated: meta["automated"].as_bool().unwrap_or(false),
            sent: meta["sent"].as_bool().unwrap_or(false),
            seen: r.get("seen")?,
            flagged: r.get("flagged")?,
            place: Place::parse(&r.get::<_, String>("place")?),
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

fn row(t: &[Light], mails: &HashMap<String, Mail>, trash: bool) -> Option<Thread> {
    // 휴지통이 아니면 버린 메일은 스레드에서 뺀다.
    let shown: Vec<&Light> = t
        .iter()
        .filter(|m| (m.place == Place::Trash) == trash)
        .collect();
    let full: Vec<&Mail> = shown.iter().filter_map(|m| mails.get(&m.id)).collect();
    let last = full.last()?;
    let mut files: Vec<String> = Vec::new();
    for f in full.iter().flat_map(|m| &m.files) {
        if !files.contains(f) {
            files.push(f.clone());
        }
    }
    let place = [Place::Inbox, Place::Archive, Place::Trash]
        .into_iter()
        .find(|p| full.iter().any(|m| !m.sent && m.place == *p))
        .unwrap_or(Place::Gone);
    Some(Thread {
        id: last.id.clone(),
        ids: full.iter().map(|m| m.id.clone()).collect(),
        account: last.account.clone(),
        title: full.iter().find_map(|m| m.title.clone()),
        snippet: last
            .body
            .as_deref()
            .map(|b| clip_line(b, SNIPPET_MAX))
            .filter(|s| !s.is_empty()),
        at: last.at,
        people: people(&full),
        files,
        last: shown
            .iter()
            .rev()
            .find(|m| !m.sent)
            .map_or(&last.id, |m| &m.id)
            .clone(),
        unread: shown
            .iter()
            .filter(|m| m.unread())
            .map(|m| m.id.clone())
            .collect(),
        flagged: shown.iter().any(|m| m.flagged),
        place,
        category: category_of(t),
    })
}

/// 최근 순 스레드와, 더 있는지.
pub async fn threads(store: &Store, q: ThreadQuery) -> AppResult<(Vec<Thread>, bool)> {
    store
        .read(move |c| {
            let all = group(lights(c, q.q.as_deref(), q.account.as_deref())?);
            let trash = q.mailbox == MailBox::Trash;
            let last = |t: &[Light]| {
                let of = |m: &&Light| (m.place == Place::Trash) == trash;
                t.iter().filter(of).map(|m| m.at).max()
            };
            let mut hits: Vec<Vec<Light>> = all.into_values().filter(|t| wanted(t, &q)).collect();
            hits.sort_by(|a, b| (last(b), &b[0].id).cmp(&(last(a), &a[0].id)));
            let more = hits.len() > q.limit;
            let hits: Vec<Vec<Light>> = hits.into_iter().take(q.limit).collect();
            let ids: Vec<String> = hits.iter().flatten().map(|m| m.id.clone()).collect();
            let mails = mails_in(c, &ids)?;
            let rows = hits.iter().filter_map(|t| row(t, &mails, trash)).collect();
            Ok((rows, more))
        })
        .await
}

/// 받은편지함의 안 읽은 스레드 수.
pub async fn unread(store: &Store) -> AppResult<Vec<Unread>> {
    store
        .read(|c| {
            let mut n: BTreeMap<(String, Category), usize> = BTreeMap::new();
            for t in group(lights(c, None, None)?).into_values() {
                if in_box(&t, MailBox::Inbox) && t.iter().any(Light::unread) {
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
            let all = group(lights(c, None, account.as_deref())?);
            let t = all.into_values().find(|t| t.iter().any(|m| m.id == id));
            let t = t.ok_or_else(|| AppError::not_found(format!("mail {id}")))?;
            let ids: Vec<String> = t.iter().map(|m| m.id.clone()).collect();
            let mut mails = mails_in(c, &ids)?;
            Ok(ids.iter().filter_map(|i| mails.remove(i)).collect())
        })
        .await
}

/// 서버의 Message-ID 와 번호. 수집할 때 `meta` 의 글은 비밀값이 가려질 수 있어 IMAP 메일은 `source_id` 를 쓴다.
/// Message-ID 가 없는 메일의 `source_id` 는 `호스트/계정/UIDVALIDITY/UID` 다.
fn on_server(r: &Row<'_>) -> rusqlite::Result<(Option<String>, Option<Uids>)> {
    let message_id: Option<String> = r.get("message_id")?;
    let source_id: String = r.get("source_id")?;
    let mut uids: Vec<u32> = r
        .get::<_, Option<String>>("uids")?
        .and_then(|u| serde_json::from_str(&u).ok())
        .unwrap_or_default();
    uids.sort_unstable();
    let held = r
        .get::<_, Option<u32>>("uid_validity")?
        .filter(|_| !uids.is_empty())
        .map(|v| (v, uids));
    if r.get::<_, String>("source")? != "imap" {
        return Ok((message_id, held));
    }
    if message_id.is_some() {
        return Ok((Some(source_id), held));
    }
    let mut tail = source_id.rsplit('/').map(|p| p.parse::<u32>().ok());
    let named = match (tail.next(), tail.next()) {
        (Some(Some(u)), Some(Some(v))) => Some((v, vec![u])),
        _ => None,
    };
    Ok((None, held.or(named)))
}

/// 다른 계정이 매긴 번호는 빼고 읽는다.
const SERVER_COLS: &str =
    "i.source, i.source_id, json_extract(i.meta, '$.message_id') AS message_id,
    CASE WHEN s.account = i.account THEN s.uids END AS uids, s.uid_validity";

pub async fn held(store: &Store, ids: &[String]) -> AppResult<Vec<Held>> {
    let ids = ids.to_vec();
    store
        .read(move |c| {
            let sql = format!(
                "SELECT i.id, COALESCE(i.account, '') AS account, {SERVER_COLS},
                   json_extract(i.meta, '$.sent') IS NOT NULL AS sent, COALESCE(s.place, 'inbox') AS place
                 FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
                 WHERE i.kind = 'mail' AND i.invalid_at IS NULL AND i.id IN (SELECT value FROM json_each(?1))"
            );
            all(c, &sql, params![Json(&ids)], |r| {
                let (message_id, uids) = on_server(r)?;
                Ok(Held {
                    id: r.get("id")?,
                    source: r.get("source")?,
                    account: r.get("account")?,
                    uids,
                    message_id,
                    place: Place::parse(&r.get::<_, String>("place")?),
                    sent: r.get("sent")?,
                })
            })
        })
        .await
}

/// 바꿀 것만 채운다.
#[derive(Debug, Clone, Default)]
pub struct Set {
    pub seen: Option<bool>,
    pub flagged: Option<bool>,
    /// 옮긴 곳과 거기서 받은 번호. 번호를 모르면 다음에는 Message-ID 로 찾는다.
    pub place: Option<(Place, Option<Uids>)>,
}

pub async fn set(store: &Store, changes: Vec<(String, Set)>) -> AppResult<()> {
    store
        .write(move |tx| {
            for (id, s) in &changes {
                let place = s.place.as_ref().map(|(p, _)| p.as_str());
                let uids = s.place.as_ref().and_then(|(_, u)| u.as_ref());
                exec(
                    tx,
                    "INSERT INTO mail_state (item_id, account, uid_validity, uids, seen, flagged, place, updated_at)
                       VALUES (?1, (SELECT account FROM items WHERE id = ?1), ?5, ?6,
                               COALESCE(?2, 1), COALESCE(?3, 0), COALESCE(?4, 'inbox'), ?7)
                     ON CONFLICT (item_id) DO UPDATE SET
                       seen = COALESCE(?2, seen), flagged = COALESCE(?3, flagged), place = COALESCE(?4, place),
                       account = CASE WHEN ?4 IS NULL THEN account ELSE excluded.account END,
                       uid_validity = CASE WHEN ?4 IS NULL THEN uid_validity ELSE ?5 END,
                       uids = CASE WHEN ?4 IS NULL THEN uids ELSE ?6 END,
                       updated_at = ?7",
                    params![
                        id,
                        s.seen,
                        s.flagged,
                        place,
                        uids.map(|(v, _)| v),
                        Json(uids.map_or(&[][..], |(_, u)| u)),
                        Ms::now()
                    ],
                )?;
            }
            Ok(())
        })
        .await
}

/// 수집할 때 표시를 함께 받는 연결(Gmail · Outlook)의 읽음 · 별표. 지난번에 받은 값과 달라진 것만 따른다.
pub async fn start(store: &Store, id: &str, seen: bool, flagged: bool) -> AppResult<()> {
    let id = id.to_string();
    store
        .write(move |tx| {
            exec(
                tx,
                "INSERT INTO mail_state (item_id, seen, flagged, server_seen, server_flagged, updated_at)
                   VALUES (?1, ?2, ?3, ?2, ?3, ?4)
                 ON CONFLICT (item_id) DO UPDATE SET
                   seen = CASE WHEN server_seen IS ?2 THEN seen ELSE ?2 END,
                   flagged = CASE WHEN server_flagged IS ?3 THEN flagged ELSE ?3 END,
                   server_seen = ?2, server_flagged = ?3, updated_at = ?4
                 WHERE server_seen IS NOT ?2 OR server_flagged IS NOT ?3",
                params![id, seen, flagged, Ms::now()],
            )?;
            Ok(())
        })
        .await
}

/// 받은편지함의 그 번호가 이미 가진 메일인지. 되돌려 새 번호를 받은 메일을 새 메일로 세지 않게 한다.
pub async fn has_number(
    store: &Store,
    account: &str,
    uid_validity: u32,
    uid: u32,
) -> AppResult<bool> {
    let account = account.to_string();
    store
        .read(move |c| {
            scalar(
                c,
                "SELECT EXISTS (
                   SELECT 1 FROM mail_state s JOIN items i ON i.id = s.item_id, json_each(s.uids) u
                   WHERE s.account = ?1 AND s.uid_validity = ?2 AND s.place = 'inbox'
                     AND u.value = ?3 AND i.invalid_at IS NULL)",
                params![account, uid_validity, uid],
            )
        })
        .await
}

pub async fn known(store: &Store, account: &str) -> AppResult<Known> {
    let account = account.to_string();
    store
        .read(move |c| {
            let oldest: Option<Ms> = first(
                c,
                "SELECT MIN(COALESCE(created_at, inserted_at)) FROM items
                 WHERE kind = 'mail' AND account = ?1 AND invalid_at IS NULL AND json_extract(meta, '$.sent') IS NULL",
                [&account],
                |r| r.get(0),
            )?
            .flatten();
            let rows: Vec<(u32, u32)> = all(
                c,
                "SELECT s.uid_validity, u.value FROM mail_state s JOIN items i ON i.id = s.item_id, json_each(s.uids) u
                 WHERE i.account = ?1 AND s.account = ?1 AND i.invalid_at IS NULL AND s.place = 'inbox'
                   AND s.uid_validity IS NOT NULL ORDER BY s.updated_at DESC",
                [&account],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            // 표시를 맞춘 적 없는 메일이 더 앞쪽에 있으면(다른 컴퓨터에서 가져온 자료) 처음부터 다시 본다.
            let behind: bool = scalar(
                c,
                "SELECT EXISTS (
                   SELECT 1 FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
                   WHERE i.kind = 'mail' AND i.account = ?1 AND i.invalid_at IS NULL AND s.item_id IS NULL
                     AND json_extract(i.meta, '$.sent') IS NULL AND COALESCE(i.created_at, i.inserted_at) BETWEEN ?2 AND (
                       SELECT MIN(COALESCE(o.created_at, o.inserted_at)) FROM items o JOIN mail_state t ON t.item_id = o.id
                       WHERE o.kind = 'mail' AND o.account = ?1 AND t.account = ?1 AND t.place = 'inbox' AND t.uids <> '[]'))",
                params![account, Ms(Utc::now() - LOOK_BACK)],
            )?;
            let uid_validity = rows.first().map(|(v, _)| *v).filter(|_| !behind);
            let uids: HashSet<u32> = rows
                .iter()
                .filter(|(v, _)| Some(*v) == uid_validity)
                .map(|(_, u)| *u)
                .collect();
            Ok(Known {
                uid_validity,
                first_uid: uids.iter().min().copied().unwrap_or(0),
                uids,
                since: oldest.map(|o| (o.0 - DATE_SLACK).max(Utc::now() - LOOK_BACK)),
            })
        })
        .await
}

/// 받은편지함에 지금 있는 메일(`first_uid` 부터)에 맞춘다. 없어진 메일은 `gone`.
/// `started` 뒤에 고친 메일은 건드리지 않는다. 바뀐 메일 수를 돌려준다.
pub async fn apply(
    store: &Store,
    account: &str,
    uid_validity: u32,
    first_uid: u32,
    since: Option<DateTime<Utc>>,
    marks: Vec<Mark>,
    started: DateTime<Utc>,
) -> AppResult<usize> {
    struct Have {
        id: String,
        message_id: Option<String>,
        uids: Option<Uids>,
        state: Option<(bool, bool, Place)>,
        old: bool,
    }
    let account = account.to_string();
    store
        .write(move |tx| {
            let sql = format!(
                "SELECT i.id, {SERVER_COLS}, COALESCE(i.created_at, i.inserted_at) AS at,
                   s.seen, s.flagged, s.place
                 FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
                 WHERE i.kind = 'mail' AND i.account = ?1 AND i.invalid_at IS NULL
                   AND json_extract(i.meta, '$.sent') IS NULL
                   AND i.inserted_at <= ?2 AND (s.updated_at IS NULL OR s.updated_at <= ?2)"
            );
            let have = all(tx, &sql, params![account, Ms(started)], |r| {
                let (message_id, uids) = on_server(r)?;
                let state = match r.get::<_, Option<String>>("place")? {
                    Some(p) => Some((r.get("seen")?, r.get("flagged")?, Place::parse(&p))),
                    None => None,
                };
                Ok(Have {
                    id: r.get("id")?,
                    message_id,
                    // 다른 폴더의 번호는 받은편지함의 번호와 견줄 수 없다.
                    uids: uids.filter(|_| state.is_none_or(|(.., p)| p == Place::Inbox)),
                    state,
                    old: since.is_some_and(|s| r.time("at").is_ok_and(|at| at < s)),
                })
            })?;
            let by_uid: HashMap<u32, &Mark> = marks.iter().map(|m| (m.uid, m)).collect();
            let mut by_id: HashMap<&str, Vec<&Mark>> = HashMap::new();
            for m in &marks {
                if let Some(id) = m.message_id.as_deref() {
                    by_id.entry(id).or_default().push(m);
                }
            }
            let mut changed = 0;
            for h in have {
                let own = match h.uids {
                    Some((v, uids)) if v == uid_validity => uids,
                    _ => vec![],
                };
                let named = h.message_id.as_deref().and_then(|m| by_id.get(m));
                // 같은 메일이 두 통이면 모두 읽어야 읽은 것이고, 하나라도 별표가 있으면 별표다.
                let hits: BTreeMap<u32, &Mark> = own
                    .iter()
                    .filter_map(|u| by_uid.get(u))
                    .chain(named.into_iter().flatten())
                    .map(|m| (m.uid, *m))
                    .collect();
                let next = match h.state {
                    _ if !hits.is_empty() => (
                        hits.values().all(|m| m.seen),
                        hits.values().any(|m| m.flagged),
                        Place::Inbox,
                    ),
                    // 받은편지함에 있던 메일이 읽은 범위 안에서 사라졌다.
                    Some((seen, flagged, Place::Inbox))
                        if match own.is_empty() {
                            true => !h.old,
                            false => own.iter().all(|u| *u >= first_uid),
                        } =>
                    {
                        (seen, flagged, Place::Gone)
                    }
                    None if !h.old => (true, false, Place::Gone),
                    _ => continue,
                };
                let uids: Vec<u32> = hits.into_keys().collect();
                if h.state == Some(next) && uids == own {
                    continue;
                }
                changed += usize::from(h.state != Some(next));
                exec(
                    tx,
                    "INSERT INTO mail_state (item_id, account, uid_validity, uids, seen, flagged, place, updated_at)
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT (item_id) DO UPDATE SET account = ?2, uid_validity = ?3, uids = ?4, seen = ?5,
                       flagged = ?6, place = ?7, updated_at = ?8",
                    params![
                        h.id,
                        account,
                        (!uids.is_empty()).then_some(uid_validity),
                        Json(&uids),
                        next.0,
                        next.1,
                        next.2.as_str(),
                        Ms::now()
                    ],
                )?;
            }
            Ok(changed)
        })
        .await
}
