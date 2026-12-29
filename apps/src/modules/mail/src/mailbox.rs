//! 메일 서버의 메일을 읽고 고친다: 읽음 · 별표 · 라벨, 다른 폴더로 옮기기. 메일을 지우지는 않는다(휴지통으로 옮기기만 한다).
//! UID 는 `UIDVALIDITY` 와 Message-ID 가 모두 맞을 때만 믿고, 아니면 Message-ID 로 다시 찾는다.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_imap::Session;
use async_imap::imap_proto::rfc4315::UidSetMember;
use async_imap::imap_proto::{AttributeValue, MailboxDatum, Response, ResponseCode, Status};
use chrono::NaiveDate;
use tting_task_manager_base::{AppError, AppResult};

use crate::folders::{self, Folders, GMAIL, Place, encode, raw_name, user_labels};
use crate::{INBOX, Mail, Server, Stream, TIMEOUT, login, parse, received_at, unavailable};

/// 한 번에 묻는 UID 수. 명령 한 줄이 너무 길면 거절하는 서버가 있다.
const CHUNK: usize = 200;
/// 본문을 열 때 받는 원문의 크기 상한.
const SOURCE_MAX_BYTES: u32 = 30 * 1024 * 1024;
/// 폴더의 목록을 만들 때 메일마다 받는 원문의 앞부분. 머리와 미리 보기에 쓸 글이 들어갈 만큼이다.
const PEEK_BYTES: u32 = 32 * 1024;
/// 라벨은 없어도 목록을 보일 수 있다. 서버가 읽을 수 없는 답을 주면 오래 기다리지 않는다.
const LABELS_WAIT: Duration = Duration::from_secs(8);
/// 한 번에 Message-ID 로 찾는 메일 수.
const LOCATE_CHUNK: usize = 10;
/// 옮긴 메일을 찾으려고 뒤지는 폴더 수의 상한.
const LOCATE_FOLDERS: usize = 40;

pub(crate) type Imap = Session<Box<dyn Stream>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Seen(bool),
    Flagged(bool),
    Move(Place),
    /// 라벨을 붙이거나 뗀다(Gmail).
    Label(String, bool),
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
    /// 고쳤고, 메일은 있던 폴더에 그대로 있다.
    Stayed,
}

/// 서버에 있는 메일 하나의 표시.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flags {
    pub seen: bool,
    pub flagged: bool,
    /// 사용자가 만든 라벨(Gmail). 라벨이 없는 서버이거나 읽지 못했으면 `None`.
    pub labels: Option<Vec<String>>,
    /// 받은편지함에도 있다(Gmail).
    pub inbox: bool,
}

/// 받은편지함에 지금 있는 메일 하나의 표시.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub uid: u32,
    pub flags: Flags,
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

/// 폴더 하나에서 볼 메일을 고르는 조건.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub q: Option<String>,
    /// 켠 것끼리는 「또는」으로 거른다.
    pub unread: bool,
    pub starred: bool,
    pub limit: usize,
    /// 원문의 앞부분을 이미 받은 메일. `UIDVALIDITY` 가 같을 때만 쓴다.
    pub have: Option<(u32, HashSet<u32>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    pub uid_validity: u32,
    pub more: bool,
    /// 최근 것부터. 이미 받은 메일은 `None` 이다.
    pub mails: Vec<(u32, Flags, Option<Mail>)>,
}

/// 다른 앱이 옮긴 메일을 찾은 곳.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub place: Place,
    pub uids: Uids,
    pub flags: Flags,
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

