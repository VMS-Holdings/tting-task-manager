//! 메일함 화면: 스레드 읽기와, 읽음 · 별표 · 보관 · 휴지통. 바꾸면 메일 서버에도 바로 반영한다(IMAP).
//! 메일을 지우지는 않는다. 다른 메일 앱에서 바꾼 것은 수집할 때마다 맞춘다.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::Utc;
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tting_task_manager_accounts::{client, names};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_feed::Feeds;
use tting_task_manager_mail::{Change, Changed, Key, Known, Server};
use tting_task_manager_platform as platform;
use tting_task_manager_runtime::Ctx;
use tting_task_manager_secrets::SecretString;
use tting_task_manager_server_kit::{NoArgs, Rpc, require_screen};
use tting_task_manager_store::mails::{self, Held, Mail, Place, ThreadQuery};

use crate::env::{Account, CollectEnv, Report};
use crate::{gmail, imap, live_env, outlook, store_account};

const LIMIT_DEFAULT: usize = 60;
const LIMIT_MAX: usize = 10_000;
const IDS_MAX: usize = 500;
/// 방금 연 메일을 다시 받지 않는다.
const CACHE_BYTES: usize = 64 * 1024 * 1024;
const IMAGES_MAX: usize = 120;
const IMAGES_AT_ONCE: usize = 8;
const IMAGES_BYTES: usize = 40 * 1024 * 1024;

/// 메일을 모으는 연결.
fn is_mail(source: &str) -> bool {
    [imap::SOURCE, gmail::SOURCE, outlook::MAIL].contains(&source)
}

/// 보내는 계정(SMTP)과 같은 연결의 받는 계정. 없으면 그 계정 그대로.
pub(crate) fn of_sender<'a>(
    cfg: &'a tting_task_manager_config::Config,
    account: &'a str,
) -> &'a str {
    let receives = |k: &str| cfg.accounts.get(k).is_some_and(|a| is_mail(&a.source));
    if receives(account) {
        return account;
    }
    cfg.connection_of(account)
        .map(|(c, _)| cfg.accounts_of(c))
        .into_iter()
        .flatten()
        .map(String::as_str)
        .find(|k| receives(k))
        .unwrap_or(account)
}

/// IMAP 계정의 서버 · 아이디 · 비밀번호.
pub(crate) async fn login(
    env: &CollectEnv,
    acc: &Account,
) -> AppResult<(Server, String, SecretString)> {
    let password = env.tokens.secret(&acc.name).await?;
    let (Some(user), Some(server)) = (acc.extra_str("username"), acc.extra_str("server")) else {
        return Err(client::not_connected(&acc.name));
    };
    Ok((tting_task_manager_mail::server(&server)?, user, password))
}

