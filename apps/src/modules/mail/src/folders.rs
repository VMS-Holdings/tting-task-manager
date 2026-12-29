//! 메일 서버의 폴더: 받은편지함 · 보관 · 휴지통 · 스팸 · 보낸 메일 폴더 찾기와, 사용자가 만든 폴더(Gmail 은 라벨).
//! 이름은 읽을 수 있는 글로만 주고받는다. 서버에서 쓰는 이름(수정 UTF-7)은 이 파일을 벗어나지 않는다.

use async_imap::imap_proto::{MailboxDatum, NameAttribute, Response};
use base64::Engine;
use base64::alphabet::IMAP_MUTF7;
use base64::engine::GeneralPurpose;
use base64::engine::general_purpose::NO_PAD;
use serde::{Deserialize, Serialize};
use tting_task_manager_base::{AppError, AppResult};

use crate::mailbox::{Imap, has, quoted, run};
use crate::{INBOX, unavailable};

const B64: GeneralPurpose = GeneralPurpose::new(&IMAP_MUTF7, NO_PAD);
const NAME_CHARS: usize = 100;
/// Gmail 의 IMAP 확장. 폴더가 라벨이고, 한 메일에 여럿 붙는다.
pub(crate) const GMAIL: &str = "X-GM-EXT-1";

/// 메일이 있는 곳.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Inbox,
    Archive,
    Trash,
    Spam,
    Sent,
    /// 사용자가 만든 폴더. Gmail 은 라벨이다.
    Folder(String),
}

/// 사용자가 만든 폴더 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    /// 위 폴더까지 붙인 이름. 이것으로 폴더를 가리킨다.
    pub name: String,
    /// 목록에 보이는 이름
    pub title: String,
    pub depth: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folders {
    /// 폴더가 라벨이다(Gmail): 메일을 옮기지 않고 여럿 붙인다.
    pub labels: bool,
    pub items: Vec<Folder>,
}

/// 서버가 알려 준 폴더 하나.
#[derive(Debug, Clone)]
pub(crate) struct Listed {
    raw: String,
    name: String,
    delimiter: Option<String>,
    uses: Vec<NameAttribute<'static>>,
}

/// 특수 폴더를 찾는 단서: 서버의 표시(RFC 6154)를 먼저 보고, 없으면 흔한 이름으로 찾는다.
struct Hint {
    uses: &'static [NameAttribute<'static>],
    names: &'static [&'static str],
}

/// Gmail 의 보관은 「전체보관함」에만 두는 것이다.
const ARCHIVE: Hint = Hint {
    uses: &[NameAttribute::Archive, NameAttribute::All],
    names: &["archive", "archives", "[gmail]/all mail", "inbox.archive"],
};
const TRASH: Hint = Hint {
    uses: &[NameAttribute::Trash],
    names: &[
        "trash",
        "deleted messages",
        "deleted items",
        "[gmail]/trash",
        "inbox.trash",
    ],
};
const SPAM: Hint = Hint {
    uses: &[NameAttribute::Junk],
    names: &[
        "junk",
        "spam",
        "junk e-mail",
        "junk email",
        "bulk mail",
        "bulk",
        "[gmail]/spam",
        "inbox.junk",
        "inbox.spam",
    ],
};
const SENT: Hint = Hint {
    uses: &[NameAttribute::Sent],
    names: &[
        "sent",
        "sent messages",
        "sent items",
        "sent mail",
        "[gmail]/sent mail",
        "inbox.sent",
    ],
};
const DRAFTS: Hint = Hint {
    uses: &[NameAttribute::Drafts],
    names: &["drafts", "draft", "[gmail]/drafts", "inbox.drafts"],
};

/// 수정 UTF-7(RFC 3501 §5.1.3)을 푼다. 규격을 벗어난 부분은 온 그대로 둔다.
fn decode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        let Some(end) = tail.find('-') else {
            out.push_str(&rest[at..]);
            return out;
        };
        let units = B64.decode(&tail[..end]).ok().filter(|b| b.len() % 2 == 0);
        let text = units.and_then(|b| {
            let units = b.chunks(2).map(|p| u16::from_be_bytes([p[0], p[1]]));
            String::from_utf16(&units.collect::<Vec<_>>()).ok()
        });
        match text {
            _ if end == 0 => out.push('&'),
            Some(t) => out.push_str(&t),
            None => out.push_str(&rest[at..=at + 1 + end]),
        }
        rest = &tail[end + 1..];
    }
    out + rest
}

