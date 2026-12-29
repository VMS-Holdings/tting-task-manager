//! 메일마다의 상태(`mail_state`)와 계정의 폴더(`mail_folders`): 서버에서 본 것과 앱에서 바꾼 것을 적는다.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::{Row, params};
use serde::Serialize;
use serde_json::Value;
use tting_task_manager_base::AppResult;
use tting_task_manager_db::{Json, Ms, RowExt, Store, all, exec, first, scalar};

use super::{Light, Place, group, lights, mails_in, newest_received};

/// 받은편지함의 표시를 처음 맞춰 볼 때 거슬러 올라가는 상한.
const LOOK_BACK: TimeDelta = TimeDelta::days(365);
/// 받은 시각과 메일에 적힌 시각이 다를 수 있어 넉넉히 잡는다.
const DATE_SLACK: TimeDelta = TimeDelta::days(2);
/// 보낸 메일 폴더에서 모은 메일의 `source_id` 앞머리. 나에게 보낸 메일은 받은 것과 Message-ID 가 같다.
pub const SENT_ID: &str = "sent:";

/// 폴더의 `UIDVALIDITY` 와 그 메일의 UID 들. 같은 메일이 한 폴더에 두 통 있을 수 있다.
pub type Uids = (u32, Vec<u32>);

/// 메일이 있는 자리. 번호를 모르면 Message-ID 로 찾는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct At {
    pub place: Place,
    /// `Place::Folder` 일 때 그 폴더의 이름
    pub folder: Option<String>,
    pub uids: Option<Uids>,
}

