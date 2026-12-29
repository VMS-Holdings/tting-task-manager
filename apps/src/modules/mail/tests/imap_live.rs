//! 실제 IMAP 서버 시험(기본은 건너뜀). 받은편지함에 오늘 온 메일이 한 통 이상 있어야 한다.
//! `TTING_TASK_MANAGER_IMAP_TEST_SERVER=127.0.0.1:3143 TTING_TASK_MANAGER_IMAP_TEST_USER=.. TTING_TASK_MANAGER_IMAP_TEST_PASSWORD=.. cargo test -p tting-task-manager-mail -- --ignored`

use chrono::{Duration, Utc};
use tting_task_manager_mail::{
    Ask, Change, Changed, Key, Known, LiveMailbox, Mailbox, Mark, Next, Place, full, server,
};

fn var(k: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"))
}

#[tokio::test]
#[ignore = "needs a live IMAP server"]
async fn reads_inbox_and_resumes() {
    let srv = server(&var("TTING_TASK_MANAGER_IMAP_TEST_SERVER")).unwrap();
    let (user, pw) = (
        var("TTING_TASK_MANAGER_IMAP_TEST_USER"),
        var("TTING_TASK_MANAGER_IMAP_TEST_PASSWORD"),
    );
    let mb = LiveMailbox;
    mb.check(&srv, &user, &pw).await.unwrap();
    let e = mb.check(&srv, &user, "not-the-password").await.unwrap_err();
    assert_eq!(e.code(), "forbidden");

    let since = (Utc::now() - Duration::days(14)).date_naive();
    let batch = async |after| {
        let next = Next {
            after,
            since,
            limit: 200,
        };
        let got = mb.batch(&srv, &user, &pw, &Place::Inbox, next).await;
        got.unwrap()
    };
    let first = batch(None).await;
    assert!(!first.mails.is_empty(), "받은편지함이 비어 있다");
    let m = &first.mails[0];
    assert!(m.from.is_some() && m.message_id.is_some(), "{m:?}");
    let next = batch(Some((first.uid_validity, first.last_uid))).await;
    assert!(next.mails.is_empty(), "읽은 자리 다음만");
    assert_eq!(next.last_uid, first.last_uid);

    // 읽은 메일이 아직 없는 자리(UID 0)에서는 날짜부터 읽는다.
    let tomorrow = Next {
        after: Some((first.uid_validity, 0)),
        since: (Utc::now() + Duration::days(2)).date_naive(),
        limit: 200,
    };
    let none = mb.batch(&srv, &user, &pw, &Place::Inbox, tomorrow).await;
    assert!(none.unwrap().mails.is_empty());
}

/// 메일을 옮기고 되돌린다. 실제 메일함을 건드리지 않게 이 컴퓨터에 띄운 시험 서버에서만 돈다.
#[tokio::test]
#[ignore = "needs a live IMAP server"]
async fn marks_moves_and_brings_back() {
    let srv = server(&var("TTING_TASK_MANAGER_IMAP_TEST_SERVER")).unwrap();
    assert!(!srv.tls, "루프백 시험 서버에서만");
    let (user, pw) = (
        var("TTING_TASK_MANAGER_IMAP_TEST_USER"),
        var("TTING_TASK_MANAGER_IMAP_TEST_PASSWORD"),
    );
    let mb = LiveMailbox;
    let marks = async |known: Known| mb.marks(&srv, &user, &pw, &known).await.unwrap();
    let all = marks(Known::default()).await;
    let first = all.mails[0].clone();
    let id = first.message_id.clone().expect("Message-ID 가 있어야 한다");
    let known = Known {
        uid_validity: Some(all.uid_validity),
        first_uid: first.uid,
        uids: all.mails.iter().map(|m| m.uid).collect(),
        since: None,
    };
    let today = (Utc::now() - Duration::days(1)).date_naive();
    let recent = Known {
        since: Some(today),
        ..Known::default()
    };
    let recent = marks(recent).await.mails;
    assert!(
        !recent.is_empty() && all.mails.ends_with(&recent),
        "날짜로 찾은 첫 메일부터"
    );
    let again = marks(known.clone()).await;
    assert_eq!(again.mails.len(), all.mails.len());
    assert!(again.mails.iter().all(|m| m.message_id.is_none()));

    let key = Key {
        uids: Some((all.uid_validity, vec![first.uid])),
        message_id: Some(id.clone()),
    };
    let keys = std::slice::from_ref(&key);
    let change = async |at: Place, c| {
        let all = mb.change(&srv, &user, &pw, &at, keys, c).await.unwrap();
        all.into_iter().next().unwrap()
    };
    let done = |c: &Changed| matches!(c, Changed::Done(_) | Changed::Stayed);
    // 번호가 같아도 Message-ID 가 다르면 그 메일이 아니다.
    let other = Key {
        message_id: Some("someone-else@example.com".into()),
        ..key.clone()
    };
    let c = Change::Move(Place::Trash);
    let got = mb
        .change(&srv, &user, &pw, &Place::Inbox, &[other], c)
        .await;
    assert_eq!(got.unwrap(), [Changed::Missing]);
    assert_eq!(marks(Known::default()).await.mails.len(), all.mails.len());
    for on in [true, false] {
        assert!(done(&change(Place::Inbox, Change::Seen(on)).await));
        assert!(done(&change(Place::Inbox, Change::Flagged(on)).await));
        let m = marks(known.clone()).await.mails.remove(0);
        assert_eq!((m.uid, m.flags.seen, m.flags.flagged), (first.uid, on, on));
    }
    let raw = mb.source(&srv, &user, &pw, &Place::Inbox, &key).await;
    assert!(!full(&raw.unwrap().unwrap()).text.unwrap().is_empty());
    let m = marks(known.clone()).await.mails.remove(0);
    assert!(!m.flags.seen, "본문을 받아도 읽음이 남지 않는다");

    for place in [Place::Archive, Place::Trash] {
        assert!(done(
            &change(Place::Inbox, Change::Move(place.clone())).await
        ));
        let left = marks(Known::default()).await;
        assert!(
            left.mails
                .iter()
                .all(|m| m.message_id.as_ref() != Some(&id))
        );
        let raw = mb.source(&srv, &user, &pw, &place, &key).await.unwrap();
        assert!(raw.is_some(), "{place:?} 에서 Message-ID 로 찾는다");
        let back = change(place, Change::Move(Place::Inbox)).await;
        let now = marks(Known::default()).await;
        assert_eq!(now.mails.len(), all.mails.len());
        assert!(now.mails.iter().all(|m| m.uid != first.uid), "새 번호");
        let is_it = |m: &&Mark| m.message_id.as_ref() == Some(&id);
        let uid = now.mails.iter().find(is_it).unwrap().uid;
        assert_eq!(back, Changed::Done(Some((now.uid_validity, vec![uid]))));
        // 옛 번호를 들고 와도 Message-ID 로 같은 메일을 찾는다.
        for on in [true, false] {
            assert!(done(&change(Place::Inbox, Change::Seen(on)).await));
            let now = marks(Known::default()).await;
            let seen = now.mails.iter().filter(|m| m.flags.seen).count();
            let hit = now
                .mails
                .iter()
                .find(|m| m.message_id.as_ref() == Some(&id));
            assert_eq!((hit.unwrap().flags.seen, seen), (on, usize::from(on)));
        }
    }
}

