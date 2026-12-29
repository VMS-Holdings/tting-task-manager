//! 메일함: 메일 서버의 읽음 · 별표 · 옮긴 메일을 맞추고, 앱에서 바꾼 것을 서버에 반영한다.

use std::sync::Arc;

use chrono::Duration;
use tting_task_manager_collect::fake::{FakeHttp, FakeMailbox, FakeTokens};
use tting_task_manager_collect::mailbox::{self, Label, MarkArgs, Was, adopt, mark};
use tting_task_manager_collect::{CollectEnv, SentArgs, collect_all, record_sent};
use tting_task_manager_mail::{Addr, Place as On};
use tting_task_manager_store::items::{self, NewItem};
use tting_task_manager_store::mails::{
    self, Category, MailBox, Place, Thread, ThreadQuery, threads,
};
use tting_task_manager_testkit::TestStore;

const CONFIG: &str = r#"
people:
  - {handle: me, name: 나, me: true, email: me@acme.com}
vaults:
  work: {default: true}
connections:
  naver: {name: 회사, provider: naver, setup: app_password, username: me}
accounts:
  work_imap: {source: imap, connection: naver, provider: naver, method: password, vault: work, username: me, server: "imap.naver.com:993"}
  work_smtp: {source: smtp, connection: naver, provider: naver, method: password, vault: work, username: me, server: "smtp.naver.com:465"}
"#;

/// 두 번째 받은편지함.
const HOME: &str = r#"  xhome_imap: {source: imap, provider: naver, method: password, vault: work, username: mine, server: "imap.naver.com:993"}
"#;

fn mail(id: &str, from: &str, subject: &str, hours_ago: i64, extra: &str) -> String {
    let date = (chrono::Utc::now() - Duration::hours(hours_ago)).to_rfc2822();
    format!(
        "Message-ID: <{id}>\r\nFrom: {from}\r\nTo: me@acme.com\r\nSubject: {subject}\r\nDate: {date}\r\n{extra}Content-Type: text/plain; charset=utf-8\r\n\r\n본문 {subject}\r\n"
    )
}

struct Rig {
    db: TestStore,
    mailbox: Arc<FakeMailbox>,
    env: CollectEnv,
}

async fn rig(mailbox: FakeMailbox) -> Rig {
    rig_with(mailbox, CONFIG).await
}

async fn rig_with(mailbox: FakeMailbox, config: &str) -> Rig {
    let db = tting_task_manager_testkit::sqlite(tting_task_manager_db::DbFile::Memory).await;
    let mailbox = Arc::new(mailbox);
    let env = CollectEnv {
        store: db.store.clone(),
        config: serde_yaml::from_str(config).unwrap(),
        http: Arc::new(FakeHttp::default()),
        tokens: Arc::new(
            FakeTokens::default()
                .with("work_imap", "app-password")
                .with("xhome_imap", "app-password"),
        ),
        mailbox: mailbox.clone(),
        feeds: Arc::new(tting_task_manager_feed::LiveFeeds::loopback()),
        kakaotalk: Arc::new(tting_task_manager_kakaotalk::fake::Fake::default()),
        teams: Arc::new(tting_task_manager_teams::fake::Fake::default()),
        chats: Arc::new(tting_task_manager_chats::fake::Fake::default()),
    };
    Rig { db, mailbox, env }
}

impl Rig {
    async fn collect(&self) {
        let reps = collect_all(&self.env, Some("imap")).await.unwrap();
        assert_eq!(reps[0].status, "ok", "{:?}", reps[0].note);
    }
    async fn list(&self, mailbox: MailBox) -> Vec<Thread> {
        self.query(ThreadQuery {
            mailbox,
            ..Default::default()
        })
        .await
    }
    async fn query(&self, q: ThreadQuery) -> Vec<Thread> {
        let q = ThreadQuery { limit: 50, ..q };
        threads(&self.db.store, q).await.unwrap().0
    }
    async fn mark(&self, t: &Thread, a: MarkArgs) -> tting_task_manager_base::AppResult<Vec<Was>> {
        let ids = t.ids.clone();
        Ok(mark(&self.env, &MarkArgs { ids, ..a }).await?.was)
    }
}

fn titles(t: &[Thread]) -> Vec<&str> {
    t.iter().filter_map(|t| t.title.as_deref()).collect()
}

