//! 메일을 고친다: 읽음 · 별표 · 라벨 · 옮기기 · 다시 알림. 메일 서버를 먼저 고치고 된 것만 앱에 적는다.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use tting_task_manager_accounts::names;
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_mail::{Change, Changed, Flags, Key, Place as On, Uids};
use tting_task_manager_store::mails::{self, At, Held, Place};

use super::live::{self, Remote, place_of};
use super::{login, moved_away, on_server};
use crate::env::{Account, CollectEnv};
use crate::{imap, store_account};

const IDS_MAX: usize = 500;

fn some<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<DateTime<Utc>>>, D::Error> {
    Option::deserialize(d).map(Some)
}

/// 붙이거나 뗄 라벨 하나.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Label {
    pub name: String,
    pub on: bool,
}

#[derive(Debug, Default, Deserialize)]
pub struct MarkArgs {
    pub ids: Vec<String>,
    pub seen: Option<bool>,
    pub flagged: Option<bool>,
    pub place: Option<Place>,
    /// `place` 가 `folder` 일 때 그 폴더의 이름
    pub folder: Option<String>,
    pub label: Option<Label>,
    /// 다시 알릴 때. `null` 이면 다시 알림을 끈다.
    #[serde(default, deserialize_with = "some")]
    pub snooze: Option<Option<DateTime<Utc>>>,
}

/// 옮긴 메일들이 있던 곳. 실행 취소는 이것만 되돌린다.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Was {
    pub place: Place,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snooze: Option<DateTime<Utc>>,
    pub ids: Vec<String>,
}

/// 고친 뒤 되돌리는 데 쓰는 것. 모아 두지 않은 메일은 옮기면 이름이 바뀐다.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Done {
    pub was: Vec<Was>,
    /// 라벨이 실제로 바뀐 메일
    pub labeled: Vec<String>,
}

/// 고칠 메일 하나와, 고친 결과.
#[derive(Debug, Clone)]
struct Target {
    id: String,
    account: String,
    remote: Option<Remote>,
    at: Option<On>,
    key: Key,
    from: (Place, Option<String>),
    labels: Vec<String>,
    snoozed_until: Option<DateTime<Utc>>,
    sought: bool,
    /// 내가 보낸 메일. 라벨과 별표만 고친다.
    sent: bool,
    state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// 고칠 것이 있다.
    Todo,
    /// 있던 자리에서 고쳤다.
    Kept,
    /// 이 앱이 옮겼다.
    Moved,
    /// 다른 앱이 옮긴 곳을 찾았다.
    Found,
    /// 서버에 없다.
    Gone,
}

impl From<Held> for Target {
    fn from(h: Held) -> Self {
        Self {
            at: match h.sent {
                true => Some(On::Sent),
                false => on_server(&h.at),
            },
            key: Key {
                uids: h.at.uids,
                message_id: h.message_id,
            },
            id: h.id,
            account: h.account,
            remote: None,
            from: (h.at.place, h.at.folder),
            labels: h.labels,
            snoozed_until: h.snoozed_until,
            sought: h.sought,
            sent: h.sent,
            state: State::Todo,
        }
    }
}

impl From<Remote> for Target {
    fn from(r: Remote) -> Self {
        let flags = live::flags(&r).unwrap_or_default();
        Self {
            id: r.id(),
            account: r.0.clone(),
            at: Some(r.1.clone()),
            key: r.key(),
            from: place_of(&r.1, &flags),
            labels: flags.labels.unwrap_or_default(),
            snoozed_until: None,
            sought: false,
            sent: false,
            state: State::Todo,
            remote: Some(r),
        }
    }
}

/// 메일 서버에 시킬 일.
struct Work {
    to: Option<On>,
    label: Option<Label>,
    seen: Option<bool>,
    flagged: Option<bool>,
}

struct Server<'a> {
    env: &'a CollectEnv,
    acc: Account,
    /// 폴더가 라벨이다(Gmail).
    labels: bool,
}

