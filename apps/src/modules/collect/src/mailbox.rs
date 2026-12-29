//! 메일함 화면: 스레드 읽기와, 읽음 · 별표 · 라벨 · 옮기기 · 다시 알림. 바꾸면 메일 서버에도 바로 반영한다(IMAP).
//! 메일을 지우지는 않는다. 다른 메일 앱에서 바꾼 것은 수집할 때마다 맞춘다.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::Utc;
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tting_task_manager_accounts::{client, names};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_feed::Feeds;
use tting_task_manager_mail::{Key, Place as On, Server};
use tting_task_manager_platform as platform;
use tting_task_manager_runtime::Ctx;
use tting_task_manager_secrets::SecretString;
use tting_task_manager_server_kit::{NoArgs, NoticeLevel, Rpc, require_screen};
use tting_task_manager_store::mails::{self, At, Place, ThreadQuery};

use crate::env::{Account, CollectEnv};
use crate::{gmail, imap, live_env, outlook, store_account};

mod live;
mod mark;
mod sync;

use live::Remote;
pub use live::{adopt, thread};
pub use mark::{Done, Label, MarkArgs, Was, mark};
pub(crate) use sync::{already_sent, sync};

const LIMIT_DEFAULT: usize = 60;
const LIMIT_MAX: usize = 10_000;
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

/// 메일 서버에서 그 자리. 찾지 못한 메일은 어디 있는지 모른다.
fn on_server(at: &At) -> Option<On> {
    match at.place {
        Place::Inbox => Some(On::Inbox),
        Place::Archive => Some(On::Archive),
        Place::Folder => at.folder.clone().map(On::Folder),
        Place::Spam => Some(On::Spam),
        Place::Trash => Some(On::Trash),
        Place::Gone => None,
    }
}

fn moved_away() -> AppError {
    AppError::invalid("the mail is no longer on the mail server")
        .with_key("server.error.mail_moved_away", Default::default())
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
    let (account, at, key) = match Remote::read(id) {
        Some(r) => (r.0.clone(), Some(r.1.clone()), r.key()),
        None => {
            let held = mails::held(&env.store, &[id.to_string()]).await?;
            let Some(h) = held.into_iter().next() else {
                return Err(AppError::not_found(format!("mail {id}")));
            };
            let at = match h.sent {
                true => Some(On::Sent),
                false => on_server(&h.at),
            };
            let key = Key {
                uids: h.at.uids,
                message_id: h.message_id,
            };
            (h.account, at, key)
        }
    };
    if let Some(raw) = cached(id) {
        return Ok(Some(raw));
    }
    let acc = store_account(&env.config, &account).ok();
    let acc = acc.filter(|x| x.source == imap::SOURCE);
    let (Some(acc), Some(at)) = (acc, at) else {
        return Ok(None);
    };
    let (srv, user, password) = login(env, &acc).await?;
    let got = env
        .mailbox
        .source(&srv, &user, password.expose(), &at, &key)
        .await;
    let raw = match got {
        // 보낸 메일을 남기지 않는 서버는 보낼 때 적어 둔 글만 있다.
        Err(e) if at == On::Sent => {
            tracing::debug!("sent mail source: {e}");
            None
        }
        got => got?.map(Arc::new),
    };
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
    /// 옮길 수 있다.
    can_move: bool,
    /// 폴더가 라벨이다(Gmail).
    labels: bool,
    /// 사용자가 만든 폴더 `[{name, title, depth}]`
    folders: Value,
}

fn connections(
    cfg: &tting_task_manager_config::Config,
    folders: Vec<mails::Folders>,
) -> Vec<Connection> {
    let mut by: BTreeMap<String, mails::Folders> = folders
        .into_iter()
        .map(|f| (f.account.clone(), f))
        .collect();
    cfg.accounts
        .iter()
        .filter(|(_, a)| is_mail(&a.source))
        .map(|(key, a)| {
            let own = by.remove(key);
            Connection {
                key: key.clone(),
                name: names::of_account(cfg, key),
                email: names::email_of(cfg, key),
                provider: cfg.connection_of(key).map(|(_, c)| c.provider.clone()),
                can_move: a.source == imap::SOURCE,
                labels: own.as_ref().is_some_and(|f| f.labels),
                folders: own.map_or_else(|| json!([]), |f| f.items),
            }
        })
        .collect()
}

