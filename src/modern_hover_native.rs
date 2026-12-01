//! UI-thread policy for a retained, borderless `WinUI` hover surface.
#![allow(
    unsafe_code,
    reason = "owned WinUI HWND styles, activation and work-area placement"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::super::{Action, Controller, HoverAction};
use traffic_monitor_rs::ranking_interactions::{
    HoverCardBridge, HoverCardPresentation, popup_position,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
                DwmSetWindowAttribute,
            },
            Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
                MonitorFromWindow,
            },
        },
        System::Threading::GetCurrentThreadId,
        UI::{
            Controls::MARGINS,
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                CallNextHookEx, GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowRect,
                GetWindowTextW, HCBT_ACTIVATE, HHOOK, HTCLIENT, HWND_TOPMOST, IsWindowVisible,
                MA_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
                SetWindowsHookExW, ShowWindow, UnhookWindowsHookEx, WH_CBT, WM_CLOSE,
                WM_CONTEXTMENU, WM_MOUSEACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST,
                WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX,
                WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
            },
        },
    },
    core::Result,
};

pub(super) fn title() -> &'static str {
    super::super::tr("ui.hover_window_title")
}
pub(super) const WIDTH_DIP: i32 = 600;
pub(super) const HEIGHT_DIP: i32 = 320;
const SUBCLASS: usize = 35;

fn fitted_size(work: RECT, dpi: u32) -> (i32, i32) {
    let margin = (i64::from(dpi) * 4 / 96).max(4);
    let available_width = (i64::from(work.right) - i64::from(work.left) - 2 * margin).max(1);
    let available_height = (i64::from(work.bottom) - i64::from(work.top) - 2 * margin).max(1);
    let width = (i64::from(WIDTH_DIP) * i64::from(dpi) / 96)
        .min(available_width)
        .min(available_height * i64::from(WIDTH_DIP) / i64::from(HEIGHT_DIP))
        .max(1);
    let height = (width * i64::from(HEIGHT_DIP) / i64::from(WIDTH_DIP)).max(1);
    (
        i32::try_from(width).unwrap_or(i32::MAX),
        i32::try_from(height).unwrap_or(i32::MAX),
    )
}

/// Reactor 0.101 always calls Window.Activate when opening a component window.
/// This thread-local CBT hook rejects activation of our uniquely titled hover surface only.
pub(in super::super) struct ActivationGuard(HHOOK);
impl ActivationGuard {
    pub(in super::super) fn install() -> Result<Self> {
        // SAFETY: a same-thread hook with a static callback; the guard outlives App::run.
        unsafe { SetWindowsHookExW(WH_CBT, Some(activation), None, GetCurrentThreadId()).map(Self) }
    }
}
impl Drop for ActivationGuard {
    fn drop(&mut self) {
        // SAFETY: this thread owns the hook and all its callbacks have returned.
        unsafe {
            let _ = UnhookWindowsHookEx(self.0);
        }
    }
}
unsafe extern "system" fn activation(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: CBT supplies a live same-thread HWND for HCBT_ACTIVATE; other codes are forwarded.
    unsafe {
        if u32::try_from(code).ok() == Some(HCBT_ACTIVATE) {
            let mut text = [0; 64];
            let length = GetWindowTextW(HWND(wp.0 as *mut _), &mut text);
            if String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)]) == title() {
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, code, wp, lp)
    }
}

