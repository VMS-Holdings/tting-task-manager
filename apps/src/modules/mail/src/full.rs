//! 원문 한 통에서 화면에 보일 것: HTML 본문, 글 본문, 첨부 파일.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mail_parser::{Message, MessageParser, MessagePart, PartKind};
use serde::Serialize;

/// 본문 안에 넣어 보낼 그림 하나의 크기 상한.
const INLINE_MAX_BYTES: usize = 3 * 1024 * 1024;
const DEFAULT_MIME: &str = "application/octet-stream";

/// 첨부 파일 하나. `index` 로 내려받는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub index: usize,
    pub name: String,
    pub mime: String,
    pub size: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Full {
    /// 메일에 HTML 본문이 있을 때만. 본문에 붙은 그림(`cid:`)은 `data:` 로 바꿔 둔다.
    pub html: Option<String>,
    pub text: Option<String>,
    pub files: Vec<Part>,
}

fn mime(p: &MessagePart<'_>) -> String {
    p.content_type().map_or_else(
        || DEFAULT_MIME.to_string(),
        |t| match t.subtype() {
            Some(s) => format!("{}/{s}", t.ctype()).to_ascii_lowercase(),
            None => t.ctype().to_ascii_lowercase(),
        },
    )
}

fn cid(p: &MessagePart<'_>) -> Option<String> {
    let id = p.content_id()?.trim_matches(['<', '>']);
    (!id.is_empty()).then(|| format!("cid:{id}"))
}

/// `cid` 를 가리키는 자리들. `cid:a@x` 는 `cid:a@xy` 의 앞부분이기도 하므로 주소가 거기서 끝나는지 본다.
fn spots<'a>(html: &'a str, cid: &'a str) -> impl Iterator<Item = usize> + 'a {
    let ends = |rest: &str| {
        rest.chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || "\"')>&;,".contains(c))
    };
    html.match_indices(cid)
        .map(|(at, _)| at)
        .filter(move |at| ends(&html[at + cid.len()..]))
}

/// 본문 안에 그려지는 그림. 첨부로 보이지 않는다.
fn is_inline(p: &MessagePart<'_>, html: &str) -> bool {
    cid(p).is_some_and(|c| spots(html, &c).next().is_some())
}

/// 글만 있는 메일도 파서가 HTML 로 바꿔 준다. 보낸 쪽이 HTML 로 쓴 메일만 돌려준다.
fn html_of(m: &Message<'_>) -> Option<String> {
    m.html_body()
        .any(|p| matches!(p.kind(), PartKind::Html))
        .then(|| m.html_bodies().collect::<Vec<_>>().join("\n"))
        .filter(|h| !h.trim().is_empty())
}

fn files_of(m: &Message<'_>, html: &str) -> Vec<Part> {
    m.attachments()
        .enumerate()
        .filter(|(_, p)| !is_inline(p, html))
        .map(|(index, p)| Part {
            index,
            name: p
                .attachment_name()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map_or_else(|| format!("file-{}", index + 1), str::to_string),
            mime: mime(&p),
            size: p.decoded_len(),
        })
        .collect()
}

pub(crate) fn file_names(m: &Message<'_>) -> Vec<String> {
    files_of(m, &html_of(m).unwrap_or_default())
        .into_iter()
        .map(|p| p.name)
        .collect()
}

pub fn full(raw: &[u8]) -> Full {
    let Some(m) = MessageParser::default().parse(raw) else {
        return Full::default();
    };
    let html = html_of(&m);
    let files = files_of(&m, html.as_deref().unwrap_or_default());
    let html = html.map(|mut h| {
        for p in m.attachments() {
            let Some(cid) = cid(&p) else { continue };
            let mime = mime(&p);
            if !mime.starts_with("image/") || p.decoded_len() > INLINE_MAX_BYTES {
                continue;
            }
            let at: Vec<usize> = spots(&h, &cid).collect();
            if at.is_empty() {
                continue;
            }
            let data = format!("data:{mime};base64,{}", STANDARD.encode(p.decoded()));
            for at in at.into_iter().rev() {
                h.replace_range(at..at + cid.len(), &data);
            }
        }
        h
    });
    Full {
        html,
        text: m
            .body_text(0)
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty()),
        files,
    }
}

/// 첨부 파일 하나의 이름 · 종류 · 내용.
pub fn part(raw: &[u8], index: usize) -> Option<(Part, Vec<u8>)> {
    let m = MessageParser::default().parse(raw)?;
    let info = files_of(&m, "").into_iter().find(|p| p.index == index)?;
    let data = m.attachments().nth(index)?.decoded().into_owned();
    Some((info, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "From: a@x.com\r\nSubject: hi\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=B\r\n\r\n--B\r\nContent-Type: multipart/related; boundary=R\r\n\r\n--R\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>안녕 <img src=\"cid:logo@x\"></p>\r\n--R\r\nContent-Type: image/png\r\nContent-ID: <logo@x>\r\nContent-Disposition: inline; filename=logo.png\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0KGgo=\r\n--R--\r\n--B\r\nContent-Type: application/pdf\r\nContent-Disposition: attachment; filename=\"quote.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\nJVBERg==\r\n--B--\r\n";

    #[test]
    fn html_keeps_its_pictures_and_lists_only_real_files() {
        let f = full(RAW.as_bytes());
        let html = f.html.unwrap();
        assert!(html.contains("안녕"), "{html}");
        assert!(
            html.contains("data:image/png;base64,iVBORw0KGgo="),
            "{html}"
        );
        assert_eq!(f.files.len(), 1, "{:?}", f.files);
        assert_eq!(f.files[0].name, "quote.pdf");
        assert_eq!(f.files[0].mime, "application/pdf");
        let (info, data) = part(RAW.as_bytes(), f.files[0].index).unwrap();
        assert_eq!(
            (info.name.as_str(), data.as_slice()),
            ("quote.pdf", &b"%PDF"[..])
        );
        assert!(part(RAW.as_bytes(), 9).is_none());
        assert_eq!(crate::parse(1, RAW.as_bytes(), None).files, ["quote.pdf"]);
    }

    /// 한 그림의 이름이 다른 그림 이름의 앞부분이어도 섞이지 않는다.
    #[test]
    fn pictures_go_to_their_own_place() {
        let pic = |id: &str, data: &str| {
            format!(
                "--R\r\nContent-Type: image/png\r\nContent-ID: <{id}>\r\nContent-Transfer-Encoding: base64\r\n\r\n{data}\r\n"
            )
        };
        let raw = format!(
            "From: a@x.com\r\nMIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=R\r\n\r\n--R\r\nContent-Type: text/html\r\n\r\n<img src=\"cid:img1\"><img src='cid:img10'><p style=\"background:url(cid:img1)\">x</p>\r\n{}{}{}--R--\r\n",
            pic("img1", "AAAA"),
            pic("img10", "BBBB"),
            pic("img", "CCCC"),
        );
        let f = full(raw.as_bytes());
        assert_eq!(
            f.html.unwrap().trim(),
            "<img src=\"data:image/png;base64,AAAA\"><img src='data:image/png;base64,BBBB'><p style=\"background:url(data:image/png;base64,AAAA)\">x</p>"
        );
        assert_eq!(f.files.len(), 1, "본문에 없는 그림은 첨부로 남는다");
    }

    #[test]
    fn plain_mail_has_no_html() {
        let f = full(b"From: a@x.com\r\nContent-Type: text/plain\r\n\r\nhello\r\n");
        assert_eq!((f.html, f.text.as_deref()), (None, Some("hello")));
        assert!(f.files.is_empty());
    }
}