fn to(place: Place) -> MarkArgs {
    MarkArgs {
        place: Some(place),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_reply_joins_the_conversation_it_answers() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let ask = mail("q1@a", "Bob <bob@a.com>", "견적 요청", 9, "");
    r.mailbox.deliver(&ask);
    r.collect().await;
    let me = Addr {
        name: None,
        email: "me@acme.com".into(),
    };
    let bob = Addr {
        name: Some("Bob".into()),
        email: "bob@a.com".into(),
    };
    let sent = SentArgs {
        account: "work_smtp".into(),
        id: "r1@me".into(),
        from: me,
        to: vec![bob],
        cc: vec![],
        bcc: vec![],
        subject: "Re: 견적 요청".into(),
        text: "보내 드립니다".into(),
        message_id: Some("r1@me".into()),
        references: vec!["q1@a".into()],
        at: chrono::Utc::now(),
    };
    record_sent(&r.env, sent).await.unwrap();

    let got = r.list(MailBox::Inbox).await;
    assert_eq!((got.len(), got[0].ids.len()), (1, 2));
    assert_eq!(got[0].account, "work_imap");
    assert_eq!(got[0].snippet.as_deref(), Some("보내 드립니다"));
    assert!(got[0].people.iter().any(|p| p.me));
    // 보낸 메일은 받은편지함에 없다고 해서 옮긴 것으로 보지 않는다.
    r.collect().await;
    r.mark(&got[0], to(Place::Archive)).await.unwrap();
    let archived = r.list(MailBox::All).await;
    assert_eq!(
        (archived[0].ids.len(), archived[0].place),
        (2, Place::Archive)
    );
    assert!(r.list(MailBox::Inbox).await.is_empty());
}

#[tokio::test]
async fn threads_categories_and_unread() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let m = &r.mailbox;
    m.deliver(&mail("q1@a", "Bob <bob@a.com>", "견적 요청", 9, ""));
    let refs = "In-Reply-To: <q1@a>\r\n";
    m.deliver(&mail("q2@a", "Dana <dana@a.com>", "Re: 견적 요청", 2, refs));
    let list = "List-Id: <weekly.news.example>\r\nList-Unsubscribe: <mailto:u@n.example>\r\n";
    m.deliver(&mail("n1@n", "news@n.example", "주간 소식", 5, list));
    let auto = "Auto-Submitted: auto-generated\r\n";
    m.deliver(&mail("a1@g", "bot@g.example", "빌드 실패", 1, auto));
    m.edit(3, |h| h.seen = true);
    r.collect().await;

    let all = r.list(MailBox::Inbox).await;
    assert_eq!(titles(&all), ["빌드 실패", "견적 요청", "주간 소식"]);
    let q = &all[1];
    assert_eq!(q.ids.len(), 2, "References 없는 답장도 한 스레드");
    let names: Vec<_> = q.people.iter().filter_map(|p| p.name.as_deref()).collect();
    assert_eq!(names, ["Bob", "Dana"]);
    assert_eq!((q.unread.len(), all[2].unread.len()), (2, 0));
    assert_eq!(q.last, q.ids[1]);
    assert_eq!(q.snippet.as_deref(), Some("본문 Re: 견적 요청"));
    for (category, title) in [
        (Category::People, "견적 요청"),
        (Category::News, "주간 소식"),
        (Category::Notices, "빌드 실패"),
    ] {
        let hit = ThreadQuery {
            category: Some(category),
            ..Default::default()
        };
        assert_eq!(titles(&r.query(hit).await), [title]);
    }
    let n = mails::unread(&r.db.store).await.unwrap();
    let n: Vec<_> = n.iter().map(|u| (u.category, u.threads)).collect();
    assert_eq!(n, [(Category::People, 1), (Category::Notices, 1)]);

    let open = mails::thread(&r.db.store, &q.ids[0]).await.unwrap();
    assert_eq!(open.len(), 2);
    assert!(open[0].at < open[1].at, "오래된 것부터");

    let found = ThreadQuery {
        q: Some("DANA".into()),
        ..Default::default()
    };
    assert_eq!(titles(&r.query(found).await), ["견적 요청"]);
    r.mark(
        &all[2],
        MarkArgs {
            flagged: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let either = ThreadQuery {
        unread: true,
        starred: true,
        ..Default::default()
    };
    assert_eq!(r.query(either).await.len(), 3, "켠 것끼리는 또는");
    let starred = ThreadQuery {
        starred: true,
        ..Default::default()
    };
    assert_eq!(titles(&r.query(starred).await), ["주간 소식"]);
    let reading = ThreadQuery {
        starred: true,
        keep: vec![q.ids[0].clone()],
        ..Default::default()
    };
    assert_eq!(
        titles(&r.query(reading).await),
        ["견적 요청", "주간 소식"],
        "읽는 중인 스레드는 거르기에 걸리지 않아도 남는다"
    );
}

#[tokio::test]
async fn changes_go_to_the_server_and_come_back() {
    let r = rig(FakeMailbox::new("app-password")).await;
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.mailbox.deliver(&mail("m2@a", "bob@a.com", "둘", 2, ""));
    r.collect().await;
    let one = r.list(MailBox::Inbox).await.remove(1);
    assert_eq!(one.title.as_deref(), Some("하나"));

    let both = MarkArgs {
        seen: Some(true),
        flagged: Some(true),
        ..Default::default()
    };
    r.mark(&one, both).await.unwrap();
    assert_eq!(
        r.mailbox.seen_as()[0],
        ("하나".into(), On::Inbox, true, true)
    );

    for (place, on, mailbox) in [
        (Place::Archive, On::Archive, MailBox::All),
        (Place::Trash, On::Trash, MailBox::Trash),
    ] {
        r.mark(&one, to(place)).await.unwrap();
        assert_eq!(r.mailbox.seen_as()[0].1, on);
        assert_eq!(titles(&r.list(MailBox::Inbox).await), ["둘"]);
        assert!(titles(&r.list(mailbox).await).contains(&"하나"));
        r.collect().await;
        assert_eq!(
            titles(&r.list(MailBox::Inbox).await),
            ["둘"],
            "수집이 되돌리지 않는다"
        );
        // 실행 취소
        r.mark(&one, to(Place::Inbox)).await.unwrap();
        assert_eq!(r.mailbox.seen_as()[0].1, On::Inbox);
        r.collect().await;
        let back = r.list(MailBox::Inbox).await;
        assert_eq!(titles(&back), ["둘", "하나"]);
        assert!(
            back[1].flagged && back[1].unread.is_empty(),
            "표시는 그대로"
        );
    }
    assert!(titles(&r.list(MailBox::Trash).await).is_empty());
}

#[tokio::test]
async fn follows_what_other_apps_did() {
    let r = rig(FakeMailbox::new("app-password")).await;
    for (i, t) in ["하나", "둘", "셋"].iter().enumerate() {
        let id = format!("m{i}@a");
        r.mailbox
            .deliver(&mail(&id, "bob@a.com", t, 9 - i as i64, ""));
    }
    r.collect().await;
    r.mailbox.edit(1, |h| h.place = On::Archive);
    r.mailbox.edit(2, |h| (h.seen, h.flagged) = (true, true));
    r.collect().await;
    let now = r.list(MailBox::Inbox).await;
    assert_eq!(titles(&now), ["셋", "둘"]);
    assert!(now[1].flagged && now[1].unread.is_empty() && !now[0].unread.is_empty());
    let all = r.list(MailBox::All).await;
    assert_eq!(titles(&all), ["셋", "둘", "하나"], "전체 메일에는 남는다");
    assert_eq!(all[2].place, Place::Archive, "어디로 갔는지 찾는다");
    r.mark(&all[2], to(Place::Inbox)).await.unwrap();
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["셋", "둘", "하나"]);
    r.mark(&all[2], to(Place::Archive)).await.unwrap();

    // 서버가 번호를 새로 매겨도 같은 메일을 찾는다
    r.mailbox.renumber();
    r.collect().await;
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["셋", "둘"]);
    let two = r.list(MailBox::Inbox).await.remove(1);
    r.mark(
        &two,
        MarkArgs {
            seen: Some(false),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let seen: Vec<bool> = r.mailbox.seen_as().iter().map(|m| m.2).collect();
    assert_eq!(seen, [false, false, false]);
}

#[tokio::test]
async fn servers_without_an_archive_and_mail_from_other_sources() {
    let mut fake = FakeMailbox::new("app-password");
    fake.no_archive = true;
    let r = rig(fake).await;
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.collect().await;
    let one = r.list(MailBox::Inbox).await.remove(0);
    let e = r.mark(&one, to(Place::Archive)).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.mail_no_archive"));
    assert_eq!(
        titles(&r.list(MailBox::Inbox).await),
        ["하나"],
        "그대로 둔다"
    );

    // 표시를 맞추지 않는 연결의 메일은 읽은 것으로 보고, 표시는 앱에만 남는다
    let other = NewItem {
        kind: "mail".into(),
        title: Some("옛 메일".into()),
        source: "outlook".into(),
        source_id: "o-1".into(),
        account: Some("old_outlook".into()),
        meta: serde_json::json!({"from": {"email": "x@o.com"}}),
        ..Default::default()
    };
    items::upsert_item(&r.db.store, other).await.unwrap();
    let rows = r.list(MailBox::Inbox).await;
    let old = rows.iter().find(|t| t.account == "old_outlook").unwrap();
    assert!(old.unread.is_empty());
    let unread = MarkArgs {
        seen: Some(false),
        ..Default::default()
    };
    r.mark(old, unread).await.unwrap();
    let rows = r.list(MailBox::Inbox).await;
    assert!(
        rows.iter()
            .any(|t| t.account == "old_outlook" && !t.unread.is_empty())
    );
}

/// 이 앱의 실행 취소: 옮긴 것만 있던 곳으로.
async fn undo(r: &Rig, was: Vec<Was>) {
    for w in was {
        let a = MarkArgs {
            ids: w.ids,
            folder: w.folder,
            snooze: w.snooze.map(Some),
            ..to(w.place)
        };
        mark(&r.env, &a).await.unwrap();
    }
}

#[tokio::test]
async fn undo_brings_back_only_what_moved() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let refs = "In-Reply-To: <q1@a>\r\n";
    for (id, h, extra) in [("q1@a", 9, ""), ("q2@a", 5, refs), ("q3@a", 2, refs)] {
        r.mailbox.deliver(&mail(id, "bob@a.com", id, h, extra));
    }
    r.collect().await;
    let t = r.list(MailBox::Inbox).await.remove(0);
    let one = |i: usize, p| MarkArgs {
        ids: vec![t.ids[i].clone()],
        ..to(p)
    };
    mark(&r.env, &one(0, Place::Archive)).await.unwrap();
    mark(&r.env, &one(1, Place::Trash)).await.unwrap();
    let before = r.mailbox.seen_as();

    let was = r.mark(&t, to(Place::Archive)).await.unwrap();
    let from = |place, i: usize| Was {
        place,
        folder: None,
        snooze: None,
        ids: vec![t.ids[i].clone()],
    };
    assert_eq!(was, [from(Place::Inbox, 2), from(Place::Trash, 1)]);
    undo(&r, was).await;
    assert_eq!(r.mailbox.seen_as(), before);
    let again = r.mark(&t, to(Place::Trash)).await.unwrap();
    assert_eq!(again, [from(Place::Inbox, 2), from(Place::Archive, 0)]);
}

/// 수집하기 전에 다른 앱이 옮긴 메일은 찾아서 고친다.
#[tokio::test]
async fn mail_that_another_app_moved_is_found() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let refs = "In-Reply-To: <q1@a>\r\n";
    r.mailbox.deliver(&mail("q1@a", "bob@a.com", "질문", 9, ""));
    r.mailbox.deliver(&mail("q2@a", "bob@a.com", "답", 5, refs));
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.mailbox.deliver(&mail("m2@a", "bob@a.com", "둘", 2, ""));
    r.collect().await;
    let all = r.list(MailBox::Inbox).await;
    let (two, one, q) = (&all[0], &all[1], &all[2]);

    r.mailbox.edit(3, |h| h.place = On::Trash);
    let was = r.mark(one, to(Place::Archive)).await.unwrap();
    assert_eq!(r.mailbox.seen_as()[2].1, On::Archive);
    let from = |place, ids: &[String]| Was {
        place,
        folder: None,
        snooze: None,
        ids: ids.to_vec(),
    };
    assert_eq!(was, [from(Place::Trash, &one.ids)], "있던 곳은 휴지통이다");

    // 이미 가 있으면 되돌릴 것이 없을 뿐 오류가 아니다.
    r.mailbox.edit(4, |h| h.place = On::Trash);
    assert_eq!(r.mark(two, to(Place::Trash)).await.unwrap(), []);
    assert_eq!(titles(&r.list(MailBox::Trash).await), ["둘"]);

    // 스레드의 한 통만 지워졌으면 나머지는 옮긴다.
    r.mailbox.held.lock().unwrap().remove(0);
    let read = MarkArgs {
        seen: Some(true),
        ..Default::default()
    };
    assert_eq!(r.mark(q, read).await.unwrap(), []);
    let now = r.list(MailBox::Inbox).await.remove(0);
    assert!(now.unread.is_empty(), "읽음은 앱에 남는다");
    let was = r.mark(q, to(Place::Trash)).await.unwrap();
    assert_eq!(was, [from(Place::Inbox, &q.ids[1..])]);

    // 서버에서 아예 지운 메일만 남았다.
    let gone = MarkArgs {
        ids: vec![q.ids[0].clone()],
        ..to(Place::Trash)
    };
    let e = mark(&r.env, &gone).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.mail_moved_away"));
}

