//! 불만 신고에 넣는 화면 그림. 업무 내용이 그대로 찍히므로 `held` 로 두고, 사람이 앱 화면에서 보고 빼거나 가린 것만 나간다.
//! 나가는 바이트는 화면이 다시 그려 준 것이고, 앱은 붙인 원본을 읽어 보내지 않는다.

use std::path::Path;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_db::{Json, Store, all};
use tting_task_manager_runtime::Ctx;
use tting_task_manager_server_kit::NoticeLevel;

use crate::feedback::{KIND, TARGET, deliver};
use crate::{COLS, OutputRow, get, message, set_state, transition};

/// tting.ai 가 받는 것과 같은 한도.
pub(crate) const MAX: usize = 4;
const BYTES_MAX: usize = 900 * 1024;
const TOTAL_MAX: usize = 3 * 1024 * 1024;
const MIMES: [&str; 2] = ["image/jpeg", "image/png"];

/// 화면이 다시 그려 준 그림.
#[derive(Debug, Deserialize)]
pub struct Picture {
    pub mime: String,
    /// base64
    pub data: String,
}

/// 붙인 파일의 경로(`…/files/<id>/<이름>`)나 id 에서 id 를 얻는다.
fn id_of(given: &str) -> &str {
    let p = Path::new(given.trim());
    let parent = p.parent().and_then(Path::file_name);
    parent
        .and_then(|d| d.to_str())
        .unwrap_or_else(|| given.trim())
}

/// 이 대화(와 그 할 일)에 붙은 그림만 받는다. `{id, name}` 목록으로 돌려준다.
pub(crate) async fn attached(
    db: &Store,
    session: Option<&str>,
    given: &[&str],
) -> AppResult<Vec<Value>> {
    let mut ids: Vec<String> = Vec::new();
    for g in given {
        let id = id_of(g).to_string();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Ok(vec![]);
    }
    if ids.len() > MAX {
        return Err(AppError::invalid(format!("at most {MAX} pictures")));
    }
    let (want, session) = (Json(ids.clone()), session.unwrap_or_default().to_string());
    let found: Vec<(String, String)> = db
        .read(move |c| {
            all(
                c,
                "SELECT id, name FROM files
                  WHERE id IN (SELECT value FROM json_each(?1)) AND mime LIKE 'image/%'
                    AND (session_id = ?2 OR task_id = (SELECT task_id FROM chat_sessions WHERE id = ?2))",
                (want, session),
                |r| Ok((r.get("id")?, r.get("name")?)),
            )
        })
        .await?;
    ids.iter()
        .map(|id| {
            let (_, name) = found.iter().find(|(f, _)| f == id).ok_or_else(|| {
                AppError::invalid(format!(
                    "{id} is not a picture I attached to this conversation: pass the path listed with my message, or ask me to attach the picture here"
                ))
            })?;
            Ok(json!({"id": id, "name": name}))
        })
        .collect()
}

pub(crate) fn told(ctx: &Ctx, id: &str) {
    ctx.events.changed("outputs");
    ctx.events.notice_about(
        &format!("{TARGET}:{id}"),
        NoticeLevel::Info,
        "server.notice.feedback_waiting",
        json!({}),
        Some(message::route(id)),
    );
}

fn check(pictures: &[Picture], asked: usize) -> AppResult<()> {
    if pictures.len() > asked.min(MAX) {
        return Err(AppError::invalid("more pictures than the report has"));
    }
    let mut total = 0;
    for p in pictures {
        let size = STANDARD.decode(p.data.as_bytes()).map_or(0, |b| b.len());
        if !MIMES.contains(&p.mime.as_str()) || size == 0 || size > BYTES_MAX {
            return Err(AppError::invalid("a picture cannot be sent as it is"));
        }
        total += size;
    }
    if total > TOTAL_MAX {
        return Err(AppError::invalid("the pictures are too large together"));
    }
    Ok(())
}