/// 메일함 하나의 스레드, 더 있는지, 읽지 못한 연결. 스팸함과 사용자가 만든 폴더는 메일 서버에서 읽는다.
pub async fn threads(
    env: &CollectEnv,
    q: &ThreadQuery,
) -> AppResult<(Vec<mails::Thread>, bool, Vec<String>)> {
    match live::folder_of(q)? {
        Some(on) => live::threads(env, &on, q).await,
        None => {
            let (items, more) = mails::threads(&env.store, q.clone()).await?;
            Ok((items, more, vec![]))
        }
    }
}

/// 폴더(Gmail 은 라벨)를 만들고 그 이름을 돌려준다.
async fn add_folder(env: &CollectEnv, a: &FolderArgs) -> AppResult<String> {
    let acc = store_account(&env.config, &a.account)?;
    if acc.source != imap::SOURCE {
        return Err(client::not_connected(&acc.name));
    }
    let (srv, user, password) = login(env, &acc).await?;
    let password = password.expose();
    let name = env
        .mailbox
        .create_folder(&srv, &user, password, &a.name)
        .await?;
    let all = env.mailbox.folders(&srv, &user, password).await?;
    let f = mails::Folders {
        account: acc.name,
        labels: all.labels,
        items: json!(all.items),
    };
    mails::set_folders(&env.store, f).await?;
    Ok(name)
}

/// 다시 알릴 때가 된 스레드를 받은편지함으로 되돌리고 알린다.
pub(crate) async fn wake(ctx: &Arc<Ctx>) -> AppResult<()> {
    let woken = mails::wake(ctx.memory_sqlite()?, Utc::now()).await?;
    for w in &woken {
        let said: Vec<&str> = [&w.from, &w.title]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        ctx.events.notice(
            NoticeLevel::Info,
            "server.notice.mail_snoozed",
            json!({"mail": said.join(" — ")}),
            Some(json!({"screen": "mail", "tab": "received", "key": w.id})),
        );
    }
    if !woken.is_empty() {
        ctx.events.changed("mail");
    }
    Ok(())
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
struct ThreadArgs {
    id: String,
    /// 이 메일을 연 목록
    #[serde(flatten)]
    from: ThreadQuery,
}

#[derive(Deserialize)]
struct FolderArgs {
    account: String,
    name: String,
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
        let store = c.memory_sqlite()?;
        let unread = mails::unread(store).await?;
        let folders = mails::folders(store).await?;
        Ok(json!({"items": connections(&c.config(), folders), "unread": unread}))
    });
    r.handle(ctx, "mail.threads", |c, mut a: ThreadQuery| async move {
        a.limit = match a.limit {
            0 => LIMIT_DEFAULT,
            n => n.min(LIMIT_MAX),
        };
        let full = a.limit == LIMIT_MAX;
        let (items, more, failed) = threads(&live_env(&c)?, &a).await?;
        // 더 늘릴 수 없는데 더 있다고 하면 화면이 같은 목록을 끝없이 다시 부른다.
        Ok(json!({"items": items, "more": more && !full, "failed": failed}))
    });
    r.handle(ctx, "mail.refresh", |c: Arc<Ctx>, _: NoArgs| async move {
        Ok(json!({"failed": refresh(&c).await?}))
    });
    r.handle(ctx, "mail.thread", |c, a: ThreadArgs| async move {
        let on = live::folder_of(&a.from)?;
        let at = a.from.account.zip(on);
        Ok(json!({"items": thread(&live_env(&c)?, &a.id, at).await?}))
    });
    r.handle(ctx, "mail.keep", |c, a: IdArgs| async move {
        require_screen()?;
        let id = adopt(&live_env(&c)?, &a.id).await?;
        if id != a.id {
            c.events.changed_with("memory", json!({"count": 1}));
        }
        Ok(json!({"id": id}))
    });
    r.handle(ctx, "mail.folder_add", |c, a: FolderArgs| async move {
        require_screen()?;
        let name = add_folder(&live_env(&c)?, &a).await?;
        c.events.changed("mail");
        Ok(json!({"name": name}))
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
        // 받은편지함으로 옮긴 메일이 모아 둔 것이 아니면 새로 모아야 보인다.
        if a.place == Some(Place::Inbox) && a.ids.iter().any(|i| live::is_remote(i)) {
            tokio::spawn(async move {
                if let Err(e) = refresh(&c).await {
                    tracing::warn!("collect after moving mail: {e}");
                }
            });
        }
        done
    });
}
