//! Explicit source selection and confirmation for the original host history.
#![allow(unsafe_code, reason = "UI-thread-owned native import controls")]
#![deny(unsafe_op_in_unsafe_fn)]
use std::path::PathBuf;
use traffic_monitor_rs::file_pickers;
use traffic_monitor_rs::history::LegacyHistoryImport;
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::native_ui_dpi::create_window;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
    UI::WindowsAndMessaging::{
        CW_USEDEFAULT, DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
        ES_READONLY, GW_OWNER, GetDlgItem, GetWindow, GetWindowTextLengthW, GetWindowTextW, HMENU,
        IDYES, IsDialogMessageW, MB_ICONQUESTION, MB_YESNO, MSG, MessageBoxW, PostMessageW,
        RegisterClassW, SW_HIDE, SW_RESTORE, SetForegroundWindow, SetWindowTextW, ShowWindow,
        WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WNDCLASSW, WS_BORDER, WS_CAPTION,
        WS_CHILD, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
    },
};
use windows_strings::{PCWSTR, w};

pub const OPEN_HISTORY_IMPORT: u16 = 40700;
pub const PREVIEW_HISTORY_IMPORT: u16 = 40701;
const SOURCE: i32 = 1800;
const RESULT: i32 = 1801;
const BROWSE: u16 = 1802;

pub struct HistoryImportWindow {
    hwnd: HWND,
}

#[derive(Debug)]
pub struct ImportPreviewError {
    pub message: String,
    pub windows_error: Option<i32>,
}
impl std::fmt::Display for ImportPreviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl From<windows_result::Error> for ImportPreviewError {
    fn from(error: windows_result::Error) -> Self {
        Self {
            message: error.to_string(),
            windows_error: Some(error.code().0),
        }
    }
}
impl HistoryImportWindow {
    pub fn create(parent: HWND) -> windows_result::Result<Self> {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.HistoryImport.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: the class callback and static strings remain valid for the process lifetime.
        unsafe {
            if RegisterClassW(&raw const class) == 0 {
                return Err(windows_result::Error::from_thread());
            }
            let hwnd = create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.trafficmonitor_rust_import_original_history")).as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                780,
                530,
                Some(parent),
                None,
                None,
                None,
            )?;
            let window = Self { hwnd };
            window.control(w!("STATIC"), l10n::text("ui.select_the_original_history_traffic_dat_the_default_path_is_a_suggestion_portable_or_bac"),0,16,16,730,48,WINDOW_STYLE::default())?;
            let default_source = std::env::var_os("APPDATA").map(PathBuf::from).map_or_else(
                || PathBuf::from("history_traffic.dat"),
                |root| root.join("TrafficMonitor/history_traffic.dat"),
            );
            window.control(
                w!("EDIT"),
                &default_source.to_string_lossy(),
                SOURCE,
                16,
                74,
                610,
                28,
                WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            )?;
            window.control(
                w!("BUTTON"),
                l10n::text("ui.browse"),
                i32::from(BROWSE),
                638,
                74,
                108,
                28,
                WS_TABSTOP,
            )?;
            window.control(
                w!("BUTTON"),
                l10n::text("ui.preview_and_confirm_import"),
                i32::from(PREVIEW_HISTORY_IMPORT),
                16,
                116,
                180,
                32,
                WS_TABSTOP,
            )?;
            window.control(w!("EDIT"), l10n::text("ui.not_imported_one_original_snapshot_is_retained_a_later_import_replaces_it_new_applicatio"),RESULT,16,166,730,306,WS_BORDER|WS_TABSTOP|WS_VSCROLL|WINDOW_STYLE((ES_MULTILINE|ES_READONLY|ES_AUTOVSCROLL) as u32))?;
            traffic_monitor_rs::native_ui_font::apply(hwnd)?;
            Ok(window)
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "one native control layout declaration"
    )]
    unsafe fn control(
        &self,
        class: PCWSTR,
        text: &str,
        id: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        style: WINDOW_STYLE,
    ) -> windows_result::Result<()> {
        let text = wide(text);
        // SAFETY: buffers are copied synchronously; the parent owns every child control.
        unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class,
                PCWSTR(text.as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                width,
                height,
                Some(self.hwnd),
                Some(HMENU(
                    usize::try_from(id).expect("fixed control IDs are nonnegative") as *mut _,
                )),
                None,
                None,
            )?;
        }
        Ok(())
    }

    pub fn confirmed_snapshot(&self) -> Result<Option<LegacyHistoryImport>, ImportPreviewError> {
        // SAFETY: this UI thread owns the window and source control; the text buffer spans the call.
        unsafe {
            let source = GetDlgItem(Some(self.hwnd), SOURCE)?;
            let mut text =
                vec![0u16; usize::try_from(GetWindowTextLengthW(source)).unwrap_or(0) + 1];
            let length = GetWindowTextW(source, &mut text);
            let path = PathBuf::from(String::from_utf16_lossy(
                &text[..usize::try_from(length).unwrap_or(0)],
            ));
            let import = LegacyHistoryImport::read(&path).map_err(|error| ImportPreviewError {
                windows_error: traffic_monitor_rs::history::windows_error(&error),
                message: error.to_string(),
            })?;
            self.set_result(&import.summary());
            let summary = wide(&l10n::format(
                "ui.import_this_snapshot_into_this_application_s_independent_storage",
                &[&import.summary()],
            ));
            if MessageBoxW(
                Some(self.hwnd),
                PCWSTR(summary.as_ptr()),
                PCWSTR(wide(l10n::text("ui.confirm_history_source_and_merge_rules")).as_ptr()),
                MB_YESNO | MB_ICONQUESTION,
            ) == IDYES
            {
                Ok(Some(import))
            } else {
                Ok(None)
            }
        }
    }
    pub fn set_result(&self, result: &str) {
        let text = wide(result);
        // SAFETY: the result control belongs to this live UI-thread window and copies text.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), RESULT) {
                let _ = SetWindowTextW(control, PCWSTR(text.as_ptr()));
            }
        }
    }
    pub fn show(&self) {
        // SAFETY: this UI thread owns the live modeless window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: this window and the message belong to the same UI thread.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for HistoryImportWindow {
    fn drop(&mut self) {
        // SAFETY: only the owner destroys the window, once, on its UI thread.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: all Win32 handles and message arguments are supplied by the dispatcher.
    unsafe {
        if message == WM_CLOSE {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return LRESULT(0);
        }
        if message == WM_COMMAND && wp.0 & 0xffff == usize::from(BROWSE) {
            file_pickers::browse_native(hwnd, SOURCE, RESULT, |owner| {
                file_pickers::history().show_for_hwnd(owner)
            });
            return LRESULT(0);
        }
        if message == WM_COMMAND && (wp.0 & 0xffff) == usize::from(PREVIEW_HISTORY_IMPORT) {
            if let Ok(parent) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(Some(parent), WM_COMMAND, wp, lp);
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
