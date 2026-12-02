//! Applies prepared palette and DPI resources to the owned native controls.
use super::{
    ACTION_STATUS, CONNECTION_INFO, CONNECTION_LIST, CONNECTION_TOGGLE, DISABLE, ENABLE,
    GEO_TOGGLE, HISTORY_RANGE, LIST, STATUS, State,
    controls::{CONNECTION_COLUMNS, PROCESS_COLUMNS},
    resources::DpiContext,
};
use traffic_monitor_rs::{localization as l10n, process_ranking::RankingColorMode};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Graphics::Gdi::{DeleteObject, InvalidateRect},
    UI::{
        Controls::{LVM_SETBKCOLOR, LVM_SETCOLUMNWIDTH, LVM_SETTEXTBKCOLOR, LVM_SETTEXTCOLOR},
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{GetDlgItem, IsWindow, SendMessageW, WM_SETFONT},
    },
};

impl State {
    pub(super) fn apply_color_mode(
        &self,
        hwnd: HWND,
        mode: RankingColorMode,
    ) -> windows::core::Result<()> {
        // Keep the requested preference even when only the native fallback is available.
        self.theme.color_mode.set(mode);
        // Preflight every destination before publishing colors. Custom brushes, when
        // available, are already owned; the native fallback borrows its system brush.
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool()
            || [
                self.controls.list.get(),
                self.controls.connection_list.get(),
                self.controls.status.get(),
                self.controls.connection_info.get(),
                self.controls.action_status.get(),
            ]
            .into_iter()
            .any(|control| !unsafe { IsWindow(Some(control)) }.as_bool())
        {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_HANDLE,
                l10n::text("ui.the_process_details_window_is_unavailable_for_theme_application"),
            ));
        }
        self.theme.dark.set(mode.is_dark());
        let (background, text) = self.theme.colors();
        let label = self.controls.status_label.borrow().clone();
        if let Some(label) = label {
            label.set_colors(background, text)?;
        }
        let background = isize::try_from(background).expect("24-bit COLORREF fits LPARAM");
        let text = isize::try_from(text).expect("24-bit COLORREF fits LPARAM");
        // SAFETY: scalar colors sent to live owned controls. No RefCell guard is
        // held across these synchronous, potentially reentrant native calls.
        unsafe {
            for list in [
                self.controls.list.get(),
                self.controls.connection_list.get(),
            ] {
                SendMessageW(list, LVM_SETBKCOLOR, None, Some(LPARAM(background)));
                SendMessageW(list, LVM_SETTEXTBKCOLOR, None, Some(LPARAM(background)));
                SendMessageW(list, LVM_SETTEXTCOLOR, None, Some(LPARAM(text)));
                InvalidateRect(Some(list), None, true).ok()?;
            }
            for control in [
                self.controls.status.get(),
                self.controls.connection_info.get(),
                self.controls.action_status.get(),
            ] {
                InvalidateRect(Some(control), None, true).ok()?;
            }
            for id in [
                HISTORY_RANGE,
                i32::try_from(ENABLE).expect("control ID"),
                i32::try_from(DISABLE).expect("control ID"),
                i32::try_from(CONNECTION_TOGGLE).expect("control ID"),
                i32::try_from(GEO_TOGGLE).expect("control ID"),
            ] {
                let control = GetDlgItem(Some(hwnd), id)?;
                InvalidateRect(Some(control), None, true).ok()?;
            }
            InvalidateRect(Some(hwnd), None, true).ok()?;
        }
        if let Some(error) = self.theme.error.borrow().as_ref() {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_FAIL,
                error.clone(),
            ));
        }
        Ok(())
    }
    pub(super) fn apply_dpi(&self, hwnd: HWND) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        // SAFETY: all children belong to this UI-thread window; each font remains live until
        // it has been replaced on every child. The last font is released after window destruction.
        unsafe {
            let native_dpi = GetDpiForWindow(hwnd).max(96);
            let dpi = i32::try_from(native_dpi).unwrap_or(96);
            if let Ok(font) = traffic_monitor_rs::native_ui_font::create_message_font(native_dpi) {
                for id in [
                    LIST,
                    STATUS,
                    ACTION_STATUS,
                    HISTORY_RANGE,
                    i32::try_from(ENABLE).expect("control id"),
                    i32::try_from(DISABLE).expect("control id"),
                    i32::try_from(CONNECTION_TOGGLE).expect("control id"),
                    CONNECTION_INFO,
                    CONNECTION_LIST,
                    i32::try_from(GEO_TOGGLE).expect("control id"),
                ] {
                    if let Ok(child) = GetDlgItem(Some(hwnd), id) {
                        SendMessageW(
                            child,
                            WM_SETFONT,
                            Some(WPARAM(font.0 as usize)),
                            Some(LPARAM(1)),
                        );
                    }
                }
                let old = self.theme.font.replace(font);
                if !old.is_invalid() {
                    let _ = DeleteObject(old.into());
                }
            }
            for (index, (_, width)) in PROCESS_COLUMNS.into_iter().enumerate() {
                SendMessageW(
                    self.controls.list.get(),
                    LVM_SETCOLUMNWIDTH,
                    Some(WPARAM(index)),
                    Some(LPARAM((width * dpi / 96) as isize)),
                );
            }
            for (index, (_, width)) in CONNECTION_COLUMNS.into_iter().enumerate() {
                let width = if index == 4 && !self.connections.geo.settings.get().enabled {
                    0
                } else {
                    width
                };
                SendMessageW(
                    self.controls.connection_list.get(),
                    LVM_SETCOLUMNWIDTH,
                    Some(WPARAM(index)),
                    Some(LPARAM((width * dpi / 96) as isize)),
                );
            }
        }
    }
}
