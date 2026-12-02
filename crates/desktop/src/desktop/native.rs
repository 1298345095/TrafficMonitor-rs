//! Win32 window lifetime and the small native operations shared by desktop adapters.

use super::{TITLE, modern_ui, state::WindowState};
use traffic_monitor_rs::localization;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        DestroyWindow, GWLP_USERDATA, GetCursorPos, GetWindowLongPtrW, HMENU, IsWindow,
        MB_ICONERROR, MB_OK, MessageBoxW, PostMessageW, SetForegroundWindow, TPM_RIGHTBUTTON,
        TrackPopupMenu, WM_NULL,
    },
};
use windows_strings::PCWSTR;

pub(super) struct DesktopWindow(pub(super) HWND);
impl Drop for DesktopWindow {
    fn drop(&mut self) {
        // SAFETY: the boxed state outlives this wrapper. Join WinUI even on an early-return path,
        // before the controller HWND that receives its value-only messages can be destroyed.
        let pointer = unsafe { GetWindowLongPtrW(self.0, GWLP_USERDATA) } as *const WindowState;
        if let Some(state) = unsafe { pointer.as_ref() } {
            state.modern.ui.borrow_mut().take();
        }
        // SAFETY: the wrapper only holds this thread's created window; it is destroyed once.
        unsafe {
            if IsWindow(Some(self.0)).as_bool() {
                let _ = DestroyWindow(self.0);
            }
        }
    }
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) fn restore(hwnd: HWND) {
    // SAFETY: callbacks supply this controller's live window and stable boxed state.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
    if let Some(state) = unsafe { pointer.as_ref() } {
        let shown = state
            .modern
            .ui
            .borrow()
            .as_ref()
            .is_some_and(modern_ui::ModernUi::show);
        if !shown {
            state.modern_ui_failed(
                hwnd,
                localization::text("ui.the_window_is_not_ready_yet_try_again_shortly"),
            );
        }
    }
}
pub(super) fn show_popup(
    hwnd: HWND,
    popup: HMENU,
    position: Option<windows::Win32::Foundation::POINT>,
) {
    let mut point = position.unwrap_or_default();
    // SAFETY: all handles belong to this UI thread. No state borrow crosses the modal menu loop.
    unsafe {
        if position.is_none() && GetCursorPos(&raw mut point).is_err() {
            return;
        }
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(popup, TPM_RIGHTBUTTON, point.x, point.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

pub fn show_error(message: &str) {
    let message = wide(message);
    // SAFETY: message buffer and title remain valid for the synchronous error dialog.
    unsafe {
        let _ = MessageBoxW(None, PCWSTR(message.as_ptr()), TITLE, MB_OK | MB_ICONERROR);
    }
}