/// 같은 메일을 두 계정이 받으면 번호는 계정마다 다르다.
#[tokio::test]
async fn numbers_of_one_account_are_not_used_in_another() {
    let config = format!("{CONFIG}{HOME}");
    for sync_first in [false, true] {
        let r = rig_with(FakeMailbox::new("app-password"), &config).await;
        let shared = mail("s1@a", "bob@a.com", "함께 받은 메일", 5, "");
        let own = mail("o1@a", "bob@a.com", "집에만 온 메일", 3, "");
        r.mailbox.deliver_to("me", &shared);
        r.collect().await;
        r.mailbox.deliver_to("mine", &own);
        r.mailbox.deliver_to("mine", &shared);
        // 집 계정이 이 메일을 모았지만 번호는 아직 맞추지 못했다.
        let taken = NewItem {
            kind: "mail".into(),
            title: Some("함께 받은 메일".into()),
            source: "imap".into(),
            source_id: "s1@a".into(),
            account: Some("xhome_imap".into()),
            meta: serde_json::json!({"from": {"email": "bob@a.com"}, "message_id": "s1@a"}),
            ..Default::default()
        };
        let up = items::upsert_item(&r.db.store, taken).await.unwrap();
        if sync_first {
            r.mailbox.held.lock().unwrap()[1].flagged = true;
            r.collect().await;
            let starred: Vec<bool> = r
                .list(MailBox::Inbox)
                .await
                .iter()
                .map(|t| t.flagged)
                .collect();
            assert_eq!(starred, [true, false], "옆 메일의 별표가 옮지 않는다");
        }
        let a = MarkArgs {
            ids: vec![up.item.id],
            ..to(Place::Archive)
        };
        assert_eq!(mark(&r.env, &a).await.unwrap().was.len(), 1);
        let places: Vec<On> = r.mailbox.seen_as().into_iter().map(|m| m.1).collect();
        assert_eq!(places, [On::Inbox, On::Inbox, On::Archive]);
        r.collect().await;
        assert_eq!(titles(&r.list(MailBox::Inbox).await), ["집에만 온 메일"]);
    }
}

