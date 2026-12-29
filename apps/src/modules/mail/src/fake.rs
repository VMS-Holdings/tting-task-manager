//! 시험용 가짜 받은편지함과 SMTP 서버. 원문을 넣으면 UID 를 차례로 붙이고, 비밀번호가 다르면 거절한다.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tting_task_manager_base::{AppError, AppResult};

use crate::folders::no_folder;
use crate::mailbox::no_labels;
use crate::{
    Ask, Batch, Change, Changed, Flags, Folder, Folders, Key, Known, Listing, Located, Mail,
    Mailbox, Mark, Marks, Next, Place, Server, parse,
};

/// 가짜 메일함에 든 메일 하나.
#[derive(Debug, Clone)]
pub struct Held {
    /// 이 계정의 메일함에만 있다. 없으면 모든 계정이 함께 본다.
    pub user: Option<String>,
    pub mail: Mail,
    pub raw: String,
    pub place: Place,
    pub seen: bool,
    pub flagged: bool,
    /// Gmail 인 척할 때 붙어 있는 라벨
    pub labels: BTreeSet<String>,
}

#[derive(Debug)]
pub struct FakeMailbox {
    password: String,
    user: Option<String>,
    uid_validity: AtomicU32,
    /// 보관함이 없는 서버인 척한다.
    pub no_archive: bool,
    /// 폴더가 라벨인 서버(Gmail)인 척한다.
    pub gmail: bool,
    /// 사용자가 만든 폴더
    pub folders: Mutex<Vec<String>>,
    /// 옮긴 메일의 새 번호를 알려 주지 않는 서버인 척한다.
    pub no_new_uids: bool,
    pub held: Mutex<Vec<Held>>,
    /// 로그인한 `(호스트, 아이디)`.
    pub logins: Mutex<Vec<(String, String)>>,
}

impl FakeMailbox {
    pub fn new(password: &str) -> Self {
        Self {
            password: password.into(),
            user: None,
            uid_validity: AtomicU32::new(1),
            no_archive: false,
            gmail: false,
            folders: Mutex::default(),
            no_new_uids: false,
            held: Mutex::default(),
            logins: Mutex::default(),
        }
    }

    pub fn only(self, user: &str) -> Self {
        Self {
            user: Some(user.into()),
            ..self
        }
    }

    pub fn deliver(&self, raw: &str) -> u32 {
        self.put(None, raw, Place::Inbox)
    }

    /// 받은편지함이 아닌 폴더에 넣는다.
    pub fn file(&self, at: Place, raw: &str) -> u32 {
        self.put(None, raw, at)
    }

    /// 한 계정의 받은편지함에만 넣는다. 번호는 계정마다 1 부터 따로 붙는다.
    pub fn deliver_to(&self, user: &str, raw: &str) -> u32 {
        self.put(Some(user), raw, Place::Inbox)
    }

    fn put(&self, user: Option<&str>, raw: &str, place: Place) -> u32 {
        let mut held = self.held.lock().unwrap();
        let uid = next_uid(&held, user);
        held.push(Held {
            user: user.map(str::to_string),
            mail: parse(uid, raw.as_bytes(), None),
            raw: raw.into(),
            place,
            seen: false,
            flagged: false,
            labels: BTreeSet::new(),
        });
        uid
    }

    fn validity(&self) -> u32 {
        self.uid_validity.load(Ordering::SeqCst)
    }

    /// 서버가 메일 번호를 새로 매긴다.
    pub fn renumber(&self) {
        self.uid_validity.fetch_add(1, Ordering::SeqCst);
        for h in self.held.lock().unwrap().iter_mut() {
            h.mail.uid += 100;
        }
    }

    /// 다른 메일 앱에서 고친 것처럼 바꾼다.
    pub fn edit(&self, uid: u32, f: impl FnOnce(&mut Held)) {
        let mut held = self.held.lock().unwrap();
        f(held.iter_mut().find(|h| h.mail.uid == uid).unwrap());
    }

    /// `(제목, 있는 곳, 읽음, 별표)`
    pub fn seen_as(&self) -> Vec<(String, Place, bool, bool)> {
        let held = self.held.lock().unwrap();
        held.iter()
            .map(|h| {
                let subject = h.mail.subject.clone().unwrap_or_default();
                (subject, h.place.clone(), h.seen, h.flagged)
            })
            .collect()
    }