pub(crate) fn encode(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut wide: Vec<u8> = Vec::new();
    let close = |out: &mut String, wide: &mut Vec<u8>| {
        if !wide.is_empty() {
            out.push('&');
            out.push_str(&B64.encode(&*wide));
            out.push('-');
            wide.clear();
        }
    };
    for c in name.chars() {
        if (' '..='~').contains(&c) {
            close(&mut out, &mut wide);
            out.push(c);
            if c == '&' {
                out.push('-');
            }
        } else {
            let mut units = [0; 2];
            wide.extend(
                c.encode_utf16(&mut units)
                    .iter()
                    .flat_map(|u| u.to_be_bytes()),
            );
        }
    }
    close(&mut out, &mut wide);
    out
}

/// Gmail 이 준 라벨들에서 사용자가 만든 것의 이름과, 받은편지함에 있는지.
pub(crate) fn user_labels<'a>(raw: impl Iterator<Item = &'a str>) -> (Vec<String>, bool) {
    let mut inbox = false;
    let mut names = Vec::new();
    for l in raw {
        if l.starts_with('\\') {
            inbox |= l.eq_ignore_ascii_case("\\Inbox");
        } else {
            names.push(decode(l));
        }
    }
    names.sort_unstable();
    (names, inbox)
}

pub(crate) async fn listed(s: &mut Imap) -> AppResult<Vec<Listed>> {
    let mut all = Vec::new();
    run(s, "list", "LIST \"\" \"*\"", |r| {
        if let Response::MailboxData(MailboxDatum::List(d)) = r
            && !d.name_attributes.contains(&NameAttribute::NoSelect)
        {
            let uses = d.name_attributes.iter();
            all.push(Listed {
                raw: d.name.to_string(),
                name: decode(&d.name),
                delimiter: d.delimiter.as_ref().map(ToString::to_string),
                uses: uses.map(|u| u.clone().into_owned()).collect(),
            });
        }
    })
    .await?;
    Ok(all)
}

fn hinted<'a>(h: &Hint, all: &'a [Listed]) -> Option<&'a Listed> {
    let marked = || {
        h.uses
            .iter()
            .find_map(|u| all.iter().find(|f| f.uses.contains(u)))
    };
    let named = || {
        h.names
            .iter()
            .find_map(|n| all.iter().find(|f| f.name.eq_ignore_ascii_case(n)))
    };
    marked().or_else(named)
}

/// 서버에서 쓰는 그 폴더의 이름.
pub(crate) fn pick(place: &Place, all: &[Listed]) -> Option<String> {
    let found = match place {
        Place::Inbox => return Some(INBOX.into()),
        Place::Archive => hinted(&ARCHIVE, all),
        Place::Trash => hinted(&TRASH, all),
        Place::Spam => hinted(&SPAM, all),
        Place::Sent => hinted(&SENT, all),
        Place::Folder(name) => all.iter().find(|f| f.name == *name),
    };
    found.map(|f| f.raw.clone())
}

pub(crate) fn no_folder(place: &Place) -> AppError {
    let (what, key) = match place {
        Place::Trash => ("trash", "server.error.mail_no_trash"),
        Place::Spam => ("spam", "server.error.mail_no_spam"),
        Place::Folder(name) => {
            return AppError::invalid(format!("this mail server has no folder {name}")).keyed(
                "server.error.mail_no_folder",
                "name",
                name.as_str(),
            );
        }
        Place::Sent => ("sent", "server.error.mail_no_sent"),
        _ => ("archive", "server.error.mail_no_archive"),
    };
    AppError::invalid(format!("this mail server has no {what} folder"))
        .with_key(key, Default::default())
}

pub(crate) async fn raw_name(s: &mut Imap, place: &Place) -> AppResult<String> {
    if *place == Place::Inbox {
        return Ok(INBOX.into());
    }
    pick(place, &listed(s).await?).ok_or_else(|| no_folder(place))
}