struct Policy {
    controller: Controller,
    bridge: HoverCardBridge,
}
pub(super) fn configure(
    raw: *mut core::ffi::c_void,
    controller: Controller,
    bridge: &HoverCardBridge,
) -> Result<()> {
    let hwnd = HWND(raw);
    // SAFETY: Reactor runs this on the HWND's owning STA. The subclass owns Policy until NCDESTROY.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        let policy = Box::into_raw(Box::new(Policy {
            controller,
            bridge: bridge.clone(),
        }));
        if !SetWindowSubclass(hwnd, Some(window_policy), SUBCLASS, policy as usize).as_bool() {
            drop(Box::from_raw(policy));
            return Err(windows::core::Error::from_thread());
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let removed = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            (style & !isize::try_from(removed.0).expect("style fits"))
                | isize::try_from((WS_POPUP | WS_THICKFRAME).0).expect("style fits"),
        );
        let extended = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            (extended & !isize::try_from(WS_EX_APPWINDOW.0).expect("style fits"))
                | isize::try_from((WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0).expect("style fits"),
        );
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )?;
        // DWM supplies shadow/corners where supported; opaque WinUI content also works on Windows 10.
        let _ = DwmExtendFrameIntoClientArea(
            hwnd,
            &MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            },
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            u32::try_from(std::mem::size_of_val(&corner)).expect("DWM enum fits"),
        );
        bridge.set_window(raw as isize);
    }
    Ok(())
}

pub(super) fn present(raw: *mut core::ffi::c_void, request: HoverCardPresentation) -> Result<()> {
    let hwnd = HWND(raw);
    let _context = traffic_monitor_rs::native_ui_dpi::enter(hwnd)?;
    // SAFETY: all writes target the same-thread hover HWND; anchor rectangles are copied values.
    unsafe {
        if !request.visible {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            return Ok(());
        }
        let monitor = MonitorFromRect(&raw const request.anchor, MONITOR_DEFAULTTONEAREST);
        if MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != monitor {
            SetWindowPos(
                hwnd,
                None,
                request.anchor.left,
                request.anchor.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        let dpi = GetDpiForWindow(hwnd).max(96);
        let mut info = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).expect("monitor info fits"),
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &raw mut info).ok()?;
        let bounds = popup_position(
            request.anchor,
            info.rcWork,
            fitted_size(info.rcWork, dpi),
            dpi,
            &[],
        );
        let mut current = RECT::default();
        GetWindowRect(hwnd, &raw mut current)?;
        if current != bounds {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                SWP_NOACTIVATE,
            )?;
        }
        if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
    Ok(())
}

unsafe extern "system" fn window_policy(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: the same-thread subclass retains its Policy until its unique NCDESTROY notification.
    unsafe {
        let policy = &*(data as *const Policy);
        match message {
            WM_NCCALCSIZE => return LRESULT(0),
            WM_NCHITTEST => return LRESULT(isize::try_from(HTCLIENT).expect("hit-test code fits")),
            WM_MOUSEACTIVATE => {
                return LRESULT(isize::try_from(MA_NOACTIVATE).expect("activation code fits"));
            }
            WM_CLOSE | WM_CONTEXTMENU => {
                policy.controller.send(Action::Hover(HoverAction::Close));
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                policy.bridge.set_window(0);
                let _ = RemoveWindowSubclass(hwnd, Some(window_policy), SUBCLASS);
                drop(Box::from_raw(data as *mut Policy));
            }
            _ => {}
        }
        DefSubclassProc(hwnd, message, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_card_keeps_both_columns_and_footer_in_small_high_dpi_work_areas() {
        let large = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        assert_eq!(fitted_size(large, 96), (600, 320));
        assert_eq!(fitted_size(large, 192), (1200, 640));
        for work in [
            large,
            RECT {
                left: -800,
                top: -100,
                right: 0,
                bottom: 300,
            },
        ] {
            for dpi in [96, 144, 192, 288, 384] {
                let (width, height) = fitted_size(work, dpi);
                let placed = popup_position(
                    RECT {
                        left: work.left,
                        top: work.bottom,
                        right: work.left + 100,
                        bottom: work.bottom + 40,
                    },
                    work,
                    (width, height),
                    dpi,
                    &[],
                );
                assert_eq!(
                    (placed.right - placed.left, placed.bottom - placed.top),
                    (width, height)
                );
                assert!(
                    placed.left >= work.left
                        && placed.right <= work.right
                        && placed.top >= work.top
                        && placed.bottom <= work.bottom
                );
                assert!(
                    (width * HEIGHT_DIP - height * WIDTH_DIP).abs() < WIDTH_DIP,
                    "preserve the Viewbox's aspect ratio rather than clipping rows"
                );
            }
        }
    }
}
