//! macOS 메뉴 막대. Tauri 의 기본 메뉴는 영어로 고정이라 앱 언어로 새로 만들어 끼운다.

use tauri::menu::{
    AboutMetadata, HELP_SUBMENU_ID, Menu, MenuItem, PredefinedMenuItem as Item, Submenu,
    WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Emitter, Runtime};

use crate::quit;

pub(crate) const HELP_ID: &str = "help";

/// 앱 메뉴가 없는 OS 에서는 할 일이 없다.
pub(crate) fn sync<R: Runtime>(
    app: &AppHandle<R>,
    t: impl Fn(&str) -> String,
) -> tauri::Result<()> {
    if app.menu().is_some() {
        app.set_menu(build(app, t)?)?;
    }
    Ok(())
}

pub(crate) fn open_help(app: &AppHandle) {
    crate::show_main(app);
    let to = serde_json::json!({ "route": { "screen": "help" } });
    if let Err(e) = app.emit_to("main", "tting-task-manager://route", to) {
        tracing::warn!(error = %e, "help not opened");
    }
}

fn build<R: Runtime>(app: &AppHandle<R>, t: impl Fn(&str) -> String) -> tauri::Result<Menu<R>> {
    let info = app.package_info();
    let bundle = &app.config().bundle;
    let about = AboutMetadata {
        name: Some(info.name.clone()),
        version: Some(info.version.to_string()),
        copyright: bundle.copyright.clone(),
        authors: bundle.publisher.clone().map(|p| vec![p]),
        ..Default::default()
    };
    let line = || Item::separator(app);
    let app_menu = Submenu::with_items(
        app,
        &info.name,
        true,
        &[
            &Item::about(app, Some(&t("shell.menu.about")), Some(about))?,
            &line()?,
            &Item::services(app, Some(&t("shell.menu.services")))?,
            &line()?,
            &Item::hide(app, Some(&t("shell.menu.hide")))?,
            &Item::hide_others(app, Some(&t("shell.menu.hide_others")))?,
            &line()?,
            // 기본 끝내기는 답을 쓰는 일이 있어도 묻지 않고 끝낸다
            &MenuItem::with_id(
                app,
                quit::MENU_ID,
                t("shell.tray.quit"),
                true,
                Some("CmdOrCtrl+Q"),
            )?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        t("shell.menu.edit"),
        true,
        &[
            &Item::undo(app, Some(&t("shell.menu.undo")))?,
            &Item::redo(app, Some(&t("shell.menu.redo")))?,
            &line()?,
            &Item::cut(app, Some(&t("shell.menu.cut")))?,
            &Item::copy(app, Some(&t("shell.menu.copy")))?,
            &Item::paste(app, Some(&t("shell.menu.paste")))?,
            &Item::select_all(app, Some(&t("shell.menu.select_all")))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        t("shell.menu.view"),
        true,
        &[&Item::fullscreen(app, Some(&t("shell.menu.fullscreen")))?],
    )?;
    let window = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        t("shell.menu.window"),
        true,
        &[
            &Item::minimize(app, Some(&t("shell.menu.minimize")))?,
            &Item::maximize(app, Some(&t("shell.menu.zoom")))?,
            &line()?,
            &Item::close_window(app, Some(&t("shell.menu.close_window")))?,
        ],
    )?;
    let help = Submenu::with_id_and_items(
        app,
        HELP_SUBMENU_ID,
        t("shell.nav_help"),
        true,
        &[&MenuItem::with_id(
            app,
            HELP_ID,
            t("shell.nav_help"),
            true,
            None::<&str>,
        )?],
    )?;
    Menu::with_items(app, &[&app_menu, &edit, &view, &window, &help])
}
