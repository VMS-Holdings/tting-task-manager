//! 메일함: 메일 서버의 읽음 · 별표 · 옮긴 메일을 맞추고, 앱에서 바꾼 것을 서버에 반영한다.

use std::sync::Arc;

use chrono::Duration;
use tting_task_manager_collect::fake::{FakeHttp, FakeMailbox, FakeTokens};
use tting_task_manager_collect::mailbox::{MarkArgs, Was, mark};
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
        mark(&self.env, &MarkArgs { ids, ..a }).await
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
    assert_eq!(all[2].place, Place::Gone);
    let e = r.mark(&all[2], to(Place::Trash)).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.mail_moved_away"));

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
        ids: vec![t.ids[i].clone()],
    };
    assert_eq!(was, [from(Place::Inbox, 2), from(Place::Trash, 1)]);
    undo(&r, was).await;
    assert_eq!(r.mailbox.seen_as(), before);
    let again = r.mark(&t, to(Place::Trash)).await.unwrap();
    assert_eq!(again, [from(Place::Inbox, 2), from(Place::Archive, 0)]);
}

#[tokio::test]
async fn mail_that_is_not_there_is_not_reported_as_moved() {
    let r = rig(FakeMailbox::new("app-password")).await;
    let refs = "In-Reply-To: <q1@a>\r\n";
    r.mailbox.deliver(&mail("q1@a", "bob@a.com", "질문", 9, ""));
    r.mailbox.deliver(&mail("q2@a", "bob@a.com", "답", 5, refs));
    r.mailbox.deliver(&mail("m1@a", "bob@a.com", "하나", 3, ""));
    r.collect().await;
    let all = r.list(MailBox::Inbox).await;
    let (one, q) = (&all[0], &all[1]);

    // 수집하기 전에 다른 앱이 옮겼다.
    r.mailbox.edit(3, |h| h.place = On::Trash);
    let e = r.mark(one, to(Place::Archive)).await.unwrap_err();
    assert_eq!(e.key(), Some("server.error.mail_moved_away"));
    assert_eq!(r.mailbox.seen_as()[2].1, On::Trash);
    let gone = r.list(MailBox::All).await.remove(0);
    assert_eq!(
        (gone.title.as_deref(), gone.place),
        (Some("하나"), Place::Gone)
    );

    // 스레드의 한 통만 없으면 나머지는 옮긴다.
    r.mailbox.edit(1, |h| h.place = On::Archive);
    let read = MarkArgs {
        seen: Some(true),
        ..Default::default()
    };
    assert_eq!(r.mark(q, read).await.unwrap(), []);
    let now = r.list(MailBox::Inbox).await.remove(0);
    assert!(now.unread.is_empty(), "읽음은 앱에 남는다");
    let was = r.mark(q, to(Place::Trash)).await.unwrap();
    let moved = Was {
        place: Place::Inbox,
        ids: vec![q.ids[1].clone()],
    };
    assert_eq!(was, [moved]);
    let places: Vec<On> = r.mailbox.seen_as().iter().map(|m| m.1).collect();
    assert_eq!(places, [On::Archive, On::Trash, On::Trash]);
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
        assert_eq!(mark(&r.env, &a).await.unwrap().len(), 1);
        let places: Vec<On> = r.mailbox.seen_as().iter().map(|m| m.1).collect();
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
    let on: Vec<On> = r.mailbox.seen_as().iter().map(|m| m.1).collect();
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
