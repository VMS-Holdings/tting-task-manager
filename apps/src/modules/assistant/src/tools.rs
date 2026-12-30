//! 설명은 `skills/app-sessions/app-mcp-tools-screen/SKILL.md`.

use std::sync::Arc;

use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_mcp::{
    ToolCtx, ToolOutput, ToolRegistry, arg, enumeration, req, require_str, str_arg, string,
};
use tting_task_manager_runtime::Ctx;

use crate::{screen, service, store};

/// 셸이 여는 화면. 셸의 화면 이름과 같다.
const SCREENS: [&str; 14] = [
    "today", "tasks", "rooms", "explorer", "chats", "note", "mail", "people", "trigger", "graph",
    "plugins", "plugin", "help", "settings",
];
const ACTIONS: [&str; 4] = ["press", "fill", "enter", "scroll"];
const TARGETS: [&str; 3] = ["task", "session", "tab"];
const PLUGIN: &str = "plugin";
const OPEN_EVENT: &str = "open_screen";

fn put_view(out: &mut Value, view: &Value) {
    out["title"] = view["title"].clone();
    out["content"] = view["text"].clone();
    if view["hidden"] == true {
        out["app_window"] = json!("hidden");
    }
}

async fn in_app_chat(ctx: &Arc<Ctx>, tc: &ToolCtx) -> AppResult<bool> {
    let Some(id) = tc.session_id.as_deref() else {
        return Ok(false);
    };
    let s = tting_task_manager_chat::store::get(ctx.app_sqlite()?, id).await;
    Ok(s.is_ok_and(|s| s.kind == "app"))
}

async fn require_assistant(ctx: &Arc<Ctx>, tc: &ToolCtx) -> AppResult<()> {
    if let Some(id) = tc.session_id.as_deref()
        && store::has(ctx.app_sqlite()?, id).await?
    {
        return Ok(());
    }
    Err(AppError::forbidden(
        "only the AI assistant the user is talking to may press things on the screen; use the plugin's own tools",
    ))
}

pub(crate) fn tools(ctx: Arc<Ctx>, reg: &mut ToolRegistry) -> AppResult<()> {
    let skills = ctx.skills.get();
    reg.define_with(
        &ctx,
        &skills,
        "current_screen",
        vec![arg("find", string())],
        |c, a, tc| async move {
            let route = service(&c).screen.route();
            let find = str_arg(&a, "find").map(str::trim).filter(|v| !v.is_empty());
            let seen = if in_app_chat(&c, &tc).await? {
                screen::read(&c, screen::READ_CHARS, find, screen::READ_WITHIN).await
            } else {
                Err(AppError::forbidden(
                    "only conversations in the app can read what is on the screen",
                ))
            };
            let name = route.get("screen").and_then(Value::as_str);
            let mut out = json!({"screen": route});
            match seen {
                Ok(v) => put_view(&mut out, &v),
                Err(e) => out["not_read"] = json!(e.text()),
            }
            Ok(ToolOutput::new(
                match name {
                    Some(n) => format!("the user is looking at the {n} screen"),
                    None => "the screen the user is looking at is not known".to_string(),
                },
                out,
            ))
        },
    )?;
    reg.define_with(
        &ctx,
        &skills,
        "open_screen",
        vec![
            req("screen", enumeration(&SCREENS)),
            arg("task", string()),
            arg("session", string()),
            arg("tab", string()),
            arg("plugin", string()),
        ],
        |c, a, _| async move {
            let screen = require_str(&a, "screen")?;
            if !SCREENS.contains(&screen) {
                return Err(AppError::invalid(format!("no such screen: {screen}")));
            }
            let mut route = json!({"screen": screen});
            for k in TARGETS {
                if let Some(v) = str_arg(&a, k).map(str::trim).filter(|v| !v.is_empty()) {
                    route[k] = json!(v);
                }
            }
            if screen == PLUGIN {
                route["key"] = json!(require_str(&a, "plugin")?.trim());
            }
            c.events.emit(OPEN_EVENT, json!({"route": route}));
            Ok(ToolOutput::new(
                format!("opened the {screen} screen"),
                json!({"route": route}),
            ))
        },
    )?;
    reg.define_with(
        &ctx,
        &skills,
        "use_screen",
        vec![
            req("ref", string()),
            req("action", enumeration(&ACTIONS)),
            arg("value", string()),
        ],
        |c, a, tc| async move {
            require_assistant(&c, &tc).await?;
            let target = require_str(&a, "ref")?;
            let action = require_str(&a, "action")?;
            if !ACTIONS.contains(&action) {
                return Err(AppError::invalid(format!("no such action: {action}")));
            }
            let mut args = json!({
                "op": "use", "ref": target, "action": action, "max": screen::READ_CHARS,
            });
            if matches!(action, "fill" | "enter") {
                args["value"] = json!(a.get("value").and_then(Value::as_str).ok_or_else(|| {
                    AppError::invalid(format!("`value` is needed for {action}"))
                })?);
            }
            let v = screen::ask(&c, args, screen::USE_WITHIN).await?;
            let mut out = json!({"screen": service(&c).screen.route()});
            put_view(&mut out, &v);
            let label = v["label"].as_str().unwrap_or(target);
            let said = match v["asked"].as_str() {
                Some("allowed") => " The user allowed what it does.",
                Some("refused") => " The user refused what it does, so it did not run.",
                _ => "",
            };
            Ok(ToolOutput::new(format!("{action}: {label}.{said}"), out))
        },
    )?;
    Ok(())
}