#[tokio::test]
async fn two_copies_are_one_mail() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let raw = mail("m1@a", "bob@a.com", "하나", 3, "");
    r.mailbox.deliver(&raw);
    r.mailbox.deliver(&raw);
    r.mailbox.edit(1, |h| (h.seen, h.flagged) = (true, true));
    r.collect().await;
    let one = r.list(MailBox::Inbox).await.remove(0);
    assert_eq!((one.unread.len(), one.flagged), (1, true));
    let was = r.mark(&one, to(Place::Archive)).await.unwrap();
    let on: Vec<On> = r.mailbox.seen_as().into_iter().map(|m| m.1).collect();
    assert_eq!(on, [On::Archive, On::Archive]);
    r.collect().await;
    assert!(r.list(MailBox::Inbox).await.is_empty());
    undo(&r, was).await;
    r.collect().await;
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["하나"]);
}

/// Message-ID 가 없거나, 모을 때 그 안의 비밀값이 가려진 메일.
#[tokio::test]
async fn mail_without_a_usable_message_id() {
    for no_new_uids in [false, true] {
        let mut fake = FakeMailbox::new("app-password");
        fake.no_new_uids = no_new_uids;
        let r = rig(fake).await;
        let raw = mail("x", "bob@a.com", "이름 없음", 3, "").replace("Message-ID: <x>\r\n", "");
        r.mailbox.deliver(&raw);
        r.collect().await;
        let t = r.list(MailBox::Inbox).await.remove(0);
        let was = r.mark(&t, to(Place::Archive)).await.unwrap();
        assert_eq!(r.mailbox.seen_as()[0].1, On::Archive);
        if no_new_uids {
            let e = r.mark(&t, to(Place::Inbox)).await.unwrap_err();
            assert_eq!(e.key(), Some("server.error.mail_moved_away"));
        } else {
            undo(&r, was).await;
            assert_eq!(r.mailbox.seen_as()[0].1, On::Inbox);
            // 되돌아온 메일은 새 번호를 받지만 새 메일이 아니다.
            r.collect().await;
            let now = r.list(MailBox::All).await;
            assert_eq!(now.len(), 1);
            assert_eq!((&now[0].ids, now[0].place), (&t.ids, Place::Inbox));
        }
    }

    let mut fake = FakeMailbox::new("app-password");
    fake.no_new_uids = true;
    let r = rig(fake).await;
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.collect().await;
    let hidden = NewItem {
        kind: "mail".into(),
        title: Some("하나".into()),
        source: "imap".into(),
        source_id: "m1@a".into(),
        account: Some("work_imap".into()),
        meta: serde_json::json!({"from": {"email": "bob@a.com"}, "message_id": "[가림]"}),
        ..Default::default()
    };
    items::upsert_item(&r.db.store, hidden).await.unwrap();
    let t = r.list(MailBox::Inbox).await.remove(0);
    let was = r.mark(&t, to(Place::Archive)).await.unwrap();
    undo(&r, was).await;
    r.collect().await;
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["하나"]);
}