/// 특수 폴더를 뺀, 사용자가 만든 폴더들. 이름 차례로 늘어놓고 아래 폴더는 위 폴더 바로 밑에 온다.
pub(crate) fn mine(all: &[Listed]) -> Vec<Folder> {
    let special: Vec<&str> = [&ARCHIVE, &TRASH, &SPAM, &SENT, &DRAFTS]
        .into_iter()
        .filter_map(|h| hinted(h, all))
        .map(|f| f.raw.as_str())
        .collect();
    let system = |f: &Listed| {
        f.name.eq_ignore_ascii_case(INBOX)
            || special.contains(&f.raw.as_str())
            || f.uses.iter().any(|u| {
                matches!(
                    u,
                    NameAttribute::All
                        | NameAttribute::Archive
                        | NameAttribute::Drafts
                        | NameAttribute::Flagged
                        | NameAttribute::Junk
                        | NameAttribute::Sent
                        | NameAttribute::Trash
                ) || matches!(u, NameAttribute::Extension(x) if x.eq_ignore_ascii_case("\\Important"))
            })
    };
    let mut own: Vec<(Vec<String>, &Listed)> = all
        .iter()
        .filter(|f| !system(f))
        .map(|f| {
            let parts = match f.delimiter.as_deref().filter(|d| !d.is_empty()) {
                Some(d) => f.name.split(d).map(str::to_lowercase).collect(),
                None => vec![f.name.to_lowercase()],
            };
            (parts, f)
        })
        .collect();
    own.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out: Vec<Folder> = Vec::new();
    for (_, f) in own {
        let d = f.delimiter.as_deref().filter(|d| !d.is_empty());
        let under = |p: &Folder| -> Option<(usize, String)> {
            let rest = f.name.strip_prefix(&p.name)?.strip_prefix(d?)?;
            Some((p.depth + 1, rest.to_string()))
        };
        let top = || {
            let rest = d.and_then(|d| f.name.strip_prefix(INBOX)?.strip_prefix(d));
            (0, rest.unwrap_or(&f.name).to_string())
        };
        let (depth, title) = out.iter().rev().find_map(under).unwrap_or_else(top);
        out.push(Folder {
            name: f.name.clone(),
            title,
            depth,
        });
    }
    out
}

pub(crate) async fn folders(s: &mut Imap) -> AppResult<Folders> {
    let labels = has(s, GMAIL).await?;
    Ok(Folders {
        labels,
        items: mine(&listed(s).await?),
    })
}

/// 받은편지함 아래에만 폴더를 만들게 하는 서버의 앞머리(`INBOX.`).
fn prefix(all: &[Listed]) -> String {
    let under = |f: &&Listed| {
        let d = f.delimiter.as_deref().unwrap_or_default();
        !d.is_empty() && f.name.starts_with(&format!("{INBOX}{d}"))
    };
    let mut rest = all.iter().filter(|f| !f.name.eq_ignore_ascii_case(INBOX));
    match rest.clone().find(under) {
        Some(f) if rest.all(|f| under(&f)) => {
            format!("{INBOX}{}", f.delimiter.as_deref().unwrap_or_default())
        }
        _ => String::new(),
    }
}

