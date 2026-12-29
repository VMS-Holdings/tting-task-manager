//! 받은편지함을 고친다: 읽음 · 별표, 보관 · 휴지통으로 옮기기. 메일을 지우지는 않는다(휴지통으로 옮기기만 한다).
//! UID 는 `UIDVALIDITY` 와 Message-ID 가 모두 맞을 때만 믿고, 아니면 Message-ID 로 다시 찾는다.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_imap::Session;
use async_imap::imap_proto::rfc4315::UidSetMember;
use async_imap::imap_proto::{
    AttributeValue, MailboxDatum, NameAttribute, Response, ResponseCode, Status,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tting_task_manager_base::{AppError, AppResult};

use crate::{INBOX, Server, Stream, TIMEOUT, login, unavailable};

/// 한 번에 묻는 UID 수. 명령 한 줄이 너무 길면 거절하는 서버가 있다.
const CHUNK: usize = 200;
/// 본문을 열 때 받는 원문의 크기 상한.
const SOURCE_MAX_BYTES: u32 = 30 * 1024 * 1024;
/// 특수 폴더를 알려 주지 않는 서버의 폴더 이름.
const TRASH_NAMES: [&str; 5] = [
    "trash",
    "deleted messages",
    "deleted items",
    "[gmail]/trash",
    "inbox.trash",
];
const ARCHIVE_NAMES: [&str; 4] = ["archive", "archives", "[gmail]/all mail", "inbox.archive"];

pub(crate) type Imap = Session<Box<dyn Stream>>;

/// 메일이 있는 곳.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Inbox,
    Archive,
    Trash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Seen(bool),
    Flagged(bool),
    Move(Place),
}

/// 폴더의 `UIDVALIDITY` 와 그 메일의 UID 들. 같은 메일이 한 폴더에 두 통 있을 수 있다.
pub type Uids = (u32, Vec<u32>);

/// 고칠 메일 하나를 찾는 단서.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Key {
    /// 지금 있는 폴더의 번호
    pub uids: Option<Uids>,
    /// `<>` 없이
    pub message_id: Option<String>,
}

/// 메일 하나를 고친 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// 그 폴더에 없다.
    Missing,
    /// 고쳤다. 옮겼고 서버가 새 번호를 알려 주면 그 번호가 있다.
    Done(Option<Uids>),
}

/// 받은편지함에 지금 있는 메일 하나의 표시.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub uid: u32,
    pub seen: bool,
    pub flagged: bool,
    /// 처음 보는 UID 일 때만 받는다. `<>` 없이.
    pub message_id: Option<String>,
}

/// 받은편지함에 지금 있는 메일들(`first_uid` 부터).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    pub uid_validity: u32,
    pub first_uid: u32,
    pub mails: Vec<Mark>,
}

/// 이미 아는 것: `first_uid` 부터 읽고, `uids` 는 Message-ID 를 다시 받지 않는다.
/// `UIDVALIDITY` 가 다르면 아는 번호를 버리고 `since` 부터 읽는다.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub uid_validity: Option<u32>,
    pub first_uid: u32,
    pub uids: HashSet<u32>,
    pub since: Option<NaiveDate>,
}

fn sets(uids: &[u32]) -> impl Iterator<Item = String> + '_ {
    uids.chunks(CHUNK)
        .map(|c| c.iter().map(u32::to_string).collect::<Vec<_>>().join(","))
}

/// 로그인이 느린 서버가 많다. 메일을 잇달아 열고 옮길 때 다시 로그인하지 않게 잠깐 남겨 둔다.
const KEEP: Duration = Duration::from_secs(45);
type Login = (String, u16, String, String);
static IDLE: Mutex<Vec<(Login, Instant, Imap)>> = Mutex::new(Vec::new());

fn key(srv: &Server, user: &str, password: &str) -> Login {
    (srv.host.clone(), srv.port, user.into(), password.into())
}

