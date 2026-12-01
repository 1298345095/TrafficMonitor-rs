//! Win32 window lifetime and the small native operations shared by desktop adapters.

use super::{CONNECTION_CHOICE, TITLE, TRAY_SETTINGS, modern_ui, state::WindowState};
use traffic_monitor_rs::{
    localization, native_metric_label as metric_label, native_ui_dpi::create_window,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            CBS_DROPDOWNLIST, DestroyWindow, ES_AUTOHSCROLL, ES_READONLY, GWLP_USERDATA,
            GetCursorPos, GetWindowLongPtrW, HMENU, IsWindow, MB_ICONERROR, MB_OK, MessageBoxW,
            PostMessageW, SW_RESTORE, SetForegroundWindow, ShowWindow, TPM_RIGHTBUTTON,
            TrackPopupMenu, WINDOW_EX_STYLE, WINDOW_STYLE, WM_NULL, WS_CHILD, WS_TABSTOP,
            WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{PCWSTR, w},
};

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

pub(super) fn create_metric_controls(hwnd: HWND, state: &WindowState) -> windows::core::Result<()> {
    // SAFETY: all controls are children owned by the current UI thread; creation copies strings.
    unsafe {
        state.controls.connection.set(create_window(
            WINDOW_EX_STYLE::default(),
            w!("COMBOBOX"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            20,
            60,
            620,
            220,
            Some(hwnd),
            Some(HMENU(usize::from(CONNECTION_CHOICE) as *mut _)),
            None,
            None,
        )?);
        let mut labels = [HWND::default(); 4];
        for (index, label) in labels.iter_mut().enumerate() {
            *label = create_window(
                WINDOW_EX_STYLE::default(),
                if index == 2 { w!("EDIT") } else { w!("STATIC") },
                PCWSTR(wide(localization::text("ui.sampling_2")).as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | if index == 2 {
                        WS_TABSTOP | WINDOW_STYLE((ES_READONLY | ES_AUTOHSCROLL) as u32)
                    } else {
                        WINDOW_STYLE::default()
                    },
                20,
                100 + i32::try_from(index).expect("four labels") * 30,
                620,
                28,
                Some(hwnd),
                Some(HMENU((1201 + index) as *mut _)),
                None,
                None,
            )?;
            metric_label::install(*label)?;
        }
        state.controls.metrics.set(labels);
        create_window(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(wide(localization::text("ui.tray_icon_settings")).as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            20,
            485,
            220,
            30,
            Some(hwnd),
            Some(HMENU(usize::from(TRAY_SETTINGS) as *mut _)),
            None,
            None,
        )?;
    }
    Ok(())
}

pub(super) fn restore(hwnd: HWND) {
    // SAFETY: every caller supplies this controller's live HWND on its owner thread.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
    if let Some(state) = unsafe { pointer.as_ref() } {
        if state
            .modern
            .ui
            .borrow()
            .as_ref()
            .is_some_and(modern_ui::ModernUi::show)
        {
            return;
        }
    }
    // SAFETY: callback supplies this thread's live top-level window.
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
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