/// Gmail · Outlook 은 같은 메일을 다시 받을 때 표시도 받는다. 앱에서 바꾼 표시는 서버의 값이 바뀔 때까지 남는다.
#[tokio::test]
async fn marks_that_come_with_the_mail() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let other = NewItem {
        kind: "mail".into(),
        title: Some("구글 메일".into()),
        source: "gmail".into(),
        source_id: "g-1".into(),
        account: Some("google".into()),
        meta: serde_json::json!({"from": {"email": "x@o.com"}}),
        ..Default::default()
    };
    let id = items::upsert_item(&r.db.store, other)
        .await
        .unwrap()
        .item
        .id;
    let now = async || {
        let t = r.list(MailBox::Inbox).await.remove(0);
        (t.unread.is_empty(), t.flagged)
    };
    let set = async |seen: bool| {
        let a = MarkArgs {
            ids: vec![id.clone()],
            seen: Some(seen),
            ..Default::default()
        };
        mark(&r.env, &a).await.unwrap();
    };
    let start = async |seen, flagged| mails::start(&r.db.store, &id, seen, flagged).await.unwrap();
    start(false, false).await;
    assert_eq!(now().await, (false, false));
    set(true).await;
    start(false, false).await;
    assert_eq!(now().await, (true, false), "앱에서 읽은 것은 남는다");
    start(true, true).await;
    assert_eq!(now().await, (true, true));
    set(false).await;
    start(true, false).await;
    assert_eq!(now().await, (false, false), "바뀐 별표만 따른다");
}

fn sent_here(id: &str) -> SentArgs {
    let addr = |email: &str| Addr {
        name: None,
        email: email.into(),
    };
    SentArgs {
        account: "work_smtp".into(),
        id: id.into(),
        from: addr("me@acme.com"),
        to: vec![addr("bob@a.com")],
        cc: vec![],
        bcc: vec![addr("boss@acme.com")],
        subject: format!("보냄 {id}"),
        text: "본문".into(),
        message_id: Some(id.into()),
        references: vec![],
        at: chrono::Utc::now(),
    }
}