/// 메일 서버에서 그 메일을 찾을 단서와 지금 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub source: String,
    pub account: String,
    pub message_id: Option<String>,
    pub at: At,
    pub labels: Vec<String>,
    pub snoozed_until: Option<DateTime<Utc>>,
    /// 다른 폴더에서 찾아봤지만 없었다.
    pub sought: bool,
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
    /// 라벨이 없는 서버이거나 읽지 못했으면 `None`.
    pub labels: Option<Vec<String>>,
    pub message_id: Option<String>,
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
        let id = source_id.strip_prefix(SENT_ID).unwrap_or(&source_id);
        return Ok((Some(id.to_string()), held));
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
                   json_extract(i.meta, '$.sent') IS NOT NULL AS sent, COALESCE(s.place, 'inbox') AS place,
                   s.folder, COALESCE(s.labels, '[]') AS labels, s.snoozed_until, s.sought_at IS NOT NULL AS sought
                 FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
                 WHERE i.kind = 'mail' AND i.invalid_at IS NULL AND i.id IN (SELECT value FROM json_each(?1))"
            );
            all(c, &sql, params![Json(&ids)], |r| {
                let (message_id, uids) = on_server(r)?;
                Ok(Held {
                    id: r.get("id")?,
                    source: r.get("source")?,
                    account: r.get("account")?,
                    message_id,
                    at: At {
                        place: Place::parse(&r.get::<_, String>("place")?),
                        folder: r.get("folder")?,
                        uids,
                    },
                    labels: r.json("labels")?,
                    snoozed_until: r.time_opt("snoozed_until")?,
                    sought: r.get("sought")?,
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
    /// 옮긴 자리. 번호를 모르면 다음에는 Message-ID 로 찾는다.
    pub at: Option<At>,
    pub labels: Option<Vec<String>>,
    /// 다시 알릴 때. 안쪽이 `None` 이면 다시 알림을 끈다.
    pub snooze: Option<Option<DateTime<Utc>>>,
}

pub async fn set(store: &Store, changes: Vec<(String, Set)>) -> AppResult<()> {
    store
        .write(move |tx| {
            for (id, s) in &changes {
                let place = s.at.as_ref().map(|a| a.place.as_str());
                let folder = s.at.as_ref().and_then(|a| a.folder.as_deref());
                let uids = s.at.as_ref().and_then(|a| a.uids.as_ref());
                // 받은편지함을 떠나면 다시 알리지 않는다.
                let left = s.at.as_ref().is_some_and(|a| a.place != Place::Inbox);
                let snooze = s.snooze.or(left.then_some(None));
                exec(
                    tx,
                    "INSERT INTO mail_state (item_id, account, uid_validity, uids, seen, flagged, place, folder,
                                             labels, snoozed_until, updated_at)
                       VALUES (?1, (SELECT account FROM items WHERE id = ?1), ?5, ?6,
                               COALESCE(?2, 1), COALESCE(?3, 0), COALESCE(?4, 'inbox'), ?8, COALESCE(?9, '[]'), ?11, ?7)
                     ON CONFLICT (item_id) DO UPDATE SET
                       seen = COALESCE(?2, seen), flagged = COALESCE(?3, flagged), place = COALESCE(?4, place),
                       account = CASE WHEN ?4 IS NULL THEN account ELSE excluded.account END,
                       uid_validity = CASE WHEN ?4 IS NULL THEN uid_validity ELSE ?5 END,
                       uids = CASE WHEN ?4 IS NULL THEN uids ELSE ?6 END,
                       folder = CASE WHEN ?4 IS NULL THEN folder ELSE ?8 END,
                       sought_at = CASE WHEN ?4 IS NULL THEN sought_at END,
                       labels = COALESCE(?9, labels),
                       snoozed_until = CASE WHEN ?10 THEN ?11 ELSE snoozed_until END,
                       returned_at = CASE WHEN ?10 THEN NULL ELSE returned_at END,
                       updated_at = ?7",
                    params![
                        id,
                        s.seen,
                        s.flagged,
                        place,
                        uids.map(|(v, _)| v),
                        Json(uids.map_or(&[][..], |(_, u)| u)),
                        Ms::now(),
                        folder,
                        s.labels.as_ref().map(Json),
                        snooze.is_some(),
                        snooze.flatten().map(Ms),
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
    #[derive(PartialEq)]
    struct State {
        seen: bool,
        flagged: bool,
        place: Place,
        labels: Vec<String>,
    }
    struct Have {
        id: String,
        message_id: Option<String>,
        uids: Option<Uids>,
        state: Option<State>,
        old: bool,
    }
    let account = account.to_string();
    store
        .write(move |tx| {
            let sql = format!(
                "SELECT i.id, {SERVER_COLS}, COALESCE(i.created_at, i.inserted_at) AS at,
                   s.seen, s.flagged, s.place, s.labels
                 FROM items i LEFT JOIN mail_state s ON s.item_id = i.id
                 WHERE i.kind = 'mail' AND i.account = ?1 AND i.invalid_at IS NULL
                   AND json_extract(i.meta, '$.sent') IS NULL
                   AND i.inserted_at <= ?2 AND (s.updated_at IS NULL OR s.updated_at <= ?2)"
            );
            let have = all(tx, &sql, params![account, Ms(started)], |r| {
                let (message_id, uids) = on_server(r)?;
                let state = match r.get::<_, Option<String>>("place")? {
                    Some(p) => Some(State {
                        seen: r.get("seen")?,
                        flagged: r.get("flagged")?,
                        place: Place::parse(&p),
                        labels: r.json("labels")?,
                    }),
                    None => None,
                };
                Ok(Have {
                    id: r.get("id")?,
                    message_id,
                    // 다른 폴더의 번호는 받은편지함의 번호와 견줄 수 없다.
                    uids: uids.filter(|_| state.as_ref().is_none_or(|s| s.place == Place::Inbox)),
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
                let had = h.state.as_ref().map(|s| s.labels.clone());
                let next = match &h.state {
                    _ if !hits.is_empty() => State {
                        seen: hits.values().all(|m| m.seen),
                        flagged: hits.values().any(|m| m.flagged),
                        place: Place::Inbox,
                        labels: hits
                            .values()
                            .find_map(|m| m.labels.clone())
                            .or(had)
                            .unwrap_or_default(),
                    },
                    // 받은편지함에 있던 메일이 읽은 범위 안에서 사라졌다.
                    Some(s)
                        if s.place == Place::Inbox
                            && match own.is_empty() {
                                true => !h.old,
                                false => own.iter().all(|u| *u >= first_uid),
                            } =>
                    {
                        State {
                            place: Place::Gone,
                            labels: s.labels.clone(),
                            ..*s
                        }
                    }
                    None if !h.old => State {
                        seen: true,
                        flagged: false,
                        place: Place::Gone,
                        labels: vec![],
                    },
                    _ => continue,
                };
                let uids: Vec<u32> = hits.into_keys().collect();
                let same = h.state.as_ref() == Some(&next);
                if same && uids == own {
                    continue;
                }
                changed += usize::from(!same);
                exec(
                    tx,
                    "INSERT INTO mail_state (item_id, account, uid_validity, uids, seen, flagged, place, labels, updated_at)
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT (item_id) DO UPDATE SET account = ?2, uid_validity = ?3, uids = ?4, seen = ?5,
                       flagged = ?6, place = ?7, labels = ?8, folder = NULL, sought_at = NULL, updated_at = ?9",
                    params![
                        h.id,
                        account,
                        (!uids.is_empty()).then_some(uid_validity),
                        Json(&uids),
                        next.seen,
                        next.flagged,
                        next.place.as_str(),
                        Json(&next.labels),
                        Ms::now()
                    ],
                )?;
            }
            Ok(changed)
        })
        .await
}

/// 받은편지함에서 사라졌고 아직 찾아보지 않은 메일의 `(id, Message-ID)`, 최근 것부터.
pub async fn lost(store: &Store, account: &str, limit: usize) -> AppResult<Vec<(String, String)>> {
    let account = account.to_string();
    store
        .read(move |c| {
            let sql = format!(
                "SELECT i.id, {SERVER_COLS} FROM items i JOIN mail_state s ON s.item_id = i.id
                 WHERE i.kind = 'mail' AND i.account = ?1 AND i.invalid_at IS NULL AND s.place = 'gone'
                   AND s.sought_at IS NULL AND json_extract(i.meta, '$.message_id') IS NOT NULL
                 ORDER BY COALESCE(i.created_at, i.inserted_at) DESC LIMIT ?2"
            );
            let rows = all(c, &sql, params![account, limit as i64], |r| {
                Ok((r.get("id")?, on_server(r)?.0))
            })?;
            Ok(rows
                .into_iter()
                .filter_map(|(id, m)| Some((id, m?)))
                .collect())
        })
        .await
}

/// 찾아봤지만 없었다. 다시 찾지 않는다.
pub async fn sought(store: &Store, ids: Vec<String>) -> AppResult<()> {
    store
        .write(move |tx| {
            exec(
                tx,
                "UPDATE mail_state SET sought_at = ?2 WHERE place = 'gone' AND item_id IN (SELECT value FROM json_each(?1))",
                params![Json(ids), Ms::now()],
            )?;
            Ok(())
        })
        .await
}

/// 폴더의 목록에서 만난 메일 하나.
#[derive(Debug, Clone)]
pub struct Met {
    pub message_id: String,
    pub seen: bool,
    pub flagged: bool,
    pub labels: Option<Vec<String>>,
}

/// 이 계정에서 모아 둔 받은 메일의 `Message-ID → id`.
pub async fn stored(
    store: &Store,
    account: &str,
    message_ids: Vec<String>,
) -> AppResult<HashMap<String, String>> {
    if message_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let account = account.to_string();
    store
        .read(move |c| {
            let rows = all(
                c,
                "SELECT source_id, id FROM items
                 WHERE source = 'imap' AND source_id IN (SELECT value FROM json_each(?1))
                   AND kind = 'mail' AND account = ?2 AND invalid_at IS NULL
                 UNION
                 SELECT json_extract(meta, '$.message_id'), id FROM items
                 WHERE json_extract(meta, '$.message_id') IN (SELECT value FROM json_each(?1))
                   AND json_extract(meta, '$.message_id') IS NOT NULL AND json_extract(meta, '$.sent') IS NULL
                   AND kind = 'mail' AND account = ?2 AND invalid_at IS NULL",
                params![Json(message_ids), account],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Ok(rows.into_iter().collect())
        })
        .await
}

/// 폴더 `at` 의 목록에서 만난 메일들의 상태를 맞춘다. 어디 있는지 몰랐던 메일은 이 폴더에 있는 것으로 적는다.
/// `started` 뒤에 고친 메일은 건드리지 않는다.
pub async fn met(
    store: &Store,
    account: &str,
    at: (Place, Option<String>),
    found: Vec<Met>,
    started: DateTime<Utc>,
) -> AppResult<()> {
    let names = found.iter().map(|m| m.message_id.clone()).collect();
    let have = stored(store, account, names).await?;
    let known: Vec<(String, Met)> = found
        .into_iter()
        .filter_map(|m| Some((have.get(&m.message_id)?.clone(), m)))
        .collect();
    if known.is_empty() {
        return Ok(());
    }
    store
        .write(move |tx| {
            for (id, m) in &known {
                exec(
                    tx,
                    "UPDATE mail_state SET seen = ?2, flagged = ?3, labels = COALESCE(?4, labels),
                       place = CASE place WHEN 'gone' THEN ?5 ELSE place END,
                       folder = CASE place WHEN 'gone' THEN ?6 ELSE folder END
                     WHERE item_id = ?1 AND updated_at <= ?7",
                    params![
                        id,
                        m.seen,
                        m.flagged,
                        m.labels.as_ref().map(Json),
                        at.0.as_str(),
                        at.1,
                        Ms(started)
                    ],
                )?;
            }
            Ok(())
        })
        .await
}

/// 다시 알릴 때가 된 스레드 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Woken {
    /// 스레드에서 가장 최근에 받은 메일
    pub id: String,
    pub title: Option<String>,
    pub from: Option<String>,
}

/// 다시 알릴 때가 된 메일을 받은편지함 맨 위로 되돌린다. 그사이 새 답장이 와서 이미 돌아온 스레드는 알리지 않는다.
pub async fn wake(store: &Store, now: DateTime<Utc>) -> AppResult<Vec<Woken>> {
    let due: Vec<String> = store
        .read(move |c| {
            all(
                c,
                "SELECT item_id FROM mail_state WHERE snoozed_until <= ?1",
                [Ms(now)],
                |r| r.get(0),
            )
        })
        .await?;
    if due.is_empty() {
        return Ok(vec![]);
    }
    store
        .write(move |tx| {
            let threads = group(lights(tx, &Default::default())?).into_values();
            let back: Vec<Light> = threads
                .filter_map(|t| newest_received(&t).filter(|m| due.contains(&m.id)).cloned())
                .collect();
            let ids: Vec<String> = back.into_iter().map(|m| m.id).collect();
            exec(
                tx,
                "UPDATE mail_state SET snoozed_until = NULL,
                   returned_at = CASE WHEN item_id IN (SELECT value FROM json_each(?2)) THEN ?3 ELSE returned_at END
                 WHERE item_id IN (SELECT value FROM json_each(?1))",
                params![Json(&due), Json(&ids), Ms(now)],
            )?;
            let mut mails = mails_in(tx, &ids)?;
            Ok(ids
                .iter()
                .filter_map(|id| mails.remove(id))
                .map(|m| {
                    let text = |k: &str| Some(m.from.as_ref()?[k].as_str()?.to_string());
                    Woken {
                        from: text("name").or_else(|| text("email")),
                        id: m.id.clone(),
                        title: m.title.clone(),
                    }
                })
                .collect())
        })
        .await
}

/// 계정 하나의 폴더.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Folders {
    #[serde(skip)]
    pub account: String,
    /// 폴더가 라벨이다(Gmail).
    pub labels: bool,
    /// `[{name, title, depth}]`
    #[serde(rename = "folders")]
    pub items: Value,
}

/// 달라졌으면 `true`.
pub async fn set_folders(store: &Store, f: Folders) -> AppResult<bool> {
    store
        .write(move |tx| {
            let n = exec(
                tx,
                "INSERT INTO mail_folders (account, labels, items, updated_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (account) DO UPDATE SET labels = ?2, items = ?3, updated_at = ?4
                 WHERE labels <> ?2 OR items <> ?3",
                params![f.account, f.labels, Json(&f.items), Ms::now()],
            )?;
            Ok(n > 0)
        })
        .await
}

pub async fn folders(store: &Store) -> AppResult<Vec<Folders>> {
    store
        .read(|c| {
            all(
                c,
                "SELECT account, labels, items FROM mail_folders",
                [],
                |r| {
                    Ok(Folders {
                        account: r.get("account")?,
                        labels: r.get("labels")?,
                        items: r.json("items")?,
                    })
                },
            )
        })
        .await
}