/// 사람이 확인한 신고를 보낸다. 끝까지 기다렸다 답한다 — 못 보내면 화면이 가린 그림을 그대로 들고 다시 보낼 수 있다.
pub(crate) async fn release(
    ctx: &Arc<Ctx>,
    id: &str,
    pictures: Option<Vec<Picture>>,
    plugin: bool,
) -> AppResult<Value> {
    message::by_the_user(plugin)?;
    // 그림을 다루지 못하는 화면이 글만 보내지 않게 한다
    let pictures = pictures.ok_or_else(|| AppError::invalid("images are required"))?;
    let db = ctx.app_sqlite()?;
    let row = get(db, id).await?;
    check(&pictures, files_of(&row.payload).len())?;
    let row = transition(
        db,
        id,
        "UPDATE outputs SET state = 'sending', attempts = attempts + 1, last_error = NULL, result = NULL
         WHERE id = ?1 AND state = 'held'",
        "send",
    )
    .await?;
    ctx.events.changed("outputs");
    let ctx = ctx.clone();
    // 창이 닫혀 요청이 끊겨도 결과는 남긴다
    tokio::spawn(async move { send(&ctx, row, pictures).await })
        .await
        .map_err(|e| AppError::internal(format!("report not sent: {e}")))?
}

async fn send(ctx: &Ctx, row: OutputRow, pictures: Vec<Picture>) -> AppResult<Value> {
    let mut payload = row.payload.clone();
    if let Some(p) = payload.as_object_mut() {
        p.remove("files");
    }
    if !pictures.is_empty() {
        let list: Vec<Value> = pictures
            .iter()
            .map(|p| json!({"mime": p.mime, "data": p.data}))
            .collect();
        payload["images"] = json!(list);
    }
    let sent = deliver(ctx, &row.id, payload).await;
    if let Err(e) = &sent {
        let text = tting_task_manager_scrub::scrubbed_line(e.text(), crate::ERROR_CHARS);
        let why = json!({"error": {"message": text, "key": e.key(), "vars": e.vars()}});
        set_state(ctx.app_sqlite()?, &row.id, "held", Some(&text), Some(why)).await?;
    }
    ctx.events.changed("outputs");
    let images = sent?["images"].as_u64().unwrap_or(0);
    Ok(json!({"ok": true, "images": images}))
}

pub(crate) fn files_of(payload: &Value) -> &[Value] {
    payload["files"].as_array().map_or(&[], Vec::as_slice)
}

/// 보내던 중에 앱이 꺼진 것은 다시 확인받는다. 팀이 같은 신고를 두 번 받는 것은 괜찮다.
pub(crate) async fn boot(db: &Store) -> AppResult<()> {
    db.write(|tx| {
        tting_task_manager_db::exec(
            tx,
            "UPDATE outputs SET state = 'held' WHERE kind = ?1 AND state = 'sending' AND payload ->> '$.files' IS NOT NULL",
            [KIND],
        )
    })
    .await?;
    Ok(())
}

/// 확인을 기다리는 신고.
pub(crate) async fn waiting(db: &Store, max: i64) -> AppResult<Vec<OutputRow>> {
    db.read(move |c| {
        all(
            c,
            &format!(
                "SELECT {COLS} FROM outputs WHERE kind = ?1 AND state = 'held' ORDER BY created_at DESC LIMIT ?2"
            ),
            (KIND, max),
            OutputRow::from_row,
        )
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_or_an_id_names_the_file() {
        assert_eq!(id_of("01ABC"), "01ABC");
        assert_eq!(
            id_of(" /home/me/.tting/data/files/01ABC/화면.png "),
            "01ABC"
        );
        assert_eq!(id_of("화면.png"), "화면.png");
    }

    #[test]
    fn only_small_pictures_and_no_more_than_asked() {
        let p = |mime: &str, bytes: usize| Picture {
            mime: mime.into(),
            data: STANDARD.encode(vec![1u8; bytes]),
        };
        assert!(check(&[], 0).is_ok());
        assert!(check(&[p("image/jpeg", 10), p("image/png", BYTES_MAX)], 2).is_ok());
        assert!(check(&[p("image/jpeg", 10)], 0).is_err());
        assert!(check(&[p("image/svg+xml", 10)], 1).is_err());
        assert!(check(&[p("image/png", BYTES_MAX + 1)], 1).is_err());
        assert!(check(&[p("image/png", 0)], 1).is_err());
        let four: Vec<Picture> = (0..4).map(|_| p("image/png", 800 * 1024)).collect();
        assert!(check(&four, 4).is_err(), "합쳐 3MB 를 넘는다");
    }
}