#[tokio::test]
async fn sent_mail_of_other_apps_is_in_the_sent_box() {
    let r = rig(FakeMailbox::new("app-password")).await;
    r.mailbox
        .deliver(&mail("q1@a", "Bob <bob@a.com>", "견적 요청", 9, ""));
    let me = "나 <me@acme.com>";
    let reply = "In-Reply-To: <q1@a>\r\nBcc: boss@acme.com\r\n";
    let sent = |id: &str, title: &str, h, extra: &str| {
        r.mailbox.file(On::Sent, &mail(id, me, title, h, extra));
    };
    sent("r1@phone", "Re: 견적 요청", 5, reply);
    // 이 앱에서 보낸 메일도 서버의 보낸 메일 폴더에 들어간다.
    record_sent(&r.env, sent_here("here@me")).await.unwrap();
    sent("here@me", "보냄 here@me", 0, "");
    // 나에게 보낸 메일은 받은편지함에도 있다.
    sent("self@me", "메모", 3, "");
    r.mailbox.deliver(&mail("self@me", me, "메모", 3, ""));
    r.collect().await;
    r.collect().await;

    let got = r.list(MailBox::Sent).await;
    assert_eq!(titles(&got), ["보냄 here@me", "메모", "견적 요청"]);
    assert_eq!(got[0].to[0]["email"], "bob@a.com");
    assert_eq!(got[1].ids.len(), 1, "나에게 보낸 메일은 한 통으로 보인다");
    let q = &got[2];
    assert_eq!((q.ids.len(), &q.id), (2, &q.ids[1]), "내 답장을 보인다");
    let open = mails::thread(&r.db.store, &q.id).await.unwrap();
    assert!(!open[0].sent && open[1].sent);
    assert_eq!(open[1].bcc[0]["email"], "boss@acme.com");
    let inbox = r.list(MailBox::Inbox).await;
    assert_eq!(titles(&inbox), ["메모", "견적 요청"]);
    assert_eq!(inbox[1].snippet.as_deref(), Some("본문 Re: 견적 요청"));

    // 서버가 먼저 모은 메일을 앱이 다시 적지 않는다.
    sent("late@me", "보냄 late@me", 0, "");
    r.collect().await;
    record_sent(&r.env, sent_here("late@me")).await.unwrap();
    assert_eq!(r.list(MailBox::Sent).await.len(), 4);
}

/// 처음 모을 때 최근에 보낸 메일이 없어도, 다음 수집이 옛 메일을 처음부터 받아 오지 않는다.
#[tokio::test]
async fn old_sent_mail_stays_on_the_server() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let sent = |id: &str, h| {
        let m = mail(id, "나 <me@acme.com>", id, h, "");
        r.mailbox.file(On::Sent, &m);
    };
    sent("작년", 24 * 60);
    for _ in 0..3 {
        r.collect().await;
        assert_eq!(titles(&r.list(MailBox::Sent).await), [""; 0]);
    }
    sent("오늘", 0);
    r.collect().await;
    r.collect().await;
    assert_eq!(titles(&r.list(MailBox::Sent).await), ["오늘"]);
}

async fn live(r: &Rig, q: ThreadQuery) -> Vec<Thread> {
    let q = ThreadQuery { limit: 50, ..q };
    mailbox::threads(&r.env, &q).await.unwrap().0
}

fn spam() -> ThreadQuery {
    ThreadQuery {
        mailbox: MailBox::Spam,
        ..Default::default()
    }
}

fn folder(name: &str) -> ThreadQuery {
    ThreadQuery {
        mailbox: MailBox::Folder,
        account: Some("work_imap".into()),
        folder: Some(name.into()),
        ..Default::default()
    }
}

#[tokio::test]
async fn spam_is_read_from_the_server_and_not_kept() {
    let config = format!("{CONFIG}{HOME}");
    let r = rig_with(FakeMailbox::new("app-password"), &config).await;
    r.mailbox
        .deliver_to("me", &mail("m1@a", "ad@a.com", "광고", 3, ""));
    r.mailbox
        .file(On::Spam, &mail("s1@a", "x@a.com", "당첨", 9, ""));
    r.collect().await;
    let ad = r.list(MailBox::Inbox).await.remove(0);
    let was = r.mark(&ad, to(Place::Spam)).await.unwrap();
    assert!(r.list(MailBox::Inbox).await.is_empty() && r.list(MailBox::All).await.is_empty());
    let got = live(&r, spam()).await;
    assert_eq!(titles(&got), ["광고", "당첨", "당첨"], "두 계정의 스팸함");
    assert_eq!(got[0].id, ad.id, "모아 둔 메일은 그 id 를 쓴다");
    assert!(got[1].id.starts_with('@') && got[1].place == Place::Spam);
    let one = ThreadQuery {
        accounts: vec!["work_imap".into()],
        ..spam()
    };
    assert_eq!(titles(&live(&r, one).await), ["광고", "당첨"]);
    undo(&r, was).await;
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["광고"]);

    // 스팸이 아니면 받은편지함으로 가서, 다음에 모인다.
    let prize = got
        .into_iter()
        .find(|t| t.account == "work_imap" && t.id.starts_with('@'));
    let was = r.mark(&prize.unwrap(), to(Place::Inbox)).await.unwrap();
    assert_eq!(was[0].place, Place::Spam);
    assert_eq!(r.mailbox.seen_as()[1].1, On::Inbox);
    undo(&r, was).await;
    assert_eq!(r.mailbox.seen_as()[1].1, On::Spam);
}