/// 폴더를 만들어 메일을 옮기고, 목록과 Message-ID 로 찾은 뒤 되돌린다. 스팸함도 같은 길로 오간다.
#[tokio::test]
#[ignore = "needs a live IMAP server"]
async fn folders_hold_and_give_back_mail() {
    let srv = server(&var("TTING_TASK_MANAGER_IMAP_TEST_SERVER")).unwrap();
    assert!(!srv.tls, "루프백 시험 서버에서만");
    let (user, pw) = (
        var("TTING_TASK_MANAGER_IMAP_TEST_USER"),
        var("TTING_TASK_MANAGER_IMAP_TEST_PASSWORD"),
    );
    let mb = LiveMailbox;
    let name = "고객 & 계약/2026";
    let made = mb.create_folder(&srv, &user, &pw, name).await.unwrap();
    assert_eq!(made, name);
    assert_eq!(
        mb.create_folder(&srv, &user, &pw, name).await.unwrap(),
        made
    );
    let all = mb.folders(&srv, &user, &pw).await.unwrap();
    assert!(!all.labels);
    assert!(all.items.iter().any(|f| f.name == name), "{all:?}");

    let inbox = async || {
        let got = mb.marks(&srv, &user, &pw, &Known::default()).await;
        got.unwrap()
    };
    let before = inbox().await;
    let id = before.mails[0].message_id.clone().unwrap();
    let key = Key {
        uids: Some((before.uid_validity, vec![before.mails[0].uid])),
        message_id: Some(id.clone()),
    };
    let change = async |at: &Place, c| {
        let got = mb.change(&srv, &user, &pw, at, std::slice::from_ref(&key), c);
        got.await.unwrap().remove(0)
    };
    let ask = |q: Option<&str>| Ask {
        q: q.map(str::to_string),
        limit: 50,
        ..Default::default()
    };
    for place in [Place::Folder(made.clone()), Place::Spam] {
        let there = change(&Place::Inbox, Change::Move(place.clone())).await;
        let Changed::Done(Some((validity, uids))) = there else {
            panic!("{there:?}");
        };
        let got = mb.list(&srv, &user, &pw, &place, &ask(None)).await.unwrap();
        assert_eq!(got.uid_validity, validity);
        let hit = got.mails.iter().find(|m| m.0 == uids[0]).unwrap();
        let mail = hit.2.as_ref().unwrap();
        assert_eq!(mail.message_id.as_ref(), Some(&id));
        // 제목의 낱말로도 찾는다(아스키가 아닌 글도).
        let word = mail.subject.clone().unwrap();
        let word = word.split_whitespace().last().unwrap();
        let found = mb.list(&srv, &user, &pw, &place, &ask(Some(word))).await;
        assert!(!found.unwrap().mails.is_empty(), "{word}");
        let none = ask(Some("없는낱말없는낱말"));
        let none = mb.list(&srv, &user, &pw, &place, &none).await.unwrap();
        assert!(none.mails.is_empty());

        let ids = [id.clone(), "nobody@example.com".to_string()];
        let located = mb.locate(&srv, &user, &pw, &ids).await.unwrap();
        let first = located[0].as_ref().unwrap();
        assert_eq!((&first.place, &first.uids), (&place, &(validity, uids)));
        assert!(located[1].is_none());
        change(&place, Change::Move(Place::Inbox)).await;
        assert_eq!(inbox().await.mails.len(), before.mails.len());
    }
}
