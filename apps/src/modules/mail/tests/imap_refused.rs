//! 서버가 거절하거나 끊으면 빈 답으로 넘기지 않고 오류로 돌려준다.
//! 빈 답으로 넘기면 받은편지함의 메일을 모두 다른 앱이 옮긴 것으로 적게 된다.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tting_task_manager_mail::{Change, Changed, Key, Known, LiveMailbox, Mailbox, Place, server};

const HEADER: &str = "Message-ID: <m1@a>\r\n\r\n";

#[derive(Clone, Copy, PartialEq)]
enum Do {
    Answer,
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
    while let Some(line) = lines.next_line().await.ok()? {
        let (tag, command) = line.split_once(' ')?;
        log.lock().unwrap().push(command.to_string());
        let out = match command {
            c if matches!(what, Do::HangUp(v) if c.starts_with(v)) => return None,
            c if matches!(what, Do::Refuse(v) if c.starts_with(v)) => {
                format!("{tag} NO [UNAVAILABLE] try later\r\n")
            }
            c => format!("{}{tag} OK done\r\n", answer(c)),
        };
        w.write_all(out.as_bytes()).await.ok()?;
    }
    Some(())
}

fn answer(c: &str) -> String {
    match c {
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
        let got = LiveMailbox.inbox(&srv, "me", "pw", None, day, 10).await;
        got.expect_err("수집");
    }
}

#[tokio::test]
async fn a_refused_change_is_an_error() {
    let trash = Change::Move(Place::Trash);
    for (what, change) in [
        ("UID STORE", Change::Seen(true)),
        ("UID MOVE", trash),
        ("LIST", trash),
    ] {
        let (at, _) = imap(Do::Refuse(what)).await;
        let srv = server(&at).unwrap();
        let got = LiveMailbox
            .change(&srv, "me", "pw", Place::Inbox, &keys(), change)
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
            Place::Inbox,
            &keys(),
            Change::Move(Place::Trash),
        )
        .await;
    assert_eq!(got.unwrap(), [Changed::Done(Some((9, vec![41])))]);
    let log = log.lock().unwrap();
    assert!(log.iter().any(|c| c == "UID MOVE 3 \"Bin\""), "{log:?}");
}
