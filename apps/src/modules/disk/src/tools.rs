//! AI 가 공유한 폴더의 파일을 다루는 MCP 도구. 사람이 공유한 폴더와 기본 폴더 안에서만 일한다.
//! 옮기기 · 지우기 · 폴더 공유하기는 도구로 내지 않는다 (사람이 화면에서 한다).

use std::sync::Arc;

use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_mcp::{ToolOutput, ToolRegistry, arg, integer, req, string};
use tting_task_manager_runtime::Ctx;

use crate::text::{WriteArgs, ensure_file, write};

fn parsed<T: serde::de::DeserializeOwned>(a: Value) -> AppResult<T> {
    serde_json::from_value(a).map_err(|e| AppError::invalid(format!("bad arguments: {e}")))
}

pub fn tools(ctx: Arc<Ctx>, reg: &mut ToolRegistry) -> AppResult<()> {
    let skills = ctx.skills.get();
    reg.define_with(
        &ctx,
        &skills,
        "list_shared_folders",
        vec![],
        |c, _, _| async move {
            let items = crate::roots(&c)?;
            Ok(ToolOutput::new(
                format!("{} folders", items.len()),
                json!({"items": items}),
            ))
        },
    )?;
    reg.define_with(
        &ctx,
        &skills,
        "list_files",
        vec![req("root", string()), arg("dir", string())],
        |c, a, _| async move {
            let v = crate::list(&c, parsed(a)?).await?;
            let n = v["items"].as_array().map_or(0, Vec::len);
            Ok(ToolOutput::new(format!("{n} entries"), v))
        },
    )?;
    reg.define_with(
        &ctx,
        &skills,
        "read_file",
        vec![req("root", string()), req("path", string())],
        |c, a, _| async move {
            let v = crate::text::read(&c, parsed(a)?)?;
            Ok(ToolOutput::new(format!("{} bytes", v["size"]), v))
        },
    )?;
    reg.define_with(
        &ctx,
        &skills,
        "write_file",
        vec![
            req("root", string()),
            req("path", string()),
            req("text", string()),
            arg("expect_ms", integer()),
        ],
        |c, a, _| async move {
            let a: WriteArgs = parsed(a)?;
            let made = ensure_file(&c, &a)?;
            let v = write(&c, a)?;
            let what = if made { "created" } else { "saved" };
            Ok(ToolOutput::new(format!("{what}, {} bytes", v["size"]), v))
        },
    )?;
    Ok(())
}