#[tokio::test]
async fn folders_of_the_user() {
    let fake = FakeMailbox::new("app-password");
    *fake.folders.lock().unwrap() = vec!["거래처".into()];
    let r = rig(fake).await;
    let refs = "In-Reply-To: <old@a>\r\n";
    let at = On::Folder("거래처".into());
    r.mailbox.file(
        at.clone(),
        &mail("old@a", "bob@a.com", "예전 견적", 2000, ""),
    );
    r.mailbox
        .deliver(&mail("m1@a", "bob@a.com", "Re: 예전 견적", 3, refs));
    r.collect().await;
    let t = r.list(MailBox::Inbox).await.remove(0);
    let move_to = |name: &str| MarkArgs {
        folder: Some(name.into()),
        ..to(Place::Folder)
    };
    let was = r.mark(&t, move_to("거래처")).await.unwrap();
    assert_eq!(r.mailbox.seen_as()[1].1, at);
    let got = live(&r, folder("거래처")).await;
    assert_eq!(
        (got.len(), got[0].ids.len()),
        (1, 2),
        "모아 두지 않은 옛 메일까지"
    );
    assert_eq!(got[0].folder.as_deref(), Some("거래처"));
    let all = r.list(MailBox::All).await.remove(0);
    assert_eq!(
        (all.place, all.folder.as_deref()),
        (Place::Folder, Some("거래처"))
    );

    // 폴더에서 연 스레드는 두 통 모두 보인다.
    let from = Some(("work_imap".to_string(), at.clone()));
    let open = mailbox::thread(&r.env, &got[0].id, from).await.unwrap();
    assert_eq!(open.len(), 2);
    assert!(open[0].id.starts_with('@') && open[1].id == t.id);

    // 옛 메일을 버렸다가 되돌린다.
    let old = MarkArgs {
        ids: vec![open[0].id.clone()],
        ..to(Place::Trash)
    };
    let gone = mark(&r.env, &old).await.unwrap().was;
    assert_eq!(gone[0].folder.as_deref(), Some("거래처"));
    assert_eq!(r.mailbox.seen_as()[0].1, On::Trash);
    undo(&r, gone).await;
    assert_eq!(r.mailbox.seen_as()[0].1, at);

    undo(&r, was).await;
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["Re: 예전 견적"]);
    let e = r.mark(&t, move_to("없음")).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.mail_no_folder"));

    // 다른 앱이 폴더로 옮긴 메일.
    r.mailbox.held.lock().unwrap()[1].place = at.clone();
    r.collect().await;
    let all = r.list(MailBox::All).await.remove(0);
    assert_eq!(
        (all.place, all.folder.as_deref()),
        (Place::Folder, Some("거래처"))
    );
}

#[tokio::test]
async fn labels_of_gmail() {
    let mut fake = FakeMailbox::new("app-password");
    fake.gmail = true;
    *fake.folders.lock().unwrap() = vec!["중요".into(), "청구".into()];
    let r = rig(fake).await;
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.mailbox.file(
        On::Archive,
        &mail("old@a", "bob@a.com", "옛 청구서", 2000, ""),
    );
    r.mailbox.edit(2, |h| _ = h.labels.insert("청구".into()));
    r.mailbox.edit(1, |h| _ = h.labels.insert("중요".into()));
    r.collect().await;
    let one = r.list(MailBox::Inbox).await.remove(0);
    assert_eq!(one.labels, ["중요"]);
    let label = |t: &Thread, name: &str, on| MarkArgs {
        ids: t.ids.clone(),
        label: Some(Label {
            name: name.into(),
            on,
        }),
        ..Default::default()
    };
    let done = mark(&r.env, &label(&one, "청구", true)).await.unwrap();
    assert_eq!((done.was.len(), done.labeled), (0, one.ids.clone()));
    let again = mark(&r.env, &label(&one, "청구", true)).await.unwrap();
    assert!(
        again.labeled.is_empty(),
        "이미 붙어 있으면 되돌릴 것이 없다"
    );
    let got = live(&r, folder("청구")).await;
    assert_eq!(titles(&got), ["하나", "옛 청구서"]);
    assert_eq!((got[0].place, got[1].place), (Place::Inbox, Place::Archive));
    assert_eq!(got[0].labels, ["중요", "청구"]);

    // 보관하면 라벨은 그대로고, 라벨 폴더에서 받은편지함으로 되돌릴 수 있다.
    let old = &got[1];
    let was = r.mark(old, to(Place::Inbox)).await.unwrap();
    assert_eq!((was[0].place, &was[0].ids), (Place::Archive, &old.ids));
    assert_eq!(r.mailbox.seen_as()[1].1, On::Inbox);
    undo(&r, was).await;
    assert_eq!(r.mailbox.seen_as()[1].1, On::Archive);

    // 보고 있는 라벨을 뗐다가 다시 붙인다.
    let off = mark(&r.env, &label(old, "청구", false)).await.unwrap();
    assert_eq!(titles(&live(&r, folder("청구")).await), ["하나"]);
    let back = MarkArgs {
        ids: off.labeled,
        ..label(old, "청구", true)
    };
    mark(&r.env, &back).await.unwrap();
    assert_eq!(
        titles(&live(&r, folder("청구")).await),
        ["하나", "옛 청구서"]
    );

    // 할 일로 만들려면 원문으로 들인다.
    let id = adopt(&r.env, &old.id).await.unwrap();
    assert_eq!(adopt(&r.env, &old.id).await.unwrap(), id);
    let kept = r.list(MailBox::All).await;
    let kept = kept.iter().find(|t| t.id == id).unwrap();
    assert_eq!(
        (kept.place, &kept.labels[..]),
        (Place::Archive, &["청구".to_string()][..])
    );
    assert_eq!(live(&r, folder("청구")).await[1].id, id);
}

