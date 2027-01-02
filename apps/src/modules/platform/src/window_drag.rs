//! 제목 줄로 창을 끄는 동안 본다: 커서 아래에 다른 창이 있는가, 놓았는가 (떼어 낸 창을 앱 창으로 되돌리기).
//! 커서와 창 자리를 읽기만 해서 권한이 필요 없다. Linux 는 Wayland 가 둘 다 알려 주지 않아 늘 `None` 이다.

use raw_window_handle::HasWindowHandle;

/// 창 안에서의 자리. 왼쪽 위가 (0, 0), 오른쪽 아래가 (1, 1)
pub type Within = (f64, f64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragStep {
    /// 끄는 중. 끌고 있는 창을 빼고 커서 바로 아래에 있는 것이 그 창이면 그 안의 자리
    Moving(Option<Within>),
    Dropped,
    /// 놓기 전에 그만두었다 (Windows 의 Esc)
    Canceled,
}

/// 끌고 있는 창 `dragged` 와, 놓일 수 있는 창 `target`
#[derive(Debug, Clone, Copy)]
pub struct WindowDrag {
    dragged: isize,
    target: isize,
}

impl WindowDrag {
    /// 창이 움직였을 때 메인 스레드에서 부른다. 사람이 끄는 것이 아니면(앱이 옮김 · 크기 바꾸기) None
    pub fn begin(dragged: &impl HasWindowHandle, target: &impl HasWindowHandle) -> Option<Self> {
        let dragged = imp::id(dragged)?;
        let target = imp::id(target)?;
        imp::is_moving(dragged).then_some(Self { dragged, target })
    }

    /// 지금 모습. 아무 스레드에서나 부른다
    pub fn step(&self) -> DragStep {
        imp::step(self.dragged, self.target)
    }
}

#[cfg(any(target_os = "macos", windows, test))]
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[cfg(any(target_os = "macos", windows, test))]
impl Rect {
    fn within(&self, (x, y): (f64, f64)) -> Option<Within> {
        let at = ((x - self.x) / self.w, (y - self.y) / self.h);
        let ok = |v: f64| (0.0..1.0).contains(&v);
        (ok(at.0) && ok(at.1)).then_some(at)
    }
}

/// 앞에서 뒤로 늘어놓은 창 가운데 커서가 든 첫 창이 `target` 이면 그 안의 자리
#[cfg(any(target_os = "macos", windows, test))]
fn first_under(
    front_to_back: impl IntoIterator<Item = (isize, Rect)>,
    cursor: (f64, f64),
    target: isize,
) -> Option<Within> {
    let (id, at) = front_to_back
        .into_iter()
        .find_map(|(id, r)| Some((id, r.within(cursor)?)))?;
    (id == target).then_some(at)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{DragStep, Rect, Within, first_under};
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSView;
    use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType, CGRect};
    use objc2_core_graphics::{
        CGEvent, CGEventSource, CGEventSourceStateID, CGMouseButton,
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGWindowAlpha, kCGWindowBounds, kCGWindowNumber,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub(super) fn id(w: &impl HasWindowHandle) -> Option<isize> {
        MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(h) = w.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: 살아 있는 창의 NSView 이고 메인 스레드다.
        let window = unsafe { h.ns_view.cast::<NSView>().as_ref() }.window()?;
        // 가장자리를 끌어 크기를 바꾸는 중에도 창이 움직인다
        (!window.inLiveResize()).then(|| window.windowNumber())
    }

    fn held() -> bool {
        CGEventSource::button_state(
            CGEventSourceStateID::CombinedSessionState,
            CGMouseButton::Left,
        )
    }

    pub(super) fn is_moving(_: isize) -> bool {
        held()
    }

    pub(super) fn step(dragged: isize, target: isize) -> DragStep {
        match held() {
            true => DragStep::Moving(over(dragged, target)),
            false => DragStep::Dropped,
        }
    }

    fn over(dragged: isize, target: isize) -> Option<Within> {
        let event = CGEvent::new(None)?;
        let p = CGEvent::location(Some(&event));
        let below = CGWindowListCopyWindowInfo(
            CGWindowListOption::OptionOnScreenBelowWindow,
            u32::try_from(dragged).ok()?,
        )?;
        // SAFETY: 창 목록은 문자열 키 사전의 배열이다.
        let below = unsafe { below.cast_unchecked::<CFDictionary<CFString, CFType>>() };
        first_under(below.iter().filter_map(|w| seen(&w)), (p.x, p.y), target)
    }

    fn seen(w: &CFDictionary<CFString, CFType>) -> Option<(isize, Rect)> {
        // SAFETY: CoreGraphics 가 내는 상수 키다.
        let (number, alpha, bounds) = unsafe { (kCGWindowNumber, kCGWindowAlpha, kCGWindowBounds) };
        let id = w.get(number)?.downcast_ref::<CFNumber>()?.as_i64()?;
        // 다 비치는 창은 눈에 보이지 않는다
        if w.get(alpha)?.downcast_ref::<CFNumber>()?.as_f64()? <= 0.0 {
            return None;
        }
        let b = w.get(bounds)?;
        let mut r = CGRect::default();
        // SAFETY: `kCGWindowBounds` 의 값은 CGRect 를 담은 사전이다.
        let got = unsafe {
            CGRectMakeWithDictionaryRepresentation(b.downcast_ref::<CFDictionary>(), &mut r)
        };
        got.then_some((
            id as isize,
            Rect {
                x: r.origin.x,
                y: r.origin.y,
                w: r.size.width,
                h: r.size.height,
            },
        ))
    }
}

#[cfg(windows)]
mod imp {
    use super::{DragStep, Rect, Within, first_under};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GUI_INMOVESIZE, GUITHREADINFO, GW_HWNDNEXT, GWL_EXSTYLE, GetClientRect, GetCursorPos,
        GetGUIThreadInfo, GetSystemMetrics, GetWindow, GetWindowLongPtrW, GetWindowRect,
        GetWindowThreadProcessId, HTBOTTOMRIGHT, HTLEFT, IsIconic, IsWindowVisible, SM_SWAPBUTTON,
        SendMessageW, WM_NCHITTEST, WS_EX_TRANSPARENT,
    };

    pub(super) fn id(w: &impl HasWindowHandle) -> Option<isize> {
        match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
            _ => None,
        }
    }

    fn held() -> bool {
        // SAFETY: 설정 하나와 단추 하나의 상태를 읽기만 한다.
        unsafe {
            let button = match GetSystemMetrics(SM_SWAPBUTTON) {
                0 => VK_LBUTTON,
                _ => VK_RBUTTON,
            };
            (GetAsyncKeyState(i32::from(button)) as u16) & 0x8000 != 0
        }
    }

    /// 제목 줄이나 가장자리를 잡아 창을 옮기거나 크기를 바꾸는 중이다
    fn in_move_loop(w: HWND) -> bool {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            // SAFETY: 숫자와 포인터뿐인 C 구조체다.
            ..unsafe { std::mem::zeroed() }
        };
        // SAFETY: 창의 스레드가 무엇을 하는지 읽기만 한다.
        unsafe {
            let thread = GetWindowThreadProcessId(w, std::ptr::null_mut());
            GetGUIThreadInfo(thread, &mut info) != 0 && info.flags & GUI_INMOVESIZE != 0
        }
    }

    fn cursor() -> Option<POINT> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: 커서 자리를 읽기만 한다.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some(p)
    }

    pub(super) fn is_moving(w: isize) -> bool {
        let w = w as HWND;
        if !held() || !in_move_loop(w) {
            return false;
        }
        // 가장자리를 잡았으면 크기를 바꾸는 중이다
        cursor().is_some_and(|p| {
            let at = ((p.y & 0xFFFF) << 16 | (p.x & 0xFFFF)) as u32 as isize;
            // SAFETY: 이 스레드의 창에 자리가 무엇인지 묻는다.
            let hit = unsafe { SendMessageW(w, WM_NCHITTEST, 0, at) } as u32;
            !(HTLEFT..=HTBOTTOMRIGHT).contains(&hit)
        })
    }

    pub(super) fn step(dragged: isize, target: isize) -> DragStep {
        if !held() {
            DragStep::Dropped
        } else if in_move_loop(dragged as HWND) {
            DragStep::Moving(over(dragged, target))
        } else {
            DragStep::Canceled
        }
    }

    fn over(dragged: isize, target: isize) -> Option<Within> {
        let p = cursor()?;
        // SAFETY: 창 순서를 따라가며 읽기만 한다. 그 사이 닫힌 창이면 null 이 온다.
        let next = |w: &HWND| {
            let n = unsafe { GetWindow(*w, GW_HWNDNEXT) };
            (!n.is_null()).then_some(n)
        };
        let below = std::iter::successors(next(&(dragged as HWND)), next);
        first_under(
            below.filter_map(|w| Some((w as isize, seen(w, target)?))),
            (f64::from(p.x), f64::from(p.y)),
            target,
        )
    }

    /// 눈에 보이고 누름을 받는 창의 자리. `target` 은 웹뷰가 그려지는 안쪽만 잰다
    fn seen(w: HWND, target: isize) -> Option<Rect> {
        let mut cloaked = 0u32;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: 창 하나의 모습과 자리를 읽기만 한다.
        unsafe {
            if IsWindowVisible(w) == 0
                || IsIconic(w) != 0
                || GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0
            {
                return None;
            }
            // 다른 가상 데스크톱의 창과 멈춰 둔 앱의 창은 보이는 창으로 나오지만 가려져 있다
            DwmGetWindowAttribute(
                w,
                DWMWA_CLOAKED as u32,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            if cloaked != 0 {
                return None;
            }
            if w as isize == target {
                let mut from = POINT { x: 0, y: 0 };
                if GetClientRect(w, &mut r) == 0 || ClientToScreen(w, &mut from) == 0 {
                    return None;
                }
                r = RECT {
                    left: from.x,
                    top: from.y,
                    right: from.x + r.right,
                    bottom: from.y + r.bottom,
                };
            } else if GetWindowRect(w, &mut r) == 0 {
                return None;
            }
        }
        Some(Rect {
            x: f64::from(r.left),
            y: f64::from(r.top),
            w: f64::from(r.right - r.left),
            h: f64::from(r.bottom - r.top),
        })
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    use super::DragStep;
    use raw_window_handle::HasWindowHandle;

    pub(super) fn id(_: &impl HasWindowHandle) -> Option<isize> {
        None
    }

    pub(super) fn is_moving(_: isize) -> bool {
        false
    }

    pub(super) fn step(_: isize, _: isize) -> DragStep {
        DragStep::Canceled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: isize = 7;
    const APP_AT: Rect = Rect {
        x: 100.0,
        y: 50.0,
        w: 1000.0,
        h: 500.0,
    };

    #[test]
    fn the_place_is_told_as_a_share_of_the_window() {
        assert_eq!(
            first_under([(APP, APP_AT)], (600.0, 75.0), APP),
            Some((0.5, 0.05))
        );
        for out in [(99.0, 75.0), (1100.0, 75.0), (600.0, 49.0), (600.0, 550.0)] {
            assert_eq!(first_under([(APP, APP_AT)], out, APP), None, "{out:?}");
        }
    }

    #[test]
    fn a_window_in_front_of_the_app_hides_it_only_where_it_is() {
        let other = Rect { w: 200.0, ..APP_AT };
        let windows = [(3, other), (APP, APP_AT)];
        assert_eq!(first_under(windows, (150.0, 75.0), APP), None);
        assert_eq!(first_under(windows, (600.0, 75.0), APP), Some((0.5, 0.05)));
        assert_eq!(first_under([(3, APP_AT)], (600.0, 75.0), APP), None);
    }

    #[test]
    fn an_empty_window_holds_nothing() {
        let empty = Rect {
            w: 0.0,
            h: 0.0,
            ..APP_AT
        };
        assert_eq!(empty.within((100.0, 50.0)), None);
    }
}