    fn login(&self, srv: &Server, user: &str, password: &str) -> AppResult<()> {
        self.logins
            .lock()
            .unwrap()
            .push((srv.host.clone(), user.into()));
        if password != self.password || self.user.as_deref().is_some_and(|u| u != user) {
            return Err(AppError::forbidden("IMAP login rejected: fake"));
        }
        Ok(())
    }
}

impl Held {
    fn of(&self, user: &str) -> bool {
        self.user.as_deref().is_none_or(|u| u == user)
    }

    /// 그 폴더를 열면 보이는지. Gmail 의 라벨 폴더는 붙어 있는 메일을, 전체보관함은 받은 메일도 보인다.
    fn at(&self, place: &Place, gmail: bool) -> bool {
        let kept = matches!(self.place, Place::Inbox | Place::Archive);
        match place {
            Place::Folder(name) if gmail => kept && self.labels.contains(name),
            Place::Archive if gmail => kept,
            _ => self.place == *place,
        }
    }

    fn flags(&self, gmail: bool) -> Flags {
        Flags {
            seen: self.seen,
            flagged: self.flagged,
            labels: gmail.then(|| self.labels.iter().cloned().collect()),
            inbox: self.place == Place::Inbox,
        }
    }
}

fn next_uid(held: &[Held], user: Option<&str>) -> u32 {
    let mine = held.iter().filter(|h| h.user.as_deref() == user);
    mine.map(|h| h.mail.uid).max().unwrap_or(0) + 1
}

/// `key` 가 가리키는 메일들의 자리. 번호는 Message-ID 까지 같을 때만 믿고, 아니면 Message-ID 로 찾는다.
fn find(
    held: &[Held],
    user: &str,
    at: &Place,
    gmail: bool,
    validity: u32,
    key: &Key,
) -> Vec<usize> {
    let here = |uids: Option<&[u32]>| -> Vec<usize> {
        let all = held.iter().enumerate();
        all.filter(|(_, h)| h.of(user) && h.at(at, gmail))
            .filter(|(_, h)| h.mail.message_id == key.message_id)
            .filter(|(_, h)| uids.is_none_or(|u| u.contains(&h.mail.uid)))
            .map(|(i, _)| i)
            .collect()
    };
    let uids = key.uids.as_ref().filter(|(v, _)| *v == validity);
    let hits = uids.map(|(_, u)| here(Some(u))).unwrap_or_default();
    match hits.is_empty() && key.message_id.is_some() {
        true => here(None),
        false => hits,
    }
}

#[async_trait]
impl Mailbox for FakeMailbox {
    async fn check(&self, srv: &Server, user: &str, password: &str) -> AppResult<()> {
        self.login(srv, user, password)
    }

    async fn batch(
        &self,
        srv: &Server,
        user: &str,
        password: &str,
        at: &Place,
        next: Next,
    ) -> AppResult<Batch> {
        self.login(srv, user, password)?;
        let resume = next.resume(self.validity());
        let floor = resume.unwrap_or(0);
        let fits = |m: &Mail| match resume {
            Some(uid) => m.uid > uid,
            None => m.date.is_none_or(|d| d.date_naive() >= next.since),
        };
        let held = self.held.lock().unwrap();
        let mut mails: Vec<Mail> = held
            .iter()
            .filter(|h| h.of(user) && h.at(at, self.gmail) && fits(&h.mail))
            .map(|h| h.mail.clone())
            .collect();
        mails.sort_by_key(|m| m.uid);
        mails.truncate(next.limit);
        Ok(Batch {
            uid_validity: self.validity(),
            last_uid: mails.last().map_or(floor, |m| m.uid),
            mails,
        })
    }