impl Server<'_> {
    async fn change(&self, at: &On, keys: &[Key], c: Change) -> AppResult<Vec<Changed>> {
        if keys.is_empty() {
            return Ok(vec![]);
        }
        let (srv, user, password) = login(self.env, &self.acc).await?;
        let password = password.expose();
        let mailbox = &self.env.mailbox;
        let to = match &c {
            Change::Move(to) => Some(to.clone()),
            _ => None,
        };
        match mailbox.change(&srv, &user, password, at, keys, c).await {
            // 있던 폴더를 다른 앱이 지우거나 이름을 바꿨다.
            Err(e) if e.key() == Some("server.error.mail_no_folder") && to.as_ref() != Some(at) => {
                let On::Folder(name) = at else { return Err(e) };
                let all = mailbox.folders(&srv, &user, password).await?;
                match all.items.iter().any(|f| f.name == *name) {
                    true => Err(e),
                    false => Ok(vec![Changed::Missing; keys.len()]),
                }
            }
            got => got,
        }
    }

    /// 옮길 것이 있는지. Gmail 의 라벨 폴더에서는 받은편지함에 있는지만 본다.
    fn moves(&self, t: &Target, to: &On) -> bool {
        let Some(at) = &t.at else { return true };
        match (at, to) {
            (On::Folder(_), On::Inbox) if self.labels => t.from.0 != Place::Inbox,
            (On::Folder(_), On::Archive) if self.labels => t.from.0 != Place::Archive,
            _ => at != to,
        }
    }

    /// 한 폴더에 있는 메일들을 고친다. 없는 메일은 `Gone` 이 된다.
    async fn work(&self, at: &On, of: &mut [&mut Target], w: &Work) -> AppResult<()> {
        let mut now = at.clone();
        if let Some(to) = &w.to {
            let mut moving: Vec<&mut &mut Target> = of
                .iter_mut()
                .filter(|t| !t.sent && self.moves(t, to))
                .collect();
            let keys: Vec<Key> = moving.iter().map(|t| t.key.clone()).collect();
            let done = self.change(at, &keys, Change::Move(to.clone())).await?;
            for (t, done) in moving.iter_mut().zip(done) {
                t.state = match done {
                    Changed::Missing => State::Gone,
                    Changed::Stayed => State::Moved,
                    Changed::Done(uids) => {
                        t.key.uids = uids;
                        t.at = Some(to.clone());
                        now = to.clone();
                        State::Moved
                    }
                };
            }
        }
        // 옮겼으면 새 자리에서 고친다. 함께 있던 메일은 모두 같은 곳으로 갔다.
        let label = |l: &Label| Change::Label(l.name.clone(), l.on);
        let changes = [
            w.label.as_ref().map(label),
            w.seen.map(Change::Seen),
            w.flagged.map(Change::Flagged),
        ];
        for c in changes.into_iter().flatten() {
            let fits = |t: &Target| match c {
                Change::Seen(_) => !t.sent,
                _ => true,
            };
            let mut left: Vec<&mut &mut Target> = of
                .iter_mut()
                .filter(|t| t.state != State::Gone && fits(t))
                .collect();
            let keys: Vec<Key> = left.iter().map(|t| t.key.clone()).collect();
            let done = self.change(&now, &keys, c.clone()).await?;
            for (t, done) in left.iter_mut().zip(done) {
                match done {
                    // 보낸 메일을 남기지 않는 서버도 있다.
                    Changed::Missing if !t.sent => t.state = State::Gone,
                    _ if t.state == State::Todo => t.state = State::Kept,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    async fn work_all(&self, all: &mut [Target], w: &Work) -> AppResult<()> {
        let mut by: BTreeMap<On, Vec<&mut Target>> = BTreeMap::new();
        for t in all.iter_mut().filter(|t| t.state != State::Gone) {
            if let Some(at) = t.at.clone() {
                by.entry(at).or_default().push(t);
            }
        }
        for (at, mut of) in by {
            self.work(&at, &mut of, w).await?;
        }
        Ok(())
    }

    /// 있어야 할 곳에 없는 메일을 다른 폴더에서 찾는다. 찾은 메일은 다시 고칠 차례가 된다.
    async fn locate(&self, all: &mut [Target], moving: bool) -> AppResult<bool> {
        let mut lost: Vec<&mut Target> = all
            .iter_mut()
            .filter(|t| !t.sent && (t.state == State::Gone || t.at.is_none()))
            .filter(|t| moving || !t.sought)
            .collect();
        let ids: Vec<String> = lost
            .iter()
            .map(|t| t.key.message_id.clone().unwrap_or_default())
            .collect();
        if ids.iter().all(String::is_empty) {
            return Ok(false);
        }
        let (srv, user, password) = login(self.env, &self.acc).await?;
        let mailbox = &self.env.mailbox;
        let found = mailbox.locate(&srv, &user, password.expose(), &ids).await?;
        let mut any = false;
        for (t, found) in lost.iter_mut().zip(found) {
            let Some(f) = found else { continue };
            t.from = place_of(&f.place, &f.flags);
            t.labels = f.flags.labels.unwrap_or(std::mem::take(&mut t.labels));
            t.key.uids = Some(f.uids);
            t.at = Some(f.place);
            t.state = State::Found;
            any = true;
        }
        Ok(any)
    }
}

fn cannot_move(cfg: &tting_task_manager_config::Config, account: &str) -> AppError {
    let name = names::of_account(cfg, account);
    AppError::invalid(format!("{name}: mail cannot be moved from here")).keyed(
        "server.error.mail_move_off",
        "account",
        name,
    )
}

/// 앱의 자리를 서버의 자리로. `gone` 이거나 폴더 이름이 없으면 옮길 수 없다.
fn wanted(a: &MarkArgs) -> AppResult<Option<On>> {
    let Some(place) = a.place else {
        return Ok(None);
    };
    let at = At {
        place,
        folder: a.folder.clone(),
        uids: None,
    };
    let on = on_server(&at).ok_or_else(|| AppError::invalid("mail.mark: unknown place"))?;
    Ok(Some(on))
}

async fn targets(env: &CollectEnv, a: &MarkArgs) -> AppResult<Vec<Target>> {
    let mut own = Vec::new();
    let mut all: Vec<Target> = Vec::new();
    for id in &a.ids {
        match Remote::read(id) {
            // 다시 알림은 앱에 적으므로 먼저 들인다.
            Some(_) if a.snooze.is_some_and(|s| s.is_some()) => {
                own.push(live::adopt(env, id).await?);
            }
            Some(r) => all.push(r.into()),
            None => own.push(id.clone()),
        }
    }
    all.extend(
        mails::held(&env.store, &own)
            .await?
            .into_iter()
            .map(Target::from),
    );
    let only_sent = all.iter().all(|t| t.sent);
    all.retain(|t| !t.sent || a.label.is_some() || (only_sent && a.flagged.is_some()));
    Ok(all)
}

/// 다른 앱이 옮긴 메일은 찾아서 그 자리에서 고친다. 옮기라는 메일이 하나도 없으면 오류다.
/// 계정이 여럿이면 앞 계정에서 바꾼 것은 남는다.
pub async fn mark(env: &CollectEnv, a: &MarkArgs) -> AppResult<Done> {
    if a.ids.len() > IDS_MAX {
        return Err(AppError::invalid("mail.mark: too many mails"));
    }
    let to = wanted(a)?;
    let mut by: BTreeMap<String, Vec<Target>> = BTreeMap::new();
    for t in targets(env, a).await? {
        by.entry(t.account.clone()).or_default().push(t);
    }
    let imap = |account: &str| {
        let acc = store_account(&env.config, account).ok();
        acc.filter(|x| x.source == imap::SOURCE)
    };
    // 앞 계정을 옮긴 뒤에 옮길 수 없는 계정을 만나지 않게 먼저 본다.
    let off = by.iter().find(|(account, all)| {
        let moves = |t: &Target| to.is_some() && t.at != to && !t.sent;
        (all.iter().any(moves) || a.label.is_some()) && imap(account).is_none()
    });
    if let Some((account, _)) = off {
        return Err(cannot_move(&env.config, account));
    }
    let moving = to.is_some() || a.label.is_some();
    let mut done = Done::default();
    let (mut asked, mut reached) = (false, false);
    for (account, mut all) in by {
        let froms: HashMap<String, (Place, Option<String>)> =
            all.iter().map(|t| (t.id.clone(), t.from.clone())).collect();
        let mut result: AppResult<()> = Ok(());
        if let Some(acc) = imap(&account) {
            let server = Server {
                labels: live::is_labels(env, &account).await?,
                env,
                acc,
            };
            let w = Work {
                to: to.clone(),
                label: a.label.clone(),
                seen: a.seen,
                flagged: a.flagged,
            };
            result = async {
                if w.to.is_some() || w.label.is_some() || w.seen.is_some() || w.flagged.is_some() {
                    server.work_all(&mut all, &w).await?;
                    if server.locate(&mut all, moving).await? {
                        let found = |t: &&mut Target| t.state == State::Found;
                        let mut again: Vec<Target> =
                            all.iter_mut().filter(found).map(|t| t.clone()).collect();
                        server.work_all(&mut again, &w).await?;
                        for t in again {
                            if let Some(i) = all.iter().position(|x| x.id == t.id) {
                                all[i] = t;
                            }
                        }
                    }
                }
                Ok(())
            }
            .await;
        }
        for t in all.iter_mut().filter(|t| t.at.is_none()) {
            t.state = State::Gone;
        }
        let received = || all.iter().filter(|t| !t.sent);
        asked |= moving && received().next().is_some();
        reached |= received().any(|t| t.state != State::Gone);
        write(env, a, &mut all, &froms, &mut done).await?;
        result?;
    }
    if asked && !reached {
        return Err(moved_away());
    }
    Ok(done)
}

/// 고친 결과를 앱에 적고, 되돌릴 것을 모은다.
async fn write(
    env: &CollectEnv,
    a: &MarkArgs,
    all: &mut [Target],
    froms: &HashMap<String, (Place, Option<String>)>,
    done: &mut Done,
) -> AppResult<()> {
    let mut sets = Vec::new();
    for t in all.iter_mut() {
        let changed = match &a.label {
            Some(l) if t.state != State::Gone && t.labels.contains(&l.name) != l.on => {
                match l.on {
                    true => t.labels.push(l.name.clone()),
                    false => t.labels.retain(|x| *x != l.name),
                }
                t.labels.sort_unstable();
                true
            }
            _ => false,
        };
        let now = now_at(t, a);
        let before = t.from.clone();
        let id = match &t.remote {
            Some(r) => renamed(t, r, &now, a),
            None => t.id.clone(),
        };
        if t.state == State::Moved {
            let (place, folder) = before;
            let snooze = t.snoozed_until.filter(|_| place == Place::Inbox);
            let same = |w: &&mut Was| (w.place, &w.folder, w.snooze) == (place, &folder, snooze);
            match done.was.iter_mut().find(same) {
                Some(w) => w.ids.push(id.clone()),
                None => done.was.push(Was {
                    place,
                    folder,
                    snooze,
                    ids: vec![id.clone()],
                }),
            }
        }
        if changed {
            done.labeled.push(id);
        }
        if t.remote.is_some() {
            continue;
        }
        let moved = !t.sent && froms.get(&t.id) != Some(&(now.place, now.folder.clone()));
        let labels = (changed || t.state == State::Found).then(|| t.labels.clone());
        // 받은편지함에 있는 메일만 빼 두었다가 다시 알릴 수 있다.
        let waits = now.place == Place::Inbox;
        sets.push((
            t.id.clone(),
            mails::Set {
                seen: a.seen.filter(|_| !t.sent),
                flagged: a.flagged,
                at: (moved || t.state == State::Moved).then_some(now),
                labels,
                snooze: a.snooze.filter(|s| !t.sent && (waits || s.is_none())),
            },
        ));
    }
    done.was.sort_by_key(|w| w.place);
    mails::set(&env.store, sets).await
}

/// 고친 뒤 그 메일이 있는 자리.
fn now_at(t: &Target, a: &MarkArgs) -> At {
    let (place, folder) = match (t.state, a.place) {
        (State::Gone, _) => (Place::Gone, None),
        (State::Moved, Some(p)) => (p, a.folder.clone().filter(|_| p == Place::Folder)),
        _ => t.from.clone(),
    };
    let uids: Option<Uids> = t.key.uids.clone().filter(|_| place != Place::Gone);
    At {
        place,
        folder,
        uids,
    }
}

/// 모아 두지 않은 메일의 새 이름. 받아 둔 목록도 고친 대로 맞춘다.
fn renamed(t: &Target, r: &Remote, now: &At, a: &MarkArgs) -> String {
    let Some(at) = t.at.clone().filter(|_| t.state != State::Gone) else {
        live::touch(r, |_| None);
        return t.id.clone();
    };
    // 보고 있는 라벨을 뗀 메일은 그 폴더에서 사라진다.
    let unlabeled = a
        .label
        .as_ref()
        .is_some_and(|l| !l.on && r.1 == On::Folder(l.name.clone()));
    let stays = at == r.1 && !unlabeled;
    live::touch(r, |f: &mut Flags| {
        f.seen = a.seen.unwrap_or(f.seen);
        f.flagged = a.flagged.unwrap_or(f.flagged);
        f.inbox = now.place == Place::Inbox;
        if f.labels.is_some() {
            f.labels = Some(t.labels.clone());
        }
        stays.then_some(())
    });
    if stays {
        return t.id.clone();
    }
    let uids = t.key.uids.as_ref().filter(|_| !unlabeled);
    let first = uids.and_then(|(v, all)| Some((*v, *all.first()?)));
    let at = match unlabeled && at == r.1 {
        true => On::Archive,
        false => at,
    };
    Remote(r.0.clone(), at, first, r.3.clone()).id()
}
