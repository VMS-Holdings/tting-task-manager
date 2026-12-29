//! 폰에서 누르는 버튼: 화면 잠금 · 소리 · 프로그램 열기. 이 컴퓨터에서 만들어 둔 것만 있고, 폰은 버튼의 id 만 보낸다.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tting_task_manager_base::{AppError, AppResult};
use tting_task_manager_config::{EditOp, RemoteApp, RemoteButtons};
use tting_task_manager_platform::{self as platform, Sound};
use tting_task_manager_runtime::Ctx;
use tting_task_manager_server_kit::{NoArgs, Rpc, require_person, require_screen};

use crate::SCOPE;

const APPS_MAX: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Lock,
    Mute,
    Quieter,
    Louder,
    Open,
}

const SOUND: [(&str, Kind); 3] = [
    ("mute", Kind::Mute),
    ("quieter", Kind::Quieter),
    ("louder", Kind::Louder),
];
const LOCK: (&str, Kind) = ("lock", Kind::Lock);

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Button {
    id: String,
    kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

#[derive(Deserialize)]
struct PressArgs {
    id: String,
    #[serde(default)]
    _via: Value,
}

#[derive(Deserialize)]
struct AddArgs {
    path: PathBuf,
}

#[derive(Deserialize)]
struct RemoveArgs {
    id: String,
}

/// 폰에 주는 목록. 프로그램의 경로는 싣지 않는다.
fn shown(b: &RemoteButtons) -> Vec<Button> {
    let fixed = [LOCK].into_iter().filter(|_| b.lock);
    let fixed = fixed.chain(SOUND.into_iter().filter(|_| b.sound));
    let fixed = fixed.map(|(id, kind)| Button {
        id: id.to_string(),
        kind,
        label: None,
    });
    let apps = b.apps.iter().map(|a| Button {
        id: a.id.clone(),
        kind: Kind::Open,
        label: Some(a.name.clone()),
    });
    fixed.chain(apps).collect()
}

fn press(b: &RemoteButtons, id: &str) -> AppResult<()> {
    let missing = || AppError::not_found(format!("button {id}"));
    let button = shown(b).into_iter().find(|x| x.id == id);
    match button.ok_or_else(missing)?.kind {
        Kind::Lock => platform::lock_screen(),
        Kind::Mute => platform::change_sound(Sound::Mute),
        Kind::Quieter => platform::change_sound(Sound::Quieter),
        Kind::Louder => platform::change_sound(Sound::Louder),
        Kind::Open => {
            let app = b.apps.iter().find(|a| a.id == id).ok_or_else(missing)?;
            platform::launch_program(&app.path)
                .map_err(|e| e.keyed("server.error.program_not_opened", "name", app.name.as_str()))
        }
    }
}

fn save(ctx: &Ctx, apps: &[RemoteApp]) -> AppResult<()> {
    let value = serde_yaml::to_value(apps).map_err(AppError::internal)?;
    let op = EditOp::set(&["remote", "buttons", "apps"], value);
    tting_task_manager_config::edit_config_file(&ctx.paths, None, &[op])?;
    ctx.reload_config()?;
    ctx.events
        .changed_with("settings", json!({"path": "remote.buttons.apps"}));
    ctx.events.changed(SCOPE);
    Ok(())
}

fn add(ctx: &Ctx, path: PathBuf) -> AppResult<()> {
    let mut apps = ctx.config().remote.buttons.apps.clone();
    if apps.iter().any(|a| a.path == path) {
        return Ok(());
    }
    if apps.len() >= APPS_MAX {
        return Err(
            AppError::invalid(format!("up to {APPS_MAX} programs")).keyed(
                "server.error.too_many_programs",
                "max",
                APPS_MAX,
            ),
        );
    }
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned());
    let name = name
        .filter(|_| platform::is_program(&path))
        .ok_or_else(|| {
            AppError::invalid("path: not a program")
                .with_key("server.error.not_a_program", Default::default())
        })?;
    apps.push(RemoteApp {
        id: tting_task_manager_base::ids::new_id(),
        name,
        path,
    });
    save(ctx, &apps)
}