    async fn marks(
        &self,
        srv: &Server,
        user: &str,
        password: &str,
        known: &Known,
    ) -> AppResult<Marks> {
        self.login(srv, user, password)?;
        let same = known.uid_validity == Some(self.validity());
        let first_uid = if same { known.first_uid.max(1) } else { 1 };
        let held = self.held.lock().unwrap();
        Ok(Marks {
            uid_validity: self.validity(),
            first_uid,
            mails: held
                .iter()
                .filter(|h| h.of(user) && h.place == Place::Inbox && h.mail.uid >= first_uid)
                .map(|h| Mark {
                    uid: h.mail.uid,
                    flags: h.flags(self.gmail),
                    message_id: h
                        .mail
                        .message_id
                        .clone()
                        .filter(|_| !(same && known.uids.contains(&h.mail.uid))),
                })
                .collect(),
        })
    }

    async fn change(
        &self,
        srv: &Server,
        user: &str,
        password: &str,
        at: &Place,
        keys: &[Key],
        change: Change,
    ) -> AppResult<Vec<Changed>> {
        self.login(srv, user, password)?;
        if self.no_archive && change == Change::Move(Place::Archive) {
            return Err(no_folder(&Place::Archive));
        }
        if let Change::Move(to @ Place::Folder(name)) = &change
            && !self.folders.lock().unwrap().contains(name)
        {
            return Err(no_folder(to));
        }
        if matches!(change, Change::Label(..)) && !self.gmail {
            return Err(no_labels());
        }
        let in_label = self.gmail && matches!(at, Place::Folder(_));
        let from = match &change {
            Change::Label(..) if in_label => &Place::Archive,
            _ => at,
        };
        let mut held = self.held.lock().unwrap();
        let hits: Vec<Vec<usize>> = keys
            .iter()
            .map(|k| find(&held, user, from, self.gmail, self.validity(), k))
            .collect();
        let stays = in_label && matches!(change, Change::Move(Place::Inbox | Place::Archive));
        for &i in hits.iter().flatten() {
            match &change {
                Change::Seen(on) => held[i].seen = *on,
                Change::Flagged(on) => held[i].flagged = *on,
                Change::Label(name, true) => _ = held[i].labels.insert(name.clone()),
                Change::Label(name, false) => _ = held[i].labels.remove(name),
                Change::Move(to) => {
                    // 옮긴 메일은 새 번호를 받는다.
                    if !stays {
                        held[i].mail.uid = next_uid(&held, held[i].user.as_deref());
                    }
                    held[i].place = to.clone();
                }
            }
        }
        let landed = |hit: &[usize]| {
            (!self.no_new_uids).then(|| {
                let uids = hit.iter().map(|&i| held[i].mail.uid).collect();
                (self.validity(), uids)
            })
        };
        let moved = matches!(change, Change::Move(_)) && !stays;
        Ok(hits
            .iter()
            .map(|hit| match hit.is_empty() {
                true => Changed::Missing,
                false if moved => Changed::Done(landed(hit)),
                false => Changed::Stayed,
            })
            .collect())
    }

    async fn source(
        &self,
        srv: &Server,
        user: &str,
        password: &str,
        at: &Place,
        key: &Key,
    ) -> AppResult<Option<Vec<u8>>> {
        self.login(srv, user, password)?;
        let held = self.held.lock().unwrap();
        Ok(find(&held, user, at, self.gmail, self.validity(), key)
            .first()
            .map(|&i| held[i].raw.clone().into_bytes()))
    }

    async fn list(
        &self,
        srv: &Server,
        user: &str,
        password: &str,
        at: &Place,
        ask: &Ask,
    ) -> AppResult<Listing> {
        self.login(srv, user, password)?;
        if let Place::Folder(name) = at
            && !self.folders.lock().unwrap().contains(name)
        {
            return Err(no_folder(at));
        }
        let held = self.held.lock().unwrap();
        let mut hits: Vec<&Held> = held
            .iter()
            .filter(|h| h.of(user) && h.at(at, self.gmail))
            .filter(|h| ask.q.as_ref().is_none_or(|q| h.raw.contains(q)))
            .filter(|h| {
                !(ask.unread || ask.starred)
                    || (ask.unread && !h.seen)
                    || (ask.starred && h.flagged)
            })
            .collect();
        hits.sort_by_key(|h| std::cmp::Reverse(h.mail.uid));
        let have = ask.have.as_ref().filter(|(v, _)| *v == self.validity());
        Ok(Listing {
            uid_validity: self.validity(),
            more: hits.len() > ask.limit,
            mails: hits
                .into_iter()
                .take(ask.limit)
                .map(|h| {
                    let new = have.is_none_or(|(_, u)| !u.contains(&h.mail.uid));
                    (h.mail.uid, h.flags(self.gmail), new.then(|| h.mail.clone()))
                })
                .collect(),
        })
    }

