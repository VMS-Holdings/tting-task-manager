//! 할 일 방에서 떼어 낸 Run · 결과물의 창 (`#/pop?...`). 하나에 창 하나이고, 이미 떠 있으면 그 창을 앞으로 가져온다.

use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::desk::{Area, area_of};

const PREFIX: &str = "pop-";
const SIZE: (f64, f64) = (760.0, 820.0);
const MIN: (f64, f64) = (480.0, 480.0);
/// 끌어 놓은 자리가 제목 줄 안에 오게 하는 거리와, 메뉴로 연 창을 비껴 놓는 거리 (논리 픽셀)
const GRIP: (f64, f64) = (120.0, 14.0);
const STEP: f64 = 32.0;

fn label_of(id: &str) -> Option<String> {
    let ok = (1..=80).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'));
    ok.then(|| format!("{PREFIX}{id}"))
}

/// 창이 화면 밖으로 나가지 않는 왼쪽 위 자리. 화면보다 큰 창은 왼쪽 위에 맞춘다
fn keep_in(a: &Area, size: (i32, i32), at: (i32, i32)) -> (i32, i32) {
    let fit = |v: i32, from: i32, room: i32, len: i32| v.min(from + room - len).max(from);
    (fit(at.0, a.x, a.w, size.0), fit(at.1, a.y, a.h, size.1))
}

fn place(app: &AppHandle, w: &WebviewWindow, dropped: bool) -> Option<PhysicalPosition<i32>> {
    let open = app
        .webview_windows()
        .keys()
        .filter(|l| l.starts_with(PREFIX))
        .count();
    let (x, y) = if dropped {
        let c = app.cursor_position().ok()?;
        (c.x, c.y)
    } else {
        let p = app.get_webview_window("main")?.outer_position().ok()?;
        (f64::from(p.x), f64::from(p.y))
    };
    let m = app
        .monitor_from_point(x, y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let k = m.scale_factor();
    let (dx, dy) = match dropped {
        true => (-GRIP.0, -GRIP.1),
        false => (STEP * open as f64, STEP * open as f64),
    };
    let size = w.outer_size().ok()?;
    let at = ((x + dx * k) as i32, (y + dy * k) as i32);
    let (x, y) = keep_in(&area_of(&m), (size.width as i32, size.height as i32), at);
    Some(PhysicalPosition::new(x, y))
}

/// Windows 에서는 동기 명령 안에서 창을 만들면 멈추므로 `async` 로 둔다.
#[tauri::command]
pub(crate) async fn pop_open(
    app: AppHandle,
    id: String,
    hash: String,
    title: String,
    dropped: bool,
) -> Result<(), String> {
    let label = label_of(&id).ok_or("bad window id")?;
    if !hash.starts_with("#/pop?") {
        return Err("bad window address".into());
    }
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.unminimize();
        let _ = w.show();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let w = WebviewWindowBuilder::new(
        &app,
        &label,
        WebviewUrl::App(format!("index.html{hash}").into()),
    )
    .title(title)
    .inner_size(SIZE.0, SIZE.1)
    .min_inner_size(MIN.0, MIN.1)
    .disable_drag_drop_handler()
    .background_throttling(BackgroundThrottlingPolicy::Throttle)
    .visible(false)
    .build()
    .map_err(|e| e.to_string())?;
    if let Some(p) = place(&app, &w, dropped) {
        let _ = w.set_position(p);
    }
    w.show().map_err(|e| e.to_string())?;
    w.set_focus().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_named_after_what_it_shows() {
        assert_eq!(label_of("run:01MACH").as_deref(), Some("pop-run:01MACH"));
        for bad in ["", "run/1", "main window", "*"] {
            assert_eq!(label_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_window_stays_inside_the_screen() {
        let area = Area {
            x: 0,
            y: 25,
            w: 1440,
            h: 795,
        };
        assert_eq!(keep_in(&area, (760, 700), (300, 60)), (300, 60));
        assert_eq!(keep_in(&area, (760, 700), (1400, 700)), (680, 120));
        assert_eq!(keep_in(&area, (760, 700), (-90, -40)), (0, 25));
        assert_eq!(keep_in(&area, (760, 900), (10, 400)), (10, 25));
    }
}