async fn open(srv: &Server, user: &str, password: &str) -> AppResult<Imap> {
    let want = key(srv, user, password);
    let kept = {
        let mut idle = IDLE.lock().expect("idle imap sessions");
        idle.retain(|(_, at, _)| at.elapsed() < KEEP);
        let i = idle.iter().position(|(k, ..)| *k == want);
        i.map(|i| idle.swap_remove(i).2)
    };
    if let Some(mut s) = kept
        && matches!(tokio::time::timeout(TIMEOUT, s.noop()).await, Ok(Ok(())))
    {
        return Ok(s);
    }
    login(srv, user, password).await
}

fn keep(srv: &Server, user: &str, password: &str, s: Imap) {
    let mut idle = IDLE.lock().expect("idle imap sessions");
    idle.retain(|(_, at, _)| at.elapsed() < KEEP);
    idle.push((key(srv, user, password), Instant::now(), s));
    drop(idle);
    tokio::spawn(async {
        tokio::time::sleep(KEEP).await;
        let mut idle = IDLE.lock().expect("idle imap sessions");
        idle.retain(|(_, at, _)| at.elapsed() < KEEP);
    });
}

/// 명령 하나를 보내고 답을 모은다. async-imap 의 스트림은 서버가 거절해도(`NO` · `BAD`) 빈 답처럼 끝나므로
/// 마지막 줄을 여기서 확인한다. `f` 는 답을 하나씩 받는다.
async fn run(
    s: &mut Imap,
    what: &str,
    command: &str,
    mut f: impl FnMut(&Response<'_>) + Send,
) -> AppResult<()> {
    let tag = s
        .run_command(command)
        .await
        .map_err(|e| unavailable(what, e))?;
    loop {
        let r = tokio::time::timeout(TIMEOUT, s.read_response())
            .await
            .map_err(|_| unavailable(what, "timed out"))?
            .map_err(|e| unavailable(what, e))?
            .ok_or_else(|| unavailable(what, "connection lost"))?;
        f(r.parsed());
        if let Response::Done {
            tag: done,
            status,
            outcome,
        } = r.parsed()
            && *done == tag
        {
            return match status {
                Status::Ok => Ok(()),
                _ => Err(unavailable(
                    what,
                    outcome.information.as_deref().unwrap_or("refused"),
                )),
            };
        }
    }
}

pub(crate) async fn search(s: &mut Imap, query: &str) -> AppResult<Vec<u32>> {
    let mut out = Vec::new();
    run(s, "search", &format!("UID SEARCH {query}"), |r| {
        if let Response::MailboxData(MailboxDatum::Search(found)) = r {
            out.extend(found);
        }
    })
    .await?;
    Ok(out)
}

/// 메일마다 `(UID, 속성들)`. 서버가 스스로 보낸 것에는 UID 가 없을 수 있다.
pub(crate) async fn fetch<T: Send>(
    s: &mut Imap,
    set: &str,
    items: &str,
    mut f: impl FnMut(&[AttributeValue<'_>]) -> Option<T> + Send,
) -> AppResult<Vec<(u32, T)>> {
    let mut out = Vec::new();
    run(s, "fetch", &format!("UID FETCH {set} {items}"), |r| {
        let Response::Fetch(_, attrs) = r else { return };
        let uid = attrs.iter().find_map(|a| match a {
            AttributeValue::Uid(u) => Some(*u),
            _ => None,
        });
        out.extend(uid.zip(f(attrs)));
    })
    .await?;
    Ok(out)
}

pub(crate) fn section(attrs: &[AttributeValue<'_>]) -> Option<Vec<u8>> {
    attrs.iter().find_map(|a| match a {
        AttributeValue::BodySection { data, .. } => data.as_ref().map(|d| d.to_vec()),
        _ => None,
    })
}

/// 지금 있는 UID 와 그 Message-ID.
async fn message_ids(s: &mut Imap, uids: &[u32]) -> AppResult<HashMap<u32, Option<String>>> {
    let mut out = HashMap::new();
    for set in sets(uids) {
        let got = fetch(
            s,
            &set,
            "(UID BODY.PEEK[HEADER.FIELDS (MESSAGE-ID)])",
            section,
        )
        .await?;
        let id = |h: Vec<u8>| {
            mail_parser::MessageParser::default()
                .parse(&h)
                .and_then(|m| m.message_id().map(str::to_string))
        };
        out.extend(got.into_iter().map(|(u, h)| (u, id(h))));
    }
    Ok(out)
}

pub(crate) async fn marks(
    srv: &Server,
    user: &str,
    password: &str,
    known: &Known,
) -> AppResult<Marks> {
    let mut s = open(srv, user, password).await?;
    let mbox = s
        .examine(INBOX)
        .await
        .map_err(|e| unavailable("examine", e))?;
    let uid_validity = mbox.uid_validity.unwrap_or(0);
    let same = known.uid_validity == Some(uid_validity);
    let first_uid = match (same, known.since) {
        (true, _) => Some(known.first_uid.max(1)),
        (false, None) => Some(1),
        (false, Some(d)) => search(&mut s, &format!("SINCE {}", d.format("%d-%b-%Y")))
            .await?
            .into_iter()
            .min(),
    };
    let mut mails: Vec<Mark> = Vec::new();
    if let Some(first) = first_uid.filter(|_| mbox.exists > 0) {
        let got = fetch(&mut s, &format!("{first}:*"), "(UID FLAGS)", |attrs| {
            attrs.iter().find_map(|a| match a {
                AttributeValue::Flags(flags) => {
                    let has = |f: &str| flags.iter().any(|x| x.eq_ignore_ascii_case(f));
                    Some((has("\\Seen"), has("\\Flagged")))
                }
                _ => None,
            })
        })
        .await?;
        // `N:*` 은 N 보다 작은 마지막 메일도 준다.
        mails = got
            .into_iter()
            .filter(|(uid, _)| *uid >= first)
            .map(|(uid, (seen, flagged))| Mark {
                uid,
                seen,
                flagged,
                message_id: None,
            })
            .collect();
    }
    let new: Vec<u32> = mails
        .iter()
        .map(|m| m.uid)
        .filter(|u| !(same && known.uids.contains(u)))
        .collect();
    let mut ids = message_ids(&mut s, &new).await?;
    for m in &mut mails {
        m.message_id = ids.remove(&m.uid).flatten();
    }
    keep(srv, user, password, s);
    Ok(Marks {
        uid_validity,
        first_uid: first_uid.unwrap_or(1),
        mails,
    })
}

pub(crate) fn no_folder(place: Place) -> AppError {
    let (what, key) = match place {
        Place::Trash => ("trash", "server.error.mail_no_trash"),
        _ => ("archive", "server.error.mail_no_archive"),
    };
    AppError::invalid(format!("this mail server has no {what} folder"))
        .with_key(key, Default::default())
}

/// 특수 폴더 표시(RFC 6154)를 먼저 보고, 없으면 흔한 이름으로 찾는다. Gmail 의 보관은 「전체보관함」에만 두는 것이다.
fn pick_folder(place: Place, folders: &[(String, Vec<NameAttribute<'_>>)]) -> Option<String> {
    let (uses, names): (&[NameAttribute<'_>], &[&str]) = match place {
        Place::Inbox => return Some(INBOX.into()),
        Place::Archive => (
            &[NameAttribute::Archive, NameAttribute::All],
            &ARCHIVE_NAMES,
        ),
        Place::Trash => (&[NameAttribute::Trash], &TRASH_NAMES),
    };
    let marked = uses
        .iter()
        .find_map(|u| folders.iter().find(|(_, a)| a.contains(u)));
    let named = || {
        names
            .iter()
            .find_map(|n| folders.iter().find(|(f, _)| f.eq_ignore_ascii_case(n)))
    };
    marked.or_else(named).map(|(n, _)| n.clone())
}

async fn folder(s: &mut Imap, place: Place) -> AppResult<String> {
    if place == Place::Inbox {
        return Ok(INBOX.into());
    }
    let mut all: Vec<(String, Vec<NameAttribute<'static>>)> = Vec::new();
    run(s, "list", "LIST \"\" \"*\"", |r| {
        if let Response::MailboxData(MailboxDatum::List(d)) = r
            && !d.name_attributes.contains(&NameAttribute::NoSelect)
        {
            let uses = d.name_attributes.iter();
            let uses = uses.map(|u| u.clone().into_owned()).collect();
            all.push((d.name.to_string(), uses));
        }
    })
    .await?;
    pick_folder(place, &all).ok_or_else(|| no_folder(place))
}

/// 연 폴더에서 키마다 있는 UID. 가진 번호는 Message-ID 까지 같을 때만 쓰고, 아니면 Message-ID 로 다시 찾는다.
/// 머리말 찾기가 정확하지 않은 서버가 있어 찾은 것도 Message-ID 를 확인한다.
async fn find(s: &mut Imap, validity: u32, keys: &[Key]) -> AppResult<Vec<Vec<u32>>> {
    let held = |k: &Key| match &k.uids {
        Some((v, uids)) if *v == validity => uids.clone(),
        _ => vec![],
    };
    let asked: Vec<u32> = keys.iter().flat_map(held).collect();
    let mut ids = message_ids(s, &asked).await?;
    let same = |ids: &HashMap<u32, Option<String>>, uids: Vec<u32>, k: &Key| -> Vec<u32> {
        uids.into_iter()
            .filter(|u| ids.get(u) == Some(&k.message_id))
            .collect()
    };
    let mut out: Vec<Vec<u32>> = keys.iter().map(|k| same(&ids, held(k), k)).collect();
    for (k, hit) in keys.iter().zip(&mut out).filter(|(_, hit)| hit.is_empty()) {
        let Some(id) = k.message_id.as_deref().filter(|i| i.is_ascii()) else {
            continue;
        };
        let Some(id) = quoted(&format!("<{id}>")) else {
            continue;
        };
        let found = search(s, &format!("HEADER Message-ID {id}")).await?;
        ids.extend(message_ids(s, &found).await?);
        *hit = same(&ids, found, k);
    }
    Ok(out)
}

/// 명령에 넣는 따옴표 글(RFC 3501 `quoted`). 줄을 끊는 글자가 있으면 명령을 벗어날 수 있어 쓰지 않는다.
fn quoted(s: &str) -> Option<String> {
    (!s.chars().any(char::is_control))
        .then(|| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
}

async fn store(s: &mut Imap, set: &str, query: &str) -> AppResult<()> {
    run(s, "store", &format!("UID STORE {set} {query}"), |_| {}).await
}

/// `COPYUID` 의 번호 묶음을 편다. 서버가 터무니없이 긴 범위를 주어도 보낸 수보다 많이 펴지 않는다.
fn spread(set: &[UidSetMember]) -> Vec<u32> {
    set.iter()
        .flat_map(|m| match m {
            UidSetMember::UidRange(r) => {
                let (a, b) = (*r.start(), *r.end());
                a.min(b)..=a.max(b)
            }
            UidSetMember::Uid(u) => *u..=*u,
        })
        .take(CHUNK + 1)
        .collect()
}

/// 옮긴 메일들의 `옛 UID → (새 UIDVALIDITY, 새 UID)`. 서버가 알려 주지 않으면(UIDPLUS 없음) 비어 있다.
async fn shift(s: &mut Imap, uids: &[u32], to: &str) -> AppResult<HashMap<u32, (u32, u32)>> {
    let caps = s
        .capabilities()
        .await
        .map_err(|e| unavailable("capability", e))?;
    let (mv, uidplus) = (caps.has_str("MOVE"), caps.has_str("UIDPLUS"));
    if !mv && !uidplus {
        // 여기서 EXPUNGE 를 쓰면 다른 앱이 지우려고 표시해 둔 메일까지 사라진다.
        return Err(AppError::invalid("this mail server cannot move mail")
            .with_key("server.error.mail_cannot_move", Default::default()));
    }
    let to = quoted(to).ok_or_else(|| unavailable("move", "folder name"))?;
    let mut moved = HashMap::new();
    for set in sets(uids) {
        let (what, verb) = if mv {
            ("move", "MOVE")
        } else {
            ("copy", "COPY")
        };
        run(s, what, &format!("UID {verb} {set} {to}"), |r| {
            let (Response::Done { outcome, .. } | Response::Data { outcome, .. }) = r else {
                return;
            };
            if let Some(ResponseCode::CopyUid(validity, from, new)) = &outcome.code {
                let (from, new) = (spread(from), spread(new));
                if from.len() == new.len() {
                    let new = new.into_iter().map(|u| (*validity, u));
                    moved.extend(from.into_iter().zip(new));
                }
            }
        })
        .await?;
        if !mv {
            store(s, &set, "+FLAGS.SILENT (\\Deleted)").await?;
            run(s, "expunge", &format!("UID EXPUNGE {set}"), |_| {}).await?;
        }
    }
    Ok(moved)
}

/// 메일 하나가 옮겨 간 새 번호. 하나라도 모르면 없는 것으로 본다(다음에는 Message-ID 로 찾는다).
fn landed(uids: &[u32], moved: &HashMap<u32, (u32, u32)>) -> Option<Uids> {
    let new: Vec<(u32, u32)> = uids
        .iter()
        .map(|u| moved.get(u).copied())
        .collect::<Option<_>>()?;
    let validity = new.first()?.0;
    Some((validity, new.into_iter().map(|(_, u)| u).collect()))
}

/// `at` 에 있는 메일들을 고친다. 키마다 결과를 돌려준다.
pub(crate) async fn change(
    srv: &Server,
    user: &str,
    password: &str,
    at: Place,
    keys: &[Key],
    change: Change,
) -> AppResult<Vec<Changed>> {
    let mut s = open(srv, user, password).await?;
    let to = match change {
        Change::Move(p) => Some(folder(&mut s, p).await?),
        _ => None,
    };
    let from = folder(&mut s, at).await?;
    let mbox = s
        .select(&from)
        .await
        .map_err(|e| unavailable("select", e))?;
    let found = find(&mut s, mbox.uid_validity.unwrap_or(0), keys).await?;
    let uids: BTreeSet<u32> = found.iter().flatten().copied().collect();
    let uids: Vec<u32> = uids.into_iter().collect();
    let sign = |on: bool| if on { '+' } else { '-' };
    let mut moved = HashMap::new();
    match (change, to) {
        (_, Some(to)) if uids.is_empty() || to == from => {}
        (_, Some(to)) => moved = shift(&mut s, &uids, &to).await?,
        (Change::Seen(on), _) => {
            for set in sets(&uids) {
                store(&mut s, &set, &format!("{}FLAGS.SILENT (\\Seen)", sign(on))).await?;
            }
        }
        (Change::Flagged(on), _) => {
            for set in sets(&uids) {
                let q = format!("{}FLAGS.SILENT (\\Flagged)", sign(on));
                store(&mut s, &set, &q).await?;
            }
        }
        (Change::Move(_), None) => {}
    }
    keep(srv, user, password, s);
    Ok(found
        .iter()
        .map(|uids| match uids.is_empty() {
            true => Changed::Missing,
            false => Changed::Done(landed(uids, &moved)),
        })
        .collect())
}

/// 메일 하나의 원문. 읽음 표시를 남기지 않는다. 없으면 `None`.
pub(crate) async fn source(
    srv: &Server,
    user: &str,
    password: &str,
    at: Place,
    key: &Key,
) -> AppResult<Option<Vec<u8>>> {
    let mut s = open(srv, user, password).await?;
    let from = folder(&mut s, at).await?;
    let mbox = s
        .examine(&from)
        .await
        .map_err(|e| unavailable("examine", e))?;
    let keys = std::slice::from_ref(key);
    let found = find(&mut s, mbox.uid_validity.unwrap_or(0), keys).await?;
    let Some(uid) = found.iter().flatten().next().map(u32::to_string) else {
        keep(srv, user, password, s);
        return Ok(None);
    };
    let sizes = fetch(&mut s, &uid, "(UID RFC822.SIZE)", |attrs| {
        attrs.iter().find_map(|a| match a {
            AttributeValue::Rfc822Size(n) => Some(*n),
            _ => None,
        })
    })
    .await?;
    if sizes.iter().any(|(_, n)| *n > SOURCE_MAX_BYTES) {
        keep(srv, user, password, s);
        let mb = SOURCE_MAX_BYTES / 1024 / 1024;
        return Err(AppError::invalid(format!("mail is over {mb} MB")).keyed(
            "server.error.mail_source_too_big",
            "mb",
            mb,
        ));
    }
    let raw = fetch(&mut s, &uid, "(UID BODY.PEEK[])", section).await?;
    keep(srv, user, password, s);
    Ok(raw.into_iter().next().map(|(_, r)| r))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, a: &[NameAttribute<'static>]) -> (String, Vec<NameAttribute<'static>>) {
        (name.into(), a.to_vec())
    }

    #[test]
    fn folders_by_use_then_name() {
        let gmail = [
            f("INBOX", &[]),
            f("[Gmail]/&yATMtLz0rQDVaA-", &[NameAttribute::All]),
            f("[Gmail]/&1zTJwNG1-", &[NameAttribute::Trash]),
        ];
        assert_eq!(
            pick_folder(Place::Archive, &gmail).as_deref(),
            Some("[Gmail]/&yATMtLz0rQDVaA-")
        );
        assert_eq!(
            pick_folder(Place::Trash, &gmail).as_deref(),
            Some("[Gmail]/&1zTJwNG1-")
        );
        let plain = [f("INBOX", &[]), f("Deleted Messages", &[])];
        assert_eq!(
            pick_folder(Place::Trash, &plain).as_deref(),
            Some("Deleted Messages")
        );
        assert_eq!(pick_folder(Place::Archive, &plain), None);
        assert_eq!(
            no_folder(Place::Archive).key(),
            Some("server.error.mail_no_archive")
        );
    }

    #[test]
    fn quoted_text_stays_inside_the_command() {
        assert_eq!(quoted("<a+b@x>").as_deref(), Some("\"<a+b@x>\""));
        assert_eq!(quoted("a\"b\\c").as_deref(), Some(r#""a\"b\\c""#));
        for bad in ["a\r\nb@x", "a\nb", "a\0b"] {
            assert_eq!(quoted(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn new_numbers_follow_the_old_ones() {
        let range = |a, b| UidSetMember::UidRange(a..=b);
        let from = [UidSetMember::Uid(304), range(319, 320)];
        assert_eq!(spread(&from), [304, 319, 320]);
        assert_eq!(spread(&[range(1, u32::MAX)]).len(), CHUNK + 1);
        let moved = HashMap::from([(304, (7, 1)), (319, (7, 2))]);
        assert_eq!(landed(&[304, 319], &moved), Some((7, vec![1, 2])));
        assert_eq!(landed(&[304, 320], &moved), None);
    }

    #[test]
    fn long_lists_are_split() {
        let uids: Vec<u32> = (1..=450).collect();
        let sets: Vec<String> = sets(&uids).collect();
        assert_eq!(sets.len(), 3);
        assert!(sets[2].ends_with(",450"));
    }
}