pub(crate) fn rpc(ctx: &Arc<Ctx>, r: &mut Rpc) {
    r.handle(ctx, "buttons.list", |c, _: NoArgs| async move {
        Ok(json!({"items": shown(&c.config().remote.buttons)}))
    });
    r.handle(ctx, "buttons.press", |c, a: PressArgs| async move {
        require_person()?;
        if !a._via["plugin"].is_null() {
            return Err(AppError::forbidden("plugins cannot press a button"));
        }
        let buttons = c.config().remote.buttons.clone();
        tracing::info!(id = %a.id, "remote button pressed");
        tokio::task::spawn_blocking(move || press(&buttons, &a.id))
            .await
            .map_err(AppError::internal)??;
        Ok(json!({"ok": true}))
    });
    r.handle(ctx, "buttons.setup", |c, _: NoArgs| async move {
        require_screen()?;
        Ok(c.config().remote.buttons.clone())
    });
    r.handle(ctx, "buttons.add_app", |c, a: AddArgs| async move {
        require_screen()?;
        add(&c, a.path)?;
        Ok(json!({"ok": true}))
    });
    r.handle(ctx, "buttons.remove_app", |c, a: RemoveArgs| async move {
        require_screen()?;
        let mut apps = c.config().remote.buttons.apps.clone();
        apps.retain(|x| x.id != a.id);
        save(&c, &apps)?;
        Ok(json!({"ok": true}))
    });
}

#[cfg(test)]
mod tests {
    use tting_task_manager_server_kit::{as_remote, as_screen};
    use tting_task_manager_testkit::TestCtx;

    use super::*;

    fn program(dir: &std::path::Path) -> PathBuf {
        let os = platform::platform_name();
        let name = if os.starts_with("macos") {
            "Paint.app"
        } else if os.starts_with("windows") {
            "Paint.exe"
        } else {
            "Paint.desktop"
        };
        let path = dir.join(name);
        if name.ends_with(".app") {
            std::fs::create_dir(&path).unwrap();
        } else {
            std::fs::write(&path, "").unwrap();
        }
        path
    }

    #[tokio::test]
    async fn a_program_is_added_on_the_screen_and_its_path_stays_here() {
        let t = TestCtx::new("{}");
        let mut r = Rpc::new();
        rpc(&t.ctx, &mut r);
        let path = program(t.home.path());
        let args = json!({"path": path});
        for from_afar in [false, true] {
            let call = r.call("buttons.add_app", args.clone());
            let e = if from_afar {
                as_remote(call).await
            } else {
                call.await
            };
            assert_eq!(e.unwrap_err().key(), Some("server.error.screen_only"));
        }
        for bad in [t.home.path().join("gone.app"), PathBuf::from("Paint.app")] {
            let e = as_screen(r.call("buttons.add_app", json!({"path": bad}))).await;
            assert_eq!(e.unwrap_err().key(), Some("server.error.not_a_program"));
        }
        for _ in 0..2 {
            as_screen(r.call("buttons.add_app", args.clone()))
                .await
                .unwrap();
        }
        let list = r.call("buttons.list", json!({})).await.unwrap();
        let ids: Vec<_> = list["items"].as_array().unwrap().iter().collect();
        assert_eq!(ids.len(), 5, "{list}");
        assert_eq!(ids[0], &json!({"id": "lock", "kind": "lock"}));
        assert_eq!(
            (&ids[4]["kind"], &ids[4]["label"]),
            (&json!("open"), &json!("Paint"))
        );
        let folder = t.home.path().file_name().unwrap().to_string_lossy();
        assert!(!list.to_string().contains(&*folder), "{list}");
        let setup = as_screen(r.call("buttons.setup", json!({}))).await.unwrap();
        assert_eq!(setup["apps"][0]["path"], args["path"]);

        let id = json!({"id": ids[4]["id"]});
        as_screen(r.call("buttons.remove_app", id)).await.unwrap();
        assert!(t.ctx.config().remote.buttons.apps.is_empty());
    }

    #[tokio::test]
    async fn only_a_person_presses_and_only_what_is_there() {
        let t = TestCtx::new("remote: { buttons: { lock: false, sound: false } }");
        let mut r = Rpc::new();
        rpc(&t.ctx, &mut r);
        let press = |args: Value| r.call("buttons.press", args);
        let e = press(json!({"id": "lock"})).await.unwrap_err();
        assert_eq!(e.key(), Some("server.error.screen_only"));
        let plugin = json!({"id": "lock", "_via": {"plugin": "x"}});
        let e = as_screen(press(plugin)).await.unwrap_err();
        assert_eq!(e.code(), "forbidden");
        for id in ["lock", "mute", "/bin/sh"] {
            let e = as_remote(press(json!({"id": id}))).await.unwrap_err();
            assert_eq!(e.code(), "not_found", "{id}");
        }
        let list = r.call("buttons.list", json!({})).await.unwrap();
        assert_eq!(list, json!({"items": []}));
    }
}
