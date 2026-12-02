//! Explicit source directory and frozen preview; all operations remain in the desktop user context.
#![allow(unsafe_code, reason = "UI-thread-owned native import controls")]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
};
use traffic_monitor_rs::file_pickers;
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::{
    localization as l10n,
    process_import::{ImportReply, PreparedImport, ProcessImportWorker, SettingsPolicy},
};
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
pub const OPEN_PROCESS_IMPORT: u16 = 42800;
pub const PREVIEW_PROCESS_IMPORT: u16 = 42801;
pub const CANCEL_PROCESS_IMPORT: u16 = 42802;
const SOURCE: i32 = 3900;
const RESULT: i32 = 3901;
const REPLACE: i32 = 3902;
const BROWSE: u16 = 3903;
pub struct ProcessImportWindow {
    hwnd: HWND,
    result: std::cell::RefCell<String>,
    worker: RefCell<Option<ProcessImportWorker>>,
    busy: Cell<bool>,
    committing: Cell<bool>,
}
impl ProcessImportWindow {
    pub fn create(parent: HWND) -> windows_result::Result<Self> {
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("TrafficMonitorRs.ProcessImport.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: static class strings/callback and synchronously copied control text; parent owns children.
        unsafe {
            RegisterClassW(&raw const class);
            let hwnd = create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(
                    wide(l10n::text(
                        "ui.processnetmonitor_import_settings_and_history",
                    ))
                    .as_ptr(),
                ),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                840,
                650,
                Some(parent),
                None,
                None,
                None,
            )?;
            let window = Self {
                hwnd,
                result: std::cell::RefCell::new(String::new()),
                worker: RefCell::new(None),
                busy: Cell::new(false),
                committing: Cell::new(false),
            };
            window.control(w!("STATIC"),"ui.enter_the_legacy_plugin_or_backup_directory_containing_settings_json_history_dat_preview",0,16,16,790,50,WINDOW_STYLE::default())?;
            window.control(
                w!("EDIT"),
                "",
                SOURCE,
                16,
                75,
                670,
                28,
                WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            )?;
            window.control(
                w!("BUTTON"),
                "ui.browse",
                i32::from(BROWSE),
                698,
                75,
                108,
                28,
                WS_TABSTOP,
            )?;
            window.control(
                w!("BUTTON"),
                "ui.explicitly_replace_existing_native_settings_preview_lists_the_effects",
                REPLACE,
                16,
                114,
                790,
                28,
                WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            )?;
            window.control(
                w!("BUTTON"),
                "ui.preview_and_confirm_import",
                i32::from(PREVIEW_PROCESS_IMPORT),
                16,
                152,
                200,
                32,
                WS_TABSTOP,
            )?;
            window.control(w!("EDIT"),"ui.one_legacy_history_snapshot_is_retained_reimport_replaces_it_native_observations_are_alw",RESULT,16,201,790,390,WS_BORDER|WS_TABSTOP|WS_VSCROLL|WINDOW_STYLE((ES_MULTILINE|ES_READONLY|ES_AUTOVSCROLL) as u32))?;
            traffic_monitor_rs::native_ui_font::apply(hwnd)?;
            Ok(window)
        }
    }
    #[allow(clippy::too_many_arguments, reason = "one native layout declaration")]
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
        let translated = l10n::lookup(text);
        let text = wide(&translated.text);
        // SAFETY: buffers are copied synchronously; this live UI window owns every child.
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
                    usize::try_from(id).expect("fixed positive id") as *mut _
                )),
                None,
                None,
            )?;
        }
        Ok(())
    }
    pub fn begin_preview(&self, root: &Path, destination_dpi: u32) -> std::io::Result<()> {
        if self.busy.get() {
            return Err(std::io::Error::other(l10n::text(
                "ui.an_import_operation_is_still_in_progress",
            )));
        }
        // SAFETY: source and checkbox belong to this live UI-thread window; text buffers span each call.
        let (path, policy) = unsafe {
            let source = GetDlgItem(Some(self.hwnd), SOURCE).map_err(std::io::Error::other)?;
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(source)).unwrap_or(0) + 1];
            let count = GetWindowTextW(source, &mut text);
            let path = PathBuf::from(
                String::from_utf16(&text[..usize::try_from(count).unwrap_or(0)])
                    .map_err(std::io::Error::other)?,
            );
            let replace = GetDlgItem(Some(self.hwnd), REPLACE).map_err(std::io::Error::other)?;
            (
                path,
                if SendMessageW(replace, BM_GETCHECK, None, None).0 == 1 {
                    SettingsPolicy::ReplaceNative
                } else {
                    SettingsPolicy::PreserveNative
                },
            )
        };
        if path.as_os_str().is_empty() {
            return Err(std::io::Error::other(l10n::text(
                "ui.select_the_actual_legacy_plugin_data_directory",
            )));
        }
        let mut worker = self.worker.borrow_mut();
        if worker.is_none() {
            *worker = Some(ProcessImportWorker::start()?);
        }
        worker.as_ref().expect("worker started").prepare(
            path,
            root.to_path_buf(),
            destination_dpi,
            policy,
        )?;
        self.set_busy(true);
        self.committing.set(false);
        self.set_result(l10n::text(
            "ui.reading_and_validating_sources_in_the_background_confirm_when_ready",
        ));
        Ok(())
    }
    pub fn poll(&self) -> std::io::Result<Option<ImportReply>> {
        let result = self
            .worker
            .borrow()
            .as_ref()
            .map_or(Ok(None), ProcessImportWorker::poll);
        let reply = match result {
            Ok(reply) => reply,
            Err(error) => {
                self.finish_operation();
                self.worker.borrow_mut().take();
                return Err(error);
            }
        };
        if matches!(reply, Some(ImportReply::Failed(_))) {
            self.finish_operation();
        }
        Ok(reply)
    }
    pub fn finish_operation(&self) {
        self.set_busy(false);
        self.committing.set(false);
    }
    fn set_busy(&self, busy: bool) {
        self.busy.set(busy);
        // SAFETY: this UI thread owns the live button for the entire import operation.
        unsafe {
            if let Ok(button) = GetDlgItem(Some(self.hwnd), i32::from(BROWSE)) {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, !busy);
            }
        }
    }
    pub fn confirm_prepared(&self, prepared: PreparedImport) -> std::io::Result<()> {
        if !self.busy.get() {
            return Ok(());
        }
        self.set_result(&prepared.summary);
        if prepared.import.settings.is_err() && prepared.import.history.is_err() {
            self.set_busy(false);
            return Ok(());
        }
        let text = wide(&confirmation_text(&prepared.summary));
        // SAFETY: owned strings and UI-thread window survive the synchronous modal confirmation.
        let confirmed = unsafe {
            MessageBoxW(
                Some(self.hwnd),
                PCWSTR(text.as_ptr()),
                PCWSTR(wide(l10n::text("ui.confirm_source_and_merge_replacement_rules")).as_ptr()),
                MB_YESNO | MB_ICONQUESTION,
            ) == IDYES
        };
        if confirmed && self.busy.get() {
            self.worker
                .borrow()
                .as_ref()
                .ok_or_else(|| std::io::Error::other("import worker closed"))?
                .confirm(prepared)?;
            self.committing.set(true);
            self.set_result(l10n::text("ui.saving_confirmed_settings_in_the_background_history_will_persist_independently_afterward"));
        } else {
            self.set_busy(false);
            self.set_result(l10n::text("ui.cancelled_the_import_has_not_been_committed"));
        }
        Ok(())
    }
    pub fn cancel_preview(&self) {
        if !self.committing.get() {
            self.set_busy(false);
            self.worker.borrow_mut().take();
            self.set_result(l10n::text("ui.cancelled_the_import_has_not_been_committed"));
        }
    }
    pub fn append_result(&self, result: &str) {
        let text = format!("{}\n\n{result}", self.result.borrow());
        self.set_result(&text);
    }
    pub fn set_result(&self, result: &str) {
        self.result.replace(result.to_owned());
        let text = wide(result); // SAFETY: synchronous copy into an owned live control.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), RESULT) {
                let _ = SetWindowTextW(control, PCWSTR(text.as_ptr()));
            }
        }
    }
    pub fn show(&self) {
        // SAFETY: this UI thread owns the live window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: window and message belong to the same UI thread.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for ProcessImportWindow {
    fn drop(&mut self) {
        self.worker.get_mut().take();
        // SAFETY: only the owner destroys this window once on its UI thread.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
pub fn confirmation_text(summary: &str) -> String {
    l10n::format(
        "ui.confirm_import_of_these_recognized_snapshots_a_failed_file_does_not_block_the_other_data",
        &[summary],
    )
}
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: Win32 dispatcher supplies handles and message arguments; no borrowed state crosses dispatch.
    unsafe {
        if message == WM_CLOSE {
            if let Ok(parent) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(
                    Some(parent),
                    WM_COMMAND,
                    WPARAM(usize::from(CANCEL_PROCESS_IMPORT)),
                    LPARAM(0),
                );
            }
            let _ = ShowWindow(hwnd, SW_HIDE);
            return LRESULT(0);
        }
        if message == WM_COMMAND && wp.0 & 0xffff == usize::from(BROWSE) {
            file_pickers::browse_native(hwnd, SOURCE, RESULT, |owner| {
                file_pickers::process_data().show_for_hwnd(owner)
            });
            return LRESULT(0);
        }
        if message == WM_COMMAND && (wp.0 & 0xffff) == usize::from(PREVIEW_PROCESS_IMPORT) {
            if let Ok(parent) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(Some(parent), WM_COMMAND, wp, lp);
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