    async fn locate(
        &self,
        srv: &Server,
        user: &str,
        password: &str,
        ids: &[String],
    ) -> AppResult<Vec<Option<Located>>> {
        self.login(srv, user, password)?;
        let held = self.held.lock().unwrap();
        let found = |id: &String| {
            let mine = held.iter().filter(|h| h.of(user));
            let out = mine.filter(|h| !matches!(h.place, Place::Inbox | Place::Sent));
            let mut hits = out.filter(|h| h.mail.message_id.as_ref() == Some(id));
            hits.next().map(|h| Located {
                place: h.place.clone(),
                uids: (self.validity(), vec![h.mail.uid]),
                flags: h.flags(self.gmail),
            })
        };
        Ok(ids.iter().map(found).collect())
    }

    async fn folders(&self, srv: &Server, user: &str, password: &str) -> AppResult<Folders> {
        self.login(srv, user, password)?;
        let names = self.folders.lock().unwrap().clone();
        let one = |name: String| Folder {
            title: name.clone(),
            name,
            depth: 0,
        };
        Ok(Folders {
            labels: self.gmail,
            items: names.into_iter().map(one).collect(),
        })
    }

    async fn create_folder(
        &self,
        srv: &Server,
        user: &str,
        password: &str,
        title: &str,
    ) -> AppResult<String> {
        self.login(srv, user, password)?;
        let mut all = self.folders.lock().unwrap();
        if !all.iter().any(|f| f == title) {
            all.push(title.into());
        }
        Ok(title.into())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SmtpMode {
    Accept,
    /// 이 글이 든 명령을 거절한다.
    Reject(&'static str),
    /// 본문을 받고 답 없이 끊는다.
    DropAfterData,
}

/// 정한 대로 답하는 로컬 SMTP 서버. 받은 줄을 모두 남긴다.
pub struct FakeSmtp {
    port: u16,
    mode: Arc<Mutex<SmtpMode>>,
    log: Arc<Mutex<String>>,
}

impl FakeSmtp {
    pub async fn start(mode: SmtpMode) -> Self {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let me = Self {
            port: l.local_addr().unwrap().port(),
            mode: Arc::new(Mutex::new(mode)),
            log: Arc::default(),
        };
        let (mode, log) = (me.mode.clone(), me.log.clone());
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                let mode = *mode.lock().unwrap();
                tokio::spawn(smtp_session(s, mode, log.clone()));
            }
        });
        me
    }

    pub fn set(&self, mode: SmtpMode) {
        *self.mode.lock().unwrap() = mode;
    }

    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    pub fn server(&self) -> Server {
        crate::smtp::server(&self.address()).unwrap()
    }

    pub fn log(&self) -> String {
        self.log.lock().unwrap().clone()
    }
}

async fn smtp_session(s: TcpStream, mode: SmtpMode, log: Arc<Mutex<String>>) -> Option<()> {
    let (r, mut w) = s.into_split();
    let mut r = BufReader::new(r);
    w.write_all(b"220 hi\r\n").await.ok()?;
    let mut data = false;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).await.ok()? == 0 {
            return None;
        }
        log.lock().unwrap().push_str(&line);
        let out: &[u8] = match (data, mode) {
            (true, _) if line != ".\r\n" => continue,
            (true, SmtpMode::DropAfterData) => return None,
            (true, _) => {
                data = false;
                b"250 queued\r\n"
            }
            (_, SmtpMode::Reject(what)) if line.contains(what) => b"550 refused\r\n",
            _ if line.starts_with("EHLO") => b"250-hello\r\n250 AUTH LOGIN PLAIN\r\n",
            _ if line.starts_with("AUTH") => b"235 ok\r\n",
            _ if line.starts_with("DATA") => {
                data = true;
                b"354 go\r\n"
            }
            _ => b"250 ok\r\n",
        };
        w.write_all(out).await.ok()?;
    }
}
