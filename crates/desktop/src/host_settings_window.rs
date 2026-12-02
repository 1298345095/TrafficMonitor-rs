//! Explicit source selection, preview and confirmation for original host preferences.
#![allow(unsafe_code, reason = "UI-thread-owned native import controls")]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{io, path::PathBuf};
use traffic_monitor_rs::file_pickers;
use traffic_monitor_rs::host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy};
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::native_ui_dpi::create_window;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
    UI::WindowsAndMessaging::{
        BM_GETCHECK, BS_AUTOCHECKBOX, CW_USEDEFAULT, DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL,
        ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GW_OWNER, GetDlgItem, GetWindow,
        GetWindowTextLengthW, GetWindowTextW, HMENU, IDYES, IsDialogMessageW, MB_ICONQUESTION,
        MB_YESNO, MSG, MessageBoxW, PostMessageW, RegisterClassW, SW_HIDE, SW_RESTORE,
        SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
        WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
    },
};
use windows_strings::{PCWSTR, w};

pub const OPEN_HOST_SETTINGS_IMPORT: u16 = 41100;
pub const PREVIEW_HOST_SETTINGS_IMPORT: u16 = 41101;
const SOURCE: i32 = 2200;
const RESULT: i32 = 2201;
const REPLACE: i32 = 2202;
const BROWSE: u16 = 2203;

pub struct HostSettingsWindow {
    hwnd: HWND,
}
impl HostSettingsWindow {
    pub fn create(parent: HWND) -> windows_result::Result<Self> {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.HostSettingsImport.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: the callback and static class name remain valid for this process.
        unsafe {
            if RegisterClassW(&raw const class) == 0 {
                return Err(windows_result::Error::from_thread());
            }
            let hwnd = create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(
                    wide(l10n::text(
                        "ui.trafficmonitor_rust_import_original_settings",
                    ))
                    .as_ptr(),
                ),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                820,
                620,
                Some(parent),
                None,
                None,
                None,
            )?;
            let window = Self { hwnd };
            window.control(w!("STATIC"),l10n::text("ui.select_the_original_config_ini_the_default_path_suggests_a_non_portable_installation_ent"),0,(16,16,770,48),WINDOW_STYLE::default())?;
            let source = std::env::var_os("APPDATA").map_or_else(
                || PathBuf::from("config.ini"),
                |root| PathBuf::from(root).join("TrafficMonitor/config.ini"),
            );
            window.control(
                w!("EDIT"),
                &source.to_string_lossy(),
                SOURCE,
                (16, 76, 650, 28),
                WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            )?;
            window.control(
                w!("BUTTON"),
                l10n::text("ui.browse"),
                i32::from(BROWSE),
                (678, 76, 108, 28),
                WS_TABSTOP,
            )?;
            window.control(
                w!("BUTTON"),
                l10n::text(
                    "ui.replace_settings_changed_in_this_application_since_the_previous_import",
                ),
                REPLACE,
                (16, 116, 770, 28),
                WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            )?;
            window.control(
                w!("BUTTON"),
                l10n::text("ui.preview_and_confirm_import"),
                i32::from(PREVIEW_HOST_SETTINGS_IMPORT),
                (16, 158, 190, 32),
                WS_TABSTOP,
            )?;
            window.control(w!("EDIT"),l10n::text("ui.not_imported_the_first_confirmed_import_applies_available_values_later_imports_preserve"),RESULT,(16,206,770,344),WS_BORDER|WS_TABSTOP|WS_VSCROLL|WINDOW_STYLE((ES_MULTILINE|ES_READONLY|ES_AUTOVSCROLL) as u32))?;
            traffic_monitor_rs::native_ui_font::apply(hwnd)?;
            Ok(window)
        }
    }
    unsafe fn control(
        &self,
        class: PCWSTR,
        text: &str,
        id: i32,
        rect: (i32, i32, i32, i32),
        style: WINDOW_STYLE,
    ) -> windows_result::Result<()> {
        let text = wide(text);
        // SAFETY: Win32 copies strings synchronously and the owned parent destroys its children.
        unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class,
                PCWSTR(text.as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
                rect.0,
                rect.1,
                rect.2,
                rect.3,
                Some(self.hwnd),
                Some(HMENU(
                    usize::try_from(id).expect("fixed nonnegative control ID") as *mut _,
                )),
                None,
                None,
            )?;
        }
        Ok(())
    }
    pub fn confirmed_snapshot(
        &self,
        store: &HostSettingsStore,
    ) -> io::Result<Option<(HostSettingsImport, ReimportPolicy)>> {
        // SAFETY: the source/replacement controls and message box belong to this UI thread;
        // text buffers remain alive through synchronous calls and own their copied contents.
        unsafe {
            let source = GetDlgItem(Some(self.hwnd), SOURCE).map_err(io::Error::other)?;
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(source)).unwrap_or(0) + 1];
            let length = GetWindowTextW(source, &mut text);
            let source = PathBuf::from(String::from_utf16_lossy(
                &text[..usize::try_from(length).unwrap_or(0)],
            ));
            let policy = if SendMessageW(
                GetDlgItem(Some(self.hwnd), REPLACE).map_err(io::Error::other)?,
                BM_GETCHECK,
                None,
                None,
            )
            .0 == 1
            {
                ReimportPolicy::ReplaceChanges
            } else {
                ReimportPolicy::PreserveChanges
            };
            let import = HostSettingsImport::read(&source)?;
            let preview = store.preview(&import, policy)?;
            self.set_result(&preview);
            let text = wide(&l10n::format(
                "ui.import_this_configuration_snapshot_into_this_application_s_independent_storage",
                &[&preview],
            ));
            if MessageBoxW(
                Some(self.hwnd),
                PCWSTR(text.as_ptr()),
                PCWSTR(
                    wide(l10n::text(
                        "ui.confirm_original_settings_source_and_replacement_rules",
                    ))
                    .as_ptr(),
                ),
                MB_YESNO | MB_ICONQUESTION,
            ) == IDYES
            {
                Ok(Some((import, policy)))
            } else {
                Ok(None)
            }
        }
    }
    pub fn set_result(&self, result: &str) {
        let text = wide(result);
        // SAFETY: the live result control copies the temporary UTF-16 text synchronously.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), RESULT) {
                let _ = SetWindowTextW(control, PCWSTR(text.as_ptr()));
            }
        }
    }
    pub fn show(&self) {
        // SAFETY: this wrapper owns the live modeless window on its UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: the owned modeless window and message belong to this UI thread.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for HostSettingsWindow {
    fn drop(&mut self) {
        // SAFETY: the sole owner destroys its window once on the UI thread.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: Win32 supplies dispatcher arguments; forwarding retains the native owner handle.
    unsafe {
        if message == WM_CLOSE {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return LRESULT(0);
        }
        if message == WM_COMMAND && wp.0 & 0xffff == usize::from(BROWSE) {
            file_pickers::browse_native(hwnd, SOURCE, RESULT, |owner| {
                file_pickers::configuration().show_for_hwnd(owner)
            });
            return LRESULT(0);
        }
        if message == WM_COMMAND && wp.0 & 0xffff == usize::from(PREVIEW_HOST_SETTINGS_IMPORT) {
            if let Ok(parent) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(Some(parent), WM_COMMAND, wp, lp);
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