#[tokio::test]
async fn labels_need_gmail() {
    let r = rig(FakeMailbox::new("app-password")).await;
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.collect().await;
    let one = r.list(MailBox::Inbox).await.remove(0);
    let a = MarkArgs {
        label: Some(Label {
            name: "청구".into(),
            on: true,
        }),
        ..Default::default()
    };
    let e = r.mark(&one, a).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.mail_no_labels"));
}

#[tokio::test]
async fn snoozed_mail_comes_back() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let refs = "In-Reply-To: <q1@a>\r\n";
    r.mailbox
        .deliver(&mail("q1@a", "Bob <bob@a.com>", "견적", 9, ""));
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.collect().await;
    let q = r.list(MailBox::Inbox).await.remove(1);
    let later = chrono::Utc::now() + Duration::hours(1);
    let snooze = |at| MarkArgs {
        snooze: Some(at),
        ..Default::default()
    };
    r.mark(&q, snooze(Some(later))).await.unwrap();
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["하나"]);
    assert_eq!(mails::unread(&r.db.store).await.unwrap()[0].threads, 1);
    let asleep = r.list(MailBox::Snoozed).await;
    assert_eq!(
        asleep[0].snoozed_until.map(|t| t.timestamp()),
        Some(later.timestamp())
    );
    r.collect().await;
    assert_eq!(
        r.list(MailBox::Snoozed).await.len(),
        1,
        "수집이 깨우지 않는다"
    );

    // 보관했다가 되돌리면 다시 알림도 돌아온다.
    let was = r.mark(&q, to(Place::Archive)).await.unwrap();
    assert!(r.list(MailBox::Snoozed).await.is_empty());
    undo(&r, was).await;
    assert_eq!(r.list(MailBox::Snoozed).await.len(), 1);

    // 때가 되면 맨 위로 돌아온다.
    assert!(
        mails::wake(&r.db.store, chrono::Utc::now())
            .await
            .unwrap()
            .is_empty()
    );
    let woken = mails::wake(&r.db.store, later).await.unwrap();
    assert_eq!(
        (woken[0].title.as_deref(), woken[0].from.as_deref()),
        (Some("견적"), Some("Bob"))
    );
    let now = r.list(MailBox::Inbox).await;
    assert_eq!(titles(&now), ["견적", "하나"]);
    assert!(now[0].returned_at.is_some() && now[0].snoozed_until.is_none());

    // 그사이 답장이 오면 바로 돌아오고, 때가 되어도 다시 알리지 않는다.
    r.mark(&q, snooze(Some(later))).await.unwrap();
    r.mailbox
        .deliver(&mail("q2@a", "bob@a.com", "Re: 견적", 1, refs));
    r.collect().await;
    assert_eq!(titles(&r.list(MailBox::Inbox).await), ["견적", "하나"]);
    assert!(mails::wake(&r.db.store, later).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_profile_shows_only_its_accounts() {
    let config = format!("{CONFIG}{HOME}");
    let r = rig_with(FakeMailbox::new("app-password"), &config).await;
    r.mailbox
        .deliver_to("me", &mail("w1@a", "bob@a.com", "회사 일", 3, ""));
    r.mailbox
        .deliver_to("mine", &mail("h1@a", "mom@h.com", "집안일", 2, ""));
    r.collect().await;
    let of = |accounts: &[&str]| ThreadQuery {
        accounts: accounts.iter().map(ToString::to_string).collect(),
        ..Default::default()
    };
    assert_eq!(titles(&r.query(of(&["xhome_imap"])).await), ["집안일"]);
    assert_eq!(r.query(of(&["xhome_imap", "work_imap"])).await.len(), 2);
    assert_eq!(r.query(of(&[])).await.len(), 2);
}
