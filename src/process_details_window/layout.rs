//! Native geometry, status measurement, and persisted outer dimensions.
use super::{
    CONNECTION_TOGGLE, DISABLE, ENABLE, GEO_TOGGLE, HISTORY_RANGE, REFRESH_TIMER, State,
    resources::DpiContext, wide,
};
use traffic_monitor_rs::{localization as l10n, process_details::ProcessDetailsSettings};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            DT_CALCRECT, DT_WORDBREAK, DrawTextW, GetDC, HGDIOBJ, RDW_ALLCHILDREN, RDW_ERASE,
            RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, ReleaseDC, SelectObject,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                GetClientRect, GetDlgItem, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
                IsIconic, IsZoomed, MoveWindow, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
                SendMessageW, SetTimer, SetWindowPos, SetWindowTextW, ShowWindow, WM_GETFONT,
            },
        },
    },
    core::PCWSTR,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Layout {
    width: i32,
    height: i32,
    dpi: i32,
    status_height: i32,
    connections: bool,
    historical: bool,
}
impl State {
    pub(super) fn save(&self, hwnd: HWND) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        let mut rect = RECT::default();
        // SAFETY: writable RECT receives the live window's bounds; minimized/maximized size isn't persisted.
        unsafe {
            if !IsIconic(hwnd).as_bool()
                && !IsZoomed(hwnd).as_bool()
                && GetWindowRect(hwnd, &raw mut rect).is_ok()
            {
                let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
                let mut settings = self.settings.borrow_mut();
                settings.width = ((rect.right - rect.left) * 96 / dpi).clamp(640, 4000);
                settings.height = ((rect.bottom - rect.top) * 96 / dpi).clamp(360, 2400);
            }
        }
        self.presentation
            .error
            .replace(self.settings.borrow().save(&self.root).err().map(|error| {
                l10n::format(
                    "ui.could_not_save",
                    &[
                        &self.root.join("process-details.json").display().to_string(),
                        &error.to_string(),
                    ],
                )
            }));
    }
    pub(super) fn status_height(&self, width: i32, minimum: i32) -> i32 {
        // SAFETY: layout runs on the owning UI thread. The status buffer/font and RECT
        // remain live through synchronous measurement; the borrowed font is restored
        // and the acquired status DC is released before returning, with no fallible exits.
        unsafe {
            let status = self.controls.status.get();
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(status)).unwrap_or(0) + 1];
            let count = usize::try_from(GetWindowTextW(status, &mut text)).unwrap_or(0);
            if count == 0 {
                return minimum;
            }
            text.truncate(count);
            let dc = GetDC(Some(status));
            if dc.is_invalid() {
                return minimum;
            }
            let font = HGDIOBJ(SendMessageW(status, WM_GETFONT, None, None).0 as *mut _);
            let previous = SelectObject(dc, font);
            let mut bounds = RECT {
                right: width.max(1),
                ..Default::default()
            };
            let height = DrawTextW(dc, &mut text, &raw mut bounds, DT_CALCRECT | DT_WORDBREAK);
            SelectObject(dc, previous);
            ReleaseDC(Some(status), dc);
            minimum.max(height)
        }
    }
    pub(super) fn layout(&self, hwnd: HWND) {
        if self.controls.list.get().is_invalid() {
            return;
        }
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        let mut rect = RECT::default();
        // SAFETY: bounds/child handles belong to this window; sizes remain positive at the minimum size.
        unsafe {
            if GetClientRect(hwnd, &raw mut rect).is_err() {
                return;
            }
            let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
            let scale = |value| value * dpi / 96;
            let margin = scale(12);
            let status_height = self.status_height(rect.right - 2 * margin, scale(52));
            let layout = Layout {
                width: rect.right,
                height: rect.bottom,
                dpi,
                status_height,
                connections: self.connections.open.get(),
                historical: self.table.history_range.get().is_some(),
            };
            if self.presentation.last_layout.replace(Some(layout)) == Some(layout) {
                return;
            }
            self.position_controls(hwnd, rect, dpi, status_height);
        }
    }
    pub(super) fn position_controls(&self, hwnd: HWND, rect: RECT, dpi: i32, status_height: i32) {
        let scale = |value| value * dpi / 96;
        let margin = scale(12);
        // SAFETY: the UI owner measured these bounds and still owns every child control.
        unsafe {
            let status_growth = status_height - scale(52);
            let buttons_y = scale(68) + status_growth;
            let actions_top = scale(100) + status_growth;
            let top = scale(156) + status_growth;
            let _ = MoveWindow(
                self.controls.status.get(),
                margin,
                margin,
                rect.right - 2 * margin,
                status_height,
                false,
            );
            for (id, x) in [
                (ENABLE, 12),
                (DISABLE, 168),
                (CONNECTION_TOGGLE, 324),
                (GEO_TOGGLE, 480),
            ] {
                if let Ok(control) = GetDlgItem(Some(hwnd), i32::try_from(id).expect("id")) {
                    let width = if id == GEO_TOGGLE { 132 } else { 144 };
                    let _ =
                        MoveWindow(control, scale(x), buttons_y, scale(width), scale(28), false);
                    if id == CONNECTION_TOGGLE {
                        let _ = EnableWindow(control, self.table.history_range.get().is_none());
                    }
                }
            }
            if let Ok(control) = GetDlgItem(Some(hwnd), HISTORY_RANGE) {
                let _ = MoveWindow(control, margin, actions_top, scale(300), scale(220), false);
            }
            let _ = MoveWindow(
                self.controls.action_status.get(),
                scale(324),
                actions_top,
                rect.right - scale(336),
                scale(48),
                false,
            );
            let available = (rect.bottom - top - margin).max(1);
            let main_height = if self.connections.open.get() {
                (available - scale(72)) / 2
            } else {
                available
            };
            let _ = MoveWindow(
                self.controls.list.get(),
                margin,
                top,
                rect.right - 2 * margin,
                main_height.max(1),
                false,
            );
            let info_top = top + main_height + scale(4);
            let connection_top = info_top + scale(64) + scale(4);
            let _ = MoveWindow(
                self.controls.connection_info.get(),
                margin,
                info_top,
                rect.right - 2 * margin,
                scale(64),
                false,
            );
            let _ = MoveWindow(
                self.controls.connection_list.get(),
                margin,
                connection_top,
                rect.right - 2 * margin,
                (rect.bottom - margin - connection_top).max(1),
                false,
            );
            let visible = if self.connections.open.get() {
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNA
            } else {
                SW_HIDE
            };
            let _ = ShowWindow(self.controls.connection_info.get(), visible);
            let _ = ShowWindow(self.controls.connection_list.get(), visible);
            if let Ok(button) =
                GetDlgItem(Some(hwnd), i32::try_from(CONNECTION_TOGGLE).expect("id"))
            {
                let text = wide(l10n::text(if self.connections.open.get() {
                    "ui.hide_connections"
                } else {
                    "ui.connections"
                }));
                let _ = SetWindowTextW(button, PCWSTR(text.as_ptr()));
            }
            // A growing status moves controls across each other's former bounds. Repaint the
            // completed layout together so copied child pixels cannot survive in another control.
            let _ = RedrawWindow(
                Some(hwnd),
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
    }
    pub(super) fn apply_settings(
        &self,
        hwnd: HWND,
        settings: &ProcessDetailsSettings,
    ) -> std::io::Result<()> {
        let _dpi_context = DpiContext::enter().map_err(std::io::Error::other)?;
        self.settings.replace(settings.clone());
        // SAFETY: this UI thread owns the live window; dimensions are validated outer DIPs.
        unsafe {
            if SetTimer(Some(hwnd), REFRESH_TIMER, settings.refresh_ms, None) == 0 {
                return Err(std::io::Error::other(windows::core::Error::from_thread()));
            }
            let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                settings.width * dpi / 96,
                settings.height * dpi / 96,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            )
            .map_err(std::io::Error::other)?;
        }
        self.render(hwnd);
        Ok(())
    }
}
