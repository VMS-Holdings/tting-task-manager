//! 서버가 거절하거나 끊으면 빈 답으로 넘기지 않고 오류로 돌려준다.
//! 빈 답으로 넘기면 받은편지함의 메일을 모두 다른 앱이 옮긴 것으로 적게 된다.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tting_task_manager_mail::{
    Ask, Change, Changed, Key, Known, LiveMailbox, Mailbox, Next, Place, server,
};

const HEADER: &str = "Message-ID: <m1@a>\r\n\r\n";

#[derive(Clone, Copy, PartialEq)]
enum Do {
    Answer,
    /// 라벨이 있는 서버(Gmail)
    Gmail,
    /// 라벨을 알아볼 수 없게 주는 서버
    OddLabels,
    Refuse(&'static str),
    HangUp(&'static str),
}

/// 메일 한 통이 든 IMAP 서버. 받은 명령을 남긴다.
async fn imap(what: Do) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("127.0.0.1:{}", l.local_addr().unwrap().port());
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let kept = log.clone();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            tokio::spawn(session(s, what, kept.clone()));
        }
    });
    (at, log)
}

async fn session(s: TcpStream, what: Do, log: Arc<Mutex<Vec<String>>>) -> Option<()> {
    let (r, mut w) = s.into_split();
    let mut lines = BufReader::new(r).lines();
    w.write_all(b"* OK hi\r\n").await.ok()?;
    while let Some(mut line) = lines.next_line().await.ok()? {
        // 길이를 먼저 적은 글은 다음 줄에 온다.
        if line.ends_with("+}") {
            line.push_str(&lines.next_line().await.ok()??);
        }
        let (tag, command) = line.split_once(' ')?;
        log.lock().unwrap().push(command.to_string());
        let out = match command {
            c if matches!(what, Do::HangUp(v) if c.starts_with(v)) => return None,
            c if matches!(what, Do::Refuse(v) if c.starts_with(v)) => {
                format!("{tag} NO [UNAVAILABLE] try later\r\n")
            }
            c => format!("{}{tag} OK done\r\n", answer(c, what)),
        };
        w.write_all(out.as_bytes()).await.ok()?;
    }
    Some(())
}

fn answer(c: &str, what: Do) -> String {
    let gmail = matches!(what, Do::Gmail | Do::OddLabels);
    match c {
        _ if gmail && c.starts_with("CAPABILITY") => {
            "* CAPABILITY IMAP4rev1 MOVE UIDPLUS LITERAL- X-GM-EXT-1\r\n".into()
        }
        _ if gmail && c.starts_with("LIST") => {
            "* LIST (\\HasNoChildren) \"/\" \"R&-D/&yATMtA-\"\r\n\
             * LIST (\\All) \"/\" \"[Gmail]/All\"\r\n* LIST (\\Junk) \"/\" \"[Gmail]/Spam\"\r\n"
                .into()
        }
        _ if what == Do::OddLabels && c.contains("X-GM-LABELS") => {
            "* 1 FETCH (UID 3 X-GM-LABELS ({3}\r\nR&D))\r\n".into()
        }
        _ if c.contains("X-GM-LABELS") => {
            "* 1 FETCH (UID 3 X-GM-LABELS (\\Inbox \\Important \"R&-D\"))\r\n".into()
        }
        _ if c.contains("BODY.PEEK[]<0.") => format!(
            "* 1 FETCH (UID 3 INTERNALDATE \"01-Dec-2026 09:00:00 +0900\" BODY[]<0> {{{}}}\r\n{HEADER})\r\n",
            HEADER.len()
        ),
        _ if c.starts_with("CAPABILITY") => "* CAPABILITY IMAP4rev1 MOVE UIDPLUS\r\n".into(),
        _ if c.starts_with("SELECT") || c.starts_with("EXAMINE") => {
            "* 1 EXISTS\r\n* OK [UIDVALIDITY 7] ok\r\n".into()
        }
        _ if c.starts_with("LIST") => "* LIST (\\Trash) \"/\" \"Bin\"\r\n".into(),
        _ if c.starts_with("UID SEARCH") => "* SEARCH 3\r\n".into(),
        _ if c.contains("MESSAGE-ID") => format!(
            "* 1 FETCH (UID 3 BODY[HEADER.FIELDS (MESSAGE-ID)] {{{}}}\r\n{HEADER})\r\n",
            HEADER.len()
        ),
        _ if c.starts_with("UID FETCH") => "* 1 FETCH (UID 3 FLAGS (\\Seen))\r\n".into(),
        _ if c.starts_with("UID MOVE") => "* OK [COPYUID 9 3 41] moved\r\n* 1 EXPUNGE\r\n".into(),
        _ => String::new(),
    }
}

fn ask() -> Ask {
    Ask {
        limit: 10,
        ..Default::default()
    }
}

fn keys() -> Vec<Key> {
    vec![Key {
        uids: Some((7, vec![3])),
        message_id: Some("m1@a".into()),
    }]
}