/// 폴더(라벨)를 만들고, 그것을 가리키는 이름을 돌려준다. 이미 있으면 그대로 쓴다.
pub(crate) async fn create(s: &mut Imap, title: &str) -> AppResult<String> {
    let title = title.trim();
    if title.is_empty()
        || title.chars().count() > NAME_CHARS
        || title.chars().any(char::is_control)
        || title.contains(['*', '%', '"', '\\'])
        || title.eq_ignore_ascii_case(INBOX)
    {
        return Err(AppError::invalid("folder name is not valid")
            .with_key("server.error.mail_folder_name", Default::default()));
    }
    let all = listed(s).await?;
    let name = format!("{}{title}", prefix(&all));
    if let Some(f) = all.iter().find(|f| f.name.eq_ignore_ascii_case(&name)) {
        return Ok(f.name.clone());
    }
    let raw = quoted(&encode(&name)).ok_or_else(|| unavailable("create", "folder name"))?;
    run(s, "create", &format!("CREATE {raw}"), |_| {}).await?;
    // 구독한 폴더만 보이는 메일 앱에서도 보이게 한다. 받지 않는 서버도 있다.
    let _ = run(s, "subscribe", &format!("SUBSCRIBE {raw}"), |_| {}).await;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(raw: &str, uses: &[NameAttribute<'static>]) -> Listed {
        let delimiter = if raw.contains('/') || !raw.contains('.') {
            "/"
        } else {
            "."
        };
        Listed {
            raw: raw.into(),
            name: decode(raw),
            delimiter: Some(delimiter.into()),
            uses: uses.to_vec(),
        }
    }

    #[test]
    fn names_are_read_and_written_as_text() {
        for (raw, name) in [
            ("Projects", "Projects"),
            ("R&-D", "R&D"),
            ("[Gmail]/&yATMtLz0rQDVaA-", "[Gmail]/전체보관함"),
            ("&ZeVnLIqe-/2026", "日本語/2026"),
        ] {
            assert_eq!(decode(raw), name);
            assert_eq!(encode(name), raw);
        }
        assert_eq!(decode(&encode("일정 😀 & 메모")), "일정 😀 & 메모");
        for odd in ["a&b", "&!!-x", "&AAAA-"] {
            assert_eq!(decode(odd), odd, "규격을 벗어난 이름은 그대로");
        }
    }

    #[test]
    fn special_folders_by_use_then_name() {
        let gmail = [
            f("INBOX", &[]),
            f("[Gmail]/&yATMtLz0rQDVaA-", &[NameAttribute::All]),
            f("[Gmail]/&1zTJwNG1-", &[NameAttribute::Trash]),
            f("[Gmail]/&wqTTONVo-", &[NameAttribute::Junk]),
            f("[Gmail]/&vPSwuNO4ycDVaA-", &[NameAttribute::Sent]),
        ];
        for (place, raw) in [
            (Place::Archive, "[Gmail]/&yATMtLz0rQDVaA-"),
            (Place::Trash, "[Gmail]/&1zTJwNG1-"),
            (Place::Spam, "[Gmail]/&wqTTONVo-"),
            (Place::Sent, "[Gmail]/&vPSwuNO4ycDVaA-"),
            (Place::Folder("[Gmail]/휴지통".into()), "[Gmail]/&1zTJwNG1-"),
        ] {
            assert_eq!(pick(&place, &gmail).as_deref(), Some(raw), "{place:?}");
        }
        let plain = [
            f("INBOX", &[]),
            f("Deleted Messages", &[]),
            f("Sent Messages", &[]),
        ];
        assert_eq!(
            pick(&Place::Trash, &plain).as_deref(),
            Some("Deleted Messages")
        );
        assert_eq!(pick(&Place::Sent, &plain).as_deref(), Some("Sent Messages"));
        for (place, key) in [
            (Place::Archive, "server.error.mail_no_archive"),
            (Place::Spam, "server.error.mail_no_spam"),
            (Place::Folder("x".into()), "server.error.mail_no_folder"),
        ] {
            assert_eq!(pick(&place, &plain), None);
            assert_eq!(no_folder(&place).key(), Some(key));
        }
    }

    #[test]
    fn own_folders_sit_under_their_parents() {
        let all = [
            f("INBOX", &[]),
            f("Work/2026/Q1", &[]),
            f("Work-old", &[]),
            f("Work", &[]),
            f("Drafts", &[]),
            f("archive", &[]),
            f("Lost/Deep", &[]),
            f("[Gmail]/Starred", &[NameAttribute::Flagged]),
            f(
                "[Gmail]/Important",
                &[NameAttribute::Extension("\\Important".into())],
            ),
            f("Work/2026", &[]),
        ];
        let got: Vec<(String, usize)> =
            mine(&all).into_iter().map(|f| (f.title, f.depth)).collect();
        let want = [
            ("Lost/Deep", 0),
            ("Work", 0),
            ("2026", 1),
            ("Q1", 2),
            ("Work-old", 0),
        ];
        assert_eq!(got, want.map(|(t, d)| (t.to_string(), d)));
    }

    #[test]
    fn servers_that_keep_folders_under_the_inbox() {
        let all = [f("INBOX", &[]), f("INBOX.Sent", &[]), f("INBOX.Bills", &[])];
        let own = mine(&all);
        assert_eq!(
            (own[0].name.as_str(), own[0].title.as_str()),
            ("INBOX.Bills", "Bills")
        );
        assert_eq!(prefix(&all), "INBOX.");
        assert_eq!(prefix(&[f("INBOX", &[]), f("Bills", &[])]), "");
    }

    #[test]
    fn labels_without_the_system_ones() {
        let raw = ["\\Inbox", "\\Sent", "Work", "&yATMtLz0rQDVaA-"];
        let (names, inbox) = user_labels(raw.into_iter());
        assert_eq!(names, ["Work", "전체보관함"]);
        assert!(inbox);
        assert!(!user_labels(["\\Important"].into_iter()).1);
    }
}