/// 받은편지함의 읽음 · 별표 · 옮긴 메일을 맞춘다.
pub(crate) async fn sync(
    env: &CollectEnv,
    acc: &Account,
    (srv, user, password): &(Server, String, SecretString),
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
            seen: m.seen,
            flagged: m.flagged,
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

/// 메일 서버에서 그 자리. 다른 앱이 옮긴 메일은 어디 있는지 모른다.
fn on_server(p: Place) -> Option<tting_task_manager_mail::Place> {
    match p {
        Place::Inbox => Some(tting_task_manager_mail::Place::Inbox),
        Place::Archive => Some(tting_task_manager_mail::Place::Archive),
        Place::Trash => Some(tting_task_manager_mail::Place::Trash),
        Place::Gone => None,
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct MarkArgs {
    pub ids: Vec<String>,
    pub seen: Option<bool>,
    pub flagged: Option<bool>,
    pub place: Option<Place>,
}

fn cannot_move(cfg: &tting_task_manager_config::Config, account: &str) -> AppError {
    let name = names::of_account(cfg, account);
    AppError::invalid(format!("{name}: mail cannot be moved from here")).keyed(
        "server.error.mail_move_off",
        "account",
        name,
    )
}

fn moved_away() -> AppError {
    AppError::invalid("the mail is no longer where this app left it")
        .with_key("server.error.mail_moved_away", Default::default())
}

/// 옮긴 메일들이 있던 곳. 실행 취소는 이것만 되돌린다.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Was {
    pub place: Place,
    pub ids: Vec<String>,
}

/// 메일 서버를 먼저 고치고, 된 것만 앱에 적는다. 계정이 여럿이면 앞 계정에서 바꾼 것은 남는다.
/// 다른 앱이 옮겨 그 자리에 없는 메일은 `gone` 으로 적고 넘어간다. 옮긴 것이 하나도 없으면 오류다.
pub async fn mark(env: &CollectEnv, a: &MarkArgs) -> AppResult<Vec<Was>> {
    if a.ids.len() > IDS_MAX || a.place == Some(Place::Gone) {
        return Err(AppError::invalid("too many mails or an unknown place"));
    }
    let imap = |account: &str| {
        let acc = store_account(&env.config, account).ok();
        acc.filter(|x| x.source == imap::SOURCE)
    };
    let mut groups: BTreeMap<(String, Place), Vec<Held>> = BTreeMap::new();
    for h in mails::held(&env.store, &a.ids).await? {
        if !h.sent {
            groups
                .entry((h.account.clone(), h.place))
                .or_default()
                .push(h);
        }
    }
    let moves = |at: Place| a.place.filter(|to| *to != at);
    let asked = groups.keys().any(|(_, at)| moves(*at).is_some());
    // 앞 계정을 옮긴 뒤에 옮길 수 없는 계정을 만나지 않게 먼저 본다.
    let off = groups
        .keys()
        .find(|(account, at)| moves(*at).is_some() && imap(account).is_none());
    if let Some((account, _)) = off {
        return Err(cannot_move(&env.config, account));
    }
    let mut was: BTreeMap<Place, Vec<String>> = BTreeMap::new();
    for ((account, at), mut held) in groups {
        let acc = imap(&account);
        let mut now = at;
        let mut gone: BTreeSet<String> = BTreeSet::new();
        let mut landed: BTreeSet<String> = BTreeSet::new();
        if let (Some(to), Some(acc), Some(from)) = (moves(at), &acc, on_server(at)) {
            let c = Change::Move(on_server(to).unwrap_or(from));
            let done = change(env, acc, from, &held, c).await?;
            for (h, done) in held.iter_mut().zip(done) {
                match done {
                    Changed::Done(uids) => {
                        h.uids = uids;
                        landed.insert(h.id.clone());
                    }
                    Changed::Missing => {
                        gone.insert(h.id.clone());
                    }
                }
            }
            now = to;
        }
        // 옮겼으면 새 자리에서 표시한다.
        if let (Some(acc), Some(on)) = (&acc, on_server(now)) {
            for c in [a.seen.map(Change::Seen), a.flagged.map(Change::Flagged)]
                .into_iter()
                .flatten()
            {
                let left: Vec<Held> = held
                    .iter()
                    .filter(|h| !gone.contains(&h.id))
                    .cloned()
                    .collect();
                let done = change(env, acc, on, &left, c).await?;
                let missing = left
                    .iter()
                    .zip(done)
                    .filter(|(_, d)| *d == Changed::Missing);
                gone.extend(missing.map(|(h, _)| h.id.clone()));
            }
        }
        let set = held
            .into_iter()
            .map(|h| {
                let place = match (gone.contains(&h.id), landed.contains(&h.id)) {
                    (true, _) => Some((Place::Gone, None)),
                    (_, true) => Some((now, h.uids)),
                    _ => None,
                };
                let (seen, flagged) = (a.seen, a.flagged);
                let set = mails::Set {
                    seen,
                    flagged,
                    place,
                };
                (h.id, set)
            })
            .collect();
        mails::set(&env.store, set).await?;
        if !landed.is_empty() {
            was.entry(at).or_default().extend(landed);
        }
    }
    if asked && was.is_empty() {
        return Err(moved_away());
    }
    Ok(was
        .into_iter()
        .map(|(place, ids)| Was { place, ids })
        .collect())
}

async fn change(
    env: &CollectEnv,
    acc: &Account,
    at: tting_task_manager_mail::Place,
    held: &[Held],
    c: Change,
) -> AppResult<Vec<Changed>> {
    if held.is_empty() {
        return Ok(vec![]);
    }
    let (srv, user, password) = login(env, acc).await?;
    let keys: Vec<Key> = held.iter().map(key).collect();
    env.mailbox
        .change(&srv, &user, password.expose(), at, &keys, c)
        .await
}

fn key(h: &Held) -> Key {
    Key {
        uids: h.uids.clone(),
        message_id: h.message_id.clone(),
    }
}

type Raw = Arc<Vec<u8>>;
static CACHE: Mutex<VecDeque<(String, Raw)>> = Mutex::new(VecDeque::new());

fn cached(id: &str) -> Option<Raw> {
    let c = CACHE.lock().expect("mail source cache");
    c.iter().find(|(i, _)| i == id).map(|(_, r)| r.clone())
}

fn cache(id: &str, raw: Raw) {
    let mut c = CACHE.lock().expect("mail source cache");
    c.retain(|(i, _)| i != id);
    c.push_front((id.to_string(), raw));
    let mut sum = 0;
    c.retain(|(_, r)| {
        sum += r.len();
        sum <= CACHE_BYTES
    });
}

/// 메일 서버에 있는 원문. 원문을 받을 수 없는 연결이거나 서버에 없으면 `None`.
async fn source(env: &CollectEnv, id: &str) -> AppResult<Option<Raw>> {
    let held = mails::held(&env.store, std::slice::from_ref(&id.to_string())).await?;
    let Some(h) = held.first() else {
        return Err(AppError::not_found(format!("mail {id}")));
    };
    if let Some(raw) = cached(id) {
        return Ok(Some(raw));
    }
    let acc = store_account(&env.config, &h.account).ok();
    let Some(acc) = acc.filter(|x| x.source == imap::SOURCE && !h.sent) else {
        return Ok(None);
    };
    let Some(at) = on_server(h.place) else {
        return Ok(None);
    };
    let (srv, user, password) = login(env, &acc).await?;
    let raw = env
        .mailbox
        .source(&srv, &user, password.expose(), at, &key(h))
        .await?
        .map(Arc::new);
    if let Some(r) = &raw {
        cache(id, r.clone());
    }
    Ok(raw)
}

/// 메일을 모으는 연결 하나.
#[derive(Debug, Serialize)]
struct Connection {
    key: String,
    /// 연결 이름
    name: String,
    /// 받는 주소
    email: Option<String>,
    provider: Option<String>,
    /// 보관 · 휴지통을 쓸 수 있다.
    can_move: bool,
}

fn connections(cfg: &tting_task_manager_config::Config) -> Vec<Connection> {
    cfg.accounts
        .iter()
        .filter(|(_, a)| is_mail(&a.source))
        .map(|(key, a)| Connection {
            key: key.clone(),
            name: names::of_account(cfg, key),
            email: names::email_of(cfg, key),
            provider: cfg.connection_of(key).map(|(_, c)| c.provider.clone()),
            can_move: a.source == imap::SOURCE,
        })
        .collect()
}

/// 메일만 지금 모은다. 받지 못한 연결의 이름을 돌려준다.
async fn refresh(ctx: &Arc<Ctx>) -> AppResult<Vec<String>> {
    let cfg = ctx.config();
    let used: BTreeSet<String> = cfg
        .accounts
        .values()
        .filter(|a| is_mail(&a.source))
        .map(|a| a.source.clone())
        .collect();
    let mut failed = Vec::new();
    for source in used {
        let c = ctx.clone();
        // 화면이 먼저 끊어도 끝까지 모은다.
        let reps = tokio::spawn(async move { crate::run_once(&c, Some(&source)).await })
            .await
            .map_err(AppError::internal)??;
        let bad = reps.iter().filter(|r| r.status != "ok");
        failed.extend(bad.map(|r| names::of_account(&cfg, &r.account)));
    }
    Ok(failed)
}

#[derive(Deserialize)]
struct IdArgs {
    id: String,
}

#[derive(Deserialize)]
struct FileArgs {
    id: String,
    index: usize,
}

#[derive(Deserialize)]
struct ImagesArgs {
    urls: Vec<String>,
}

async fn file(c: &Arc<Ctx>, a: FileArgs) -> AppResult<(tting_task_manager_mail::Part, Vec<u8>)> {
    source(&live_env(c)?, &a.id)
        .await?
        .and_then(|r| tting_task_manager_mail::part(&r, a.index))
        .ok_or_else(|| AppError::not_found(format!("mail file {}", a.index)))
}

/// 본문의 그림을 앱이 대신 받는다. 화면은 바깥 주소를 바로 부르지 못한다(CSP). 못 받은 것은 뺀다.
async fn images(feeds: &Arc<dyn Feeds>, urls: Vec<String>) -> BTreeMap<String, String> {
    let left = Arc::new(AtomicUsize::new(IMAGES_BYTES));
    stream::iter(urls.into_iter().take(IMAGES_MAX))
        .map(|url| {
            let (feeds, left) = (feeds.clone(), left.clone());
            async move {
                let (kind, data) = feeds.image(&url).await.ok()?;
                let fits = |n: usize| n.checked_sub(data.len());
                left.try_update(Ordering::SeqCst, Ordering::SeqCst, fits)
                    .ok()?;
                Some((url, format!("data:{kind};base64,{}", STANDARD.encode(data))))
            }
        })
        .buffer_unordered(IMAGES_AT_ONCE)
        .filter_map(std::future::ready)
        .collect()
        .await
}

#[derive(Serialize)]
struct Opened {
    /// 원문을 받았다. 아니면 모아 둔 글만 있다.
    full: bool,
    #[serde(flatten)]
    body: tting_task_manager_mail::Full,
}

pub(crate) fn rpc(ctx: &Arc<Ctx>, r: &mut Rpc) {
    r.handle(ctx, "mail.boxes", |c: Arc<Ctx>, _: NoArgs| async move {
        let unread = mails::unread(c.memory_sqlite()?).await?;
        Ok(json!({"items": connections(&c.config()), "unread": unread}))
    });
    r.handle(ctx, "mail.threads", |c, mut a: ThreadQuery| async move {
        a.limit = match a.limit {
            0 => LIMIT_DEFAULT,
            n => n.min(LIMIT_MAX),
        };
        let full = a.limit == LIMIT_MAX;
        let (items, more) = mails::threads(c.memory_sqlite()?, a).await?;
        // 더 늘릴 수 없는데 더 있다고 하면 화면이 같은 목록을 끝없이 다시 부른다.
        Ok(json!({"items": items, "more": more && !full}))
    });
    r.handle(ctx, "mail.refresh", |c: Arc<Ctx>, _: NoArgs| async move {
        Ok(json!({"failed": refresh(&c).await?}))
    });
    r.handle(ctx, "mail.thread", |c, a: IdArgs| async move {
        let items: Vec<Mail> = mails::thread(c.memory_sqlite()?, &a.id).await?;
        Ok(json!({"items": items}))
    });
    r.handle(ctx, "mail.open", |c, a: IdArgs| async move {
        let raw = source(&live_env(&c)?, &a.id).await?;
        let body = raw.as_ref().map(|r| tting_task_manager_mail::full(r));
        Ok(Opened {
            full: body.is_some(),
            body: body.unwrap_or_default(),
        })
    });
    r.handle(ctx, "mail.file", |c, a: FileArgs| async move {
        let (part, data) = file(&c, a).await?;
        Ok(json!({"name": part.name, "mime": part.mime, "data": STANDARD.encode(data)}))
    });
    r.handle(ctx, "mail.save_file", |c, a: FileArgs| async move {
        require_screen()?;
        let (part, data) = file(&c, a).await?;
        let dir = platform::downloads_dir().unwrap_or_else(|| c.paths.data_dir().join("exports"));
        let to = tokio::task::spawn_blocking(move || {
            let to = platform::save_new(data.as_slice(), &dir, &platform::safe_name(&part.name))?;
            if let Err(e) = platform::mark_from_outside(&to) {
                tracing::warn!("mark a saved mail file: {e}");
            }
            std::io::Result::Ok(to)
        });
        let to = to
            .await
            .map_err(AppError::internal)?
            .map_err(AppError::internal)?;
        let name = to.file_name().map(|n| n.to_string_lossy().to_string());
        Ok(json!({"path": to, "name": name}))
    });
    r.handle(ctx, "mail.images", |c, a: ImagesArgs| async move {
        require_screen()?;
        let feeds = live_env(&c)?.feeds;
        Ok(json!({"items": images(&feeds, a.urls).await}))
    });
    r.handle(ctx, "mail.mark", |c, a: MarkArgs| async move {
        require_screen()?;
        let done = mark(&live_env(&c)?, &a).await;
        // 앞 계정에서는 바뀌었을 수 있다.
        c.events.changed("mail");
        Ok(json!({"was": done?}))
    });
}