pub(crate) async fn open(srv: &Server, user: &str, password: &str) -> AppResult<Imap> {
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

pub(crate) fn keep(srv: &Server, user: &str, password: &str, s: Imap) {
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
pub(crate) async fn run(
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

pub(crate) async fn has(s: &mut Imap, capability: &str) -> AppResult<bool> {
    let caps = s
        .capabilities()
        .await
        .map_err(|e| unavailable("capability", e))?;
    Ok(caps.has_str(capability))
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

/// 메일마다 읽음 · 별표.
async fn flags(s: &mut Imap, set: &str) -> AppResult<Vec<(u32, Flags)>> {
    fetch(s, set, "(UID FLAGS)", |attrs| {
        attrs.iter().find_map(|a| match a {
            AttributeValue::Flags(flags) => {
                let has = |f: &str| flags.iter().any(|x| x.eq_ignore_ascii_case(f));
                Some(Flags {
                    seen: has("\\Seen"),
                    flagged: has("\\Flagged"),
                    ..Default::default()
                })
            }
            _ => None,
        })
    })
    .await
}

/// Gmail 의 라벨. 읽을 수 없는 라벨이 섞여 있으면 연결이 어긋나므로 이 연결로는 더 묻지 않게 `false` 를 준다.
async fn labels(s: &mut Imap, uids: &[u32]) -> (HashMap<u32, (Vec<String>, bool)>, bool) {
    let mut out = HashMap::new();
    for set in sets(uids) {
        let got = fetch(s, &set, "(UID X-GM-LABELS)", |attrs| {
            attrs.iter().find_map(|a| match a {
                AttributeValue::GmailLabels(l) => Some(user_labels(l.iter().map(AsRef::as_ref))),
                _ => None,
            })
        });
        match tokio::time::timeout(LABELS_WAIT, got).await {
            Ok(Ok(l)) => out.extend(l),
            Ok(Err(e)) => {
                tracing::warn!("mail labels not read: {e}");
                return (out, false);
            }
            Err(_) => {
                tracing::warn!("mail labels not read in time");
                return (out, false);
            }
        }
    }
    (out, true)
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
        // `N:*` 은 N 보다 작은 마지막 메일도 준다.
        let got = flags(&mut s, &format!("{first}:*")).await?;
        let got = got.into_iter().filter(|(uid, _)| *uid >= first);
        mails.extend(got.map(|(uid, flags)| Mark {
            uid,
            flags,
            message_id: None,
        }));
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
    let mut fine = true;
    if !mails.is_empty() && has(&mut s, GMAIL).await? {
        let uids: Vec<u32> = mails.iter().map(|m| m.uid).collect();
        let (mut named, ok) = labels(&mut s, &uids).await;
        for m in &mut mails {
            m.flags.labels = named.remove(&m.uid).map(|(l, _)| l);
        }
        fine = ok;
    }
    if fine {
        keep(srv, user, password, s);
    }
    Ok(Marks {
        uid_validity,
        first_uid: first_uid.unwrap_or(1),
        mails,
    })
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
pub(crate) fn quoted(s: &str) -> Option<String> {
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

pub(crate) fn no_labels() -> AppError {
    AppError::invalid("this mail server has no labels")
        .with_key("server.error.mail_no_labels", Default::default())
}

/// `at` 에 있는 메일들을 고친다. 키마다 결과를 돌려준다.
pub(crate) async fn change(
    srv: &Server,
    user: &str,
    password: &str,
    at: &Place,
    keys: &[Key],
    change: Change,
) -> AppResult<Vec<Changed>> {
    let mut s = open(srv, user, password).await?;
    let label = matches!(change, Change::Label(..));
    let in_label = matches!(at, Place::Folder(_));
    let gmail = (label || in_label) && has(&mut s, GMAIL).await?;
    if label && !gmail {
        return Err(no_labels());
    }
    // Gmail 의 라벨 폴더에서 옮기면 그 라벨이 떨어진다. 받은편지함에 있는지도 라벨이니 그것만 바꾼다.
    let change = match change {
        Change::Move(to @ (Place::Inbox | Place::Archive)) if gmail => {
            Store::Labels("\\Inbox".into(), to == Place::Inbox)
        }
        Change::Move(to) => Store::Move(raw_name(&mut s, &to).await?),
        Change::Label(name, on) => {
            let raw = quoted(&encode(&name)).ok_or_else(|| unavailable("store", "label name"))?;
            Store::Labels(raw, on)
        }
        Change::Seen(on) => Store::Flag("\\Seen", on),
        Change::Flagged(on) => Store::Flag("\\Flagged", on),
    };
    // 보고 있는 라벨을 떼면 그 폴더에서 메일이 사라진다. 모두 든 곳에서 고쳐야 다시 붙일 수 있다.
    let from = match label && in_label {
        true => raw_name(&mut s, &Place::Archive).await?,
        false => raw_name(&mut s, at).await?,
    };
    let mbox = s
        .select(&from)
        .await
        .map_err(|e| unavailable("select", e))?;
    let found = find(&mut s, mbox.uid_validity.unwrap_or(0), keys).await?;
    let uids: BTreeSet<u32> = found.iter().flatten().copied().collect();
    let uids: Vec<u32> = uids.into_iter().collect();
    let sign = |on: bool| if on { '+' } else { '-' };
    let mut moved = HashMap::new();
    let mut stayed = true;
    match change {
        Store::Move(to) if uids.is_empty() || to == from => {}
        Store::Move(to) => {
            moved = shift(&mut s, &uids, &to).await?;
            stayed = false;
        }
        Store::Flag(flag, on) => {
            for set in sets(&uids) {
                store(&mut s, &set, &format!("{}FLAGS.SILENT ({flag})", sign(on))).await?;
            }
        }
        Store::Labels(raw, on) => {
            for set in sets(&uids) {
                store(&mut s, &set, &format!("{}X-GM-LABELS ({raw})", sign(on))).await?;
            }
        }
    }
    keep(srv, user, password, s);
    Ok(found
        .iter()
        .map(|uids| match uids.is_empty() {
            true => Changed::Missing,
            false if stayed => Changed::Stayed,
            false => Changed::Done(landed(uids, &moved)),
        })
        .collect())
}

/// 서버에 보낼 변경. 이름은 서버에서 쓰는 이름이다.
enum Store {
    Move(String),
    Flag(&'static str, bool),
    Labels(String, bool),
}

/// 찾는 글. 아스키가 아닌 글은 따옴표에 넣을 수 없어, 되는 서버에는 길이를 먼저 적어 보낸다(RFC 7888).
fn text_query(q: &str, literal: bool) -> Option<String> {
    if q.is_ascii() {
        return quoted(q).map(|q| format!("TEXT {q}"));
    }
    let q: String = q.chars().filter(|c| !c.is_control()).collect();
    Some(match literal {
        true => format!("CHARSET UTF-8 TEXT {{{}+}}\r\n{q}", q.len()),
        false => format!("CHARSET UTF-8 TEXT {}", quoted(&q)?),
    })
}

/// 폴더 하나의 메일을 최근 것부터 `limit` 통까지.
pub(crate) async fn list(
    srv: &Server,
    user: &str,
    password: &str,
    at: &Place,
    ask: &Ask,
) -> AppResult<Listing> {
    let mut s = open(srv, user, password).await?;
    let folder = raw_name(&mut s, at).await?;
    let mbox = s
        .examine(&folder)
        .await
        .map_err(|e| unavailable("examine", e))?;
    let uid_validity = mbox.uid_validity.unwrap_or(0);
    let mut uids = Vec::new();
    if mbox.exists > 0 {
        let only = match (ask.unread, ask.starred) {
            (true, true) => "OR UNSEEN FLAGGED",
            (true, false) => "UNSEEN",
            (false, true) => "FLAGGED",
            (false, false) => "",
        };
        let literal = has(&mut s, "LITERAL+").await? || has(&mut s, "LITERAL-").await?;
        let q = ask.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
        let query = match q {
            None if only.is_empty() => "ALL".to_string(),
            None => only.to_string(),
            // `CHARSET` 은 맨 앞에만 올 수 있어 거르는 조건을 뒤에 붙인다.
            Some(q) => {
                let q = text_query(q, literal).ok_or_else(|| unavailable("search", "text"))?;
                format!("{q} {only}").trim_end().to_string()
            }
        };
        uids = search(&mut s, &query).await?;
    }
    uids.sort_unstable_by(|a, b| b.cmp(a));
    uids.dedup();
    let more = uids.len() > ask.limit;
    uids.truncate(ask.limit);
    let mut marks: HashMap<u32, Flags> = HashMap::new();
    let mut mails: HashMap<u32, Mail> = HashMap::new();
    for set in sets(&uids) {
        marks.extend(flags(&mut s, &set).await?);
    }
    let have = ask.have.as_ref().filter(|(v, _)| *v == uid_validity);
    let new: Vec<u32> = uids
        .iter()
        .copied()
        .filter(|u| have.is_none_or(|(_, h)| !h.contains(u)))
        .collect();
    for set in new.chunks(50).flat_map(sets) {
        let items = format!("(UID INTERNALDATE BODY.PEEK[]<0.{PEEK_BYTES}>)");
        let got = fetch(&mut s, &set, &items, |attrs| {
            Some((section(attrs)?, received_at(attrs)))
        })
        .await?;
        mails.extend(got.iter().map(|(u, (raw, at))| (*u, parse(*u, raw, *at))));
    }
    let mut fine = true;
    if !uids.is_empty() && has(&mut s, GMAIL).await? {
        let (named, ok) = labels(&mut s, &uids).await;
        for (uid, (names, inbox)) in named {
            if let Some(f) = marks.get_mut(&uid) {
                (f.labels, f.inbox) = (Some(names), inbox);
            }
        }
        // 열어 둔 폴더의 라벨은 알려 주지 않는다.
        if let Place::Folder(name) = at {
            for f in marks.values_mut() {
                let l = f.labels.get_or_insert_default();
                if !l.contains(name) {
                    l.push(name.clone());
                }
            }
        }
        fine = ok;
    }
    if fine {
        keep(srv, user, password, s);
    }
    let mails = uids
        .into_iter()
        .filter_map(|u| Some((u, marks.remove(&u)?, mails.remove(&u))))
        .collect();
    Ok(Listing {
        uid_validity,
        more,
        mails,
    })
}

/// Message-ID 들 가운데 하나라도 맞는 메일을 찾는 조건: `OR a OR b c`.
fn any_of(ids: &[&str]) -> Option<String> {
    let each: Vec<String> = ids
        .iter()
        .filter_map(|i| quoted(&format!("<{i}>")))
        .map(|q| format!("HEADER Message-ID {q}"))
        .collect();
    let (last, rest) = each.split_last()?;
    let ors: String = rest.iter().map(|q| format!("OR {q} ")).collect();
    Some(ors + last)
}

/// 다른 앱이 옮긴 메일을 Message-ID 로 찾는다: 휴지통 · 스팸함 · 사용자가 만든 폴더 · 보관함.
/// Gmail 의 보관함에는 받은 메일이 모두 들어 있어 마지막에 본다.
pub(crate) async fn locate(
    srv: &Server,
    user: &str,
    password: &str,
    ids: &[String],
) -> AppResult<Vec<Option<Located>>> {
    let mut out: Vec<Option<Located>> = vec![None; ids.len()];
    let mut s = open(srv, user, password).await?;
    let gmail = has(&mut s, GMAIL).await?;
    let mut fine = true;
    let all = folders::listed(&mut s).await?;
    let own = folders::mine(&all).into_iter();
    let own = own
        .filter(|_| !gmail)
        .map(|f| Place::Folder(f.name))
        .take(LOCATE_FOLDERS);
    let places = [Place::Trash, Place::Spam]
        .into_iter()
        .chain(own)
        .chain([Place::Archive]);
    for place in places {
        let Some(raw) = folders::pick(&place, &all) else {
            continue;
        };
        let left: Vec<usize> = (0..ids.len())
            .filter(|&i| out[i].is_none() && ids[i].is_ascii())
            .collect();
        if left.is_empty() {
            break;
        }
        let mbox = s.examine(&raw).await;
        let mbox = mbox.map_err(|e| unavailable("examine", e))?;
        if mbox.exists == 0 {
            continue;
        }
        let validity = mbox.uid_validity.unwrap_or(0);
        for some in left.chunks(LOCATE_CHUNK) {
            let names: Vec<&str> = some.iter().map(|&i| ids[i].as_str()).collect();
            let Some(query) = any_of(&names) else {
                continue;
            };
            let found = search(&mut s, &query).await?;
            if found.is_empty() {
                continue;
            }
            let named = message_ids(&mut s, &found).await?;
            let mut marks: HashMap<u32, Flags> = HashMap::new();
            for set in sets(&found) {
                marks.extend(flags(&mut s, &set).await?);
            }
            // 라벨을 한 번 읽지 못한 연결로는 더 묻지 않는다.
            let (mut tags, ok) = match gmail && fine {
                true => labels(&mut s, &found).await,
                false => (HashMap::new(), fine),
            };
            fine = ok;
            for &i in some {
                let mut uids: Vec<u32> = named
                    .iter()
                    .filter(|(_, id)| id.as_deref() == Some(ids[i].as_str()))
                    .map(|(u, _)| *u)
                    .collect();
                uids.sort_unstable();
                // 같은 메일이 두 통이면 모두 읽어야 읽은 것이고, 하나라도 별표가 있으면 별표다.
                let hits: Vec<&Flags> = uids.iter().filter_map(|u| marks.get(u)).collect();
                if hits.is_empty() {
                    continue;
                }
                out[i] = Some(Located {
                    place: place.clone(),
                    flags: Flags {
                        seen: hits.iter().all(|f| f.seen),
                        flagged: hits.iter().any(|f| f.flagged),
                        labels: uids.iter().find_map(|u| Some(tags.remove(u)?.0)),
                        inbox: false,
                    },
                    uids: (validity, uids),
                });
            }
        }
    }
    if fine {
        keep(srv, user, password, s);
    }
    Ok(out)
}

pub(crate) async fn folders(srv: &Server, user: &str, password: &str) -> AppResult<Folders> {
    let mut s = open(srv, user, password).await?;
    let got = folders::folders(&mut s).await?;
    keep(srv, user, password, s);
    Ok(got)
}

pub(crate) async fn create_folder(
    srv: &Server,
    user: &str,
    password: &str,
    title: &str,
) -> AppResult<String> {
    let mut s = open(srv, user, password).await?;
    let name = folders::create(&mut s, title).await?;
    keep(srv, user, password, s);
    Ok(name)
}

/// 메일 하나의 원문. 읽음 표시를 남기지 않는다. 없으면 `None`.
pub(crate) async fn source(
    srv: &Server,
    user: &str,
    password: &str,
    at: &Place,
    key: &Key,
) -> AppResult<Option<Vec<u8>>> {
    let mut s = open(srv, user, password).await?;
    let from = raw_name(&mut s, at).await?;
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

    #[test]
    fn quoted_text_stays_inside_the_command() {
        assert_eq!(quoted("<a+b@x>").as_deref(), Some("\"<a+b@x>\""));
        assert_eq!(quoted("a\"b\\c").as_deref(), Some(r#""a\"b\\c""#));
        for bad in ["a\r\nb@x", "a\nb", "a\0b"] {
            assert_eq!(quoted(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn searching_for_text_and_for_many_mails() {
        assert_eq!(text_query("a\"b", true).as_deref(), Some(r#"TEXT "a\"b""#));
        let ko = text_query("견적\r\nx", true).unwrap();
        assert_eq!(ko, "CHARSET UTF-8 TEXT {7+}\r\n견적x");
        let plain = text_query("견적", false).unwrap();
        assert_eq!(plain, "CHARSET UTF-8 TEXT \"견적\"");
        assert_eq!(
            any_of(&["a@x", "b@x", "c@x"]).as_deref(),
            Some(
                r#"OR HEADER Message-ID "<a@x>" OR HEADER Message-ID "<b@x>" HEADER Message-ID "<c@x>""#
            )
        );
        assert_eq!(any_of(&["a\nb@x"]), None);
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