#[tokio::test]
async fn a_refused_or_cut_read_is_an_error() {
    let day = chrono::Utc::now().date_naive();
    for what in [
        Do::Answer,
        Do::Refuse("UID FETCH"),
        Do::HangUp("UID FETCH"),
        Do::Refuse("UID SEARCH"),
    ] {
        let (at, _) = imap(what).await;
        let srv = server(&at).unwrap();
        let known = Known {
            since: Some(day),
            ..Known::default()
        };
        let got = LiveMailbox.marks(&srv, "me", "pw", &known).await;
        if what == Do::Answer {
            let m = got.unwrap();
            assert_eq!((m.uid_validity, m.mails.len()), (7, 1));
            assert_eq!(m.mails[0].message_id.as_deref(), Some("m1@a"));
            continue;
        }
        got.expect_err("표시 맞추기");
        let next = Next {
            after: None,
            since: day,
            limit: 10,
        };
        let got = LiveMailbox
            .batch(&srv, "me", "pw", &Place::Inbox, next)
            .await;
        got.expect_err("수집");
        let got = LiveMailbox
            .list(&srv, "me", "pw", &Place::Trash, &ask())
            .await;
        got.expect_err("폴더 보기");
    }
}

#[tokio::test]
async fn a_refused_change_is_an_error() {
    let trash = Change::Move(Place::Trash);
    for (what, change) in [
        ("UID STORE", Change::Seen(true)),
        ("UID MOVE", trash.clone()),
        ("LIST", trash),
    ] {
        let (at, _) = imap(Do::Refuse(what)).await;
        let srv = server(&at).unwrap();
        let got = LiveMailbox
            .change(&srv, "me", "pw", &Place::Inbox, &keys(), change)
            .await;
        assert!(got.is_err(), "{what}: {got:?}");
    }
}

#[tokio::test]
async fn moving_keeps_the_new_number() {
    let (at, log) = imap(Do::Answer).await;
    let srv = server(&at).unwrap();
    let got = LiveMailbox
        .change(
            &srv,
            "me",
            "pw",
            &Place::Inbox,
            &keys(),
            Change::Move(Place::Trash),
        )
        .await;
    assert_eq!(got.unwrap(), [Changed::Done(Some((9, vec![41])))]);
    let log = log.lock().unwrap();
    assert!(log.iter().any(|c| c == "UID MOVE 3 \"Bin\""), "{log:?}");
}

/// 라벨 폴더에서 옮기면 그 라벨이 떨어진다. 받은편지함에 두고 빼는 것도 라벨로 한다.
#[tokio::test]
async fn labels_change_without_moving_the_mail() {
    let (at, log) = imap(Do::Gmail).await;
    let srv = server(&at).unwrap();
    let label = Place::Folder("R&D/전체".into());
    let got = LiveMailbox.folders(&srv, "me", "pw").await.unwrap();
    assert!(got.labels);
    let names: Vec<_> = got.items.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["R&D/전체"]);
    for (place, change, want) in [
        (
            &label,
            Change::Move(Place::Archive),
            [
                "SELECT \"R&-D/&yATMtA-\"",
                "UID STORE 3 -X-GM-LABELS (\\Inbox)",
            ],
        ),
        (
            &label,
            Change::Label("R&D/전체".into(), false),
            [
                "SELECT \"[Gmail]/All\"",
                "UID STORE 3 -X-GM-LABELS (\"R&-D/&yATMtA-\")",
            ],
        ),
        (
            &Place::Inbox,
            Change::Label("새 이름".into(), true),
            [
                "SELECT \"INBOX\"",
                "UID STORE 3 +X-GM-LABELS (\"&wMg- &x3S5hA-\")",
            ],
        ),
    ] {
        log.lock().unwrap().clear();
        let got = LiveMailbox
            .change(&srv, "me", "pw", place, &keys(), change)
            .await;
        assert_eq!(got.unwrap(), [Changed::Stayed]);
        let log = log.lock().unwrap();
        for c in want {
            assert!(log.iter().any(|l| l == c), "{c}: {log:?}");
        }
    }
}

#[tokio::test]
async fn labels_come_with_the_list_but_do_not_stop_it() {
    let label = Place::Folder("R&D/전체".into());
    for (what, want, inbox) in [
        (Do::Gmail, &["R&D", "R&D/전체"][..], true),
        (Do::OddLabels, &["R&D/전체"][..], false),
    ] {
        let (at, log) = imap(what).await;
        let srv = server(&at).unwrap();
        let ask = Ask {
            q: Some("견적".into()),
            unread: true,
            ..ask()
        };
        let got = LiveMailbox.list(&srv, "me", "pw", &label, &ask).await;
        let got = got.unwrap();
        let (uid, flags, mail) = &got.mails[0];
        assert_eq!((got.mails.len(), *uid, flags.seen), (1, 3, true));
        assert_eq!(
            (flags.labels.as_deref().unwrap_or_default(), flags.inbox),
            (
                &want.iter().map(ToString::to_string).collect::<Vec<_>>()[..],
                inbox
            )
        );
        assert_eq!(mail.as_ref().unwrap().message_id.as_deref(), Some("m1@a"));
        let known = Ask {
            have: Some((7, [3].into())),
            ..ask
        };
        let again = LiveMailbox.list(&srv, "me", "pw", &label, &known).await;
        assert!(
            again.unwrap().mails[0].2.is_none(),
            "받은 것은 다시 받지 않는다"
        );
        let known = Known::default();
        let marks = LiveMailbox.marks(&srv, "me", "pw", &known).await;
        assert_eq!(marks.unwrap().mails.len(), 1);
        let log = log.lock().unwrap();
        let search = "UID SEARCH CHARSET UTF-8 TEXT {6+}견적 UNSEEN";
        assert!(log.iter().any(|c| c == search), "{log:?}");
    }
}
