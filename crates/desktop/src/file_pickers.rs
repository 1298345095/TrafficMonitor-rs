//! Shared picker options and a path-only adapter for existing native edit controls.
#![allow(
    unsafe_code,
    reason = "UI-thread-owned edit controls copy UTF-16 text synchronously"
)]

use crate::localization::text as tr;
use std::{ffi::c_void, path::PathBuf};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{GetDlgItem, SetWindowTextW},
};
use windows_pickers::{FolderPicker, OpenFilePicker, Result};
use windows_strings::PCWSTR;

#[must_use]
pub fn configuration() -> OpenFilePicker {
    OpenFilePicker::new()
        .title(tr("ui.original_configuration_file_ini"))
        .filter_extensions(tr("ui.original_configuration_file_ini"), ["ini"])
        .filter_all()
}

#[must_use]
pub fn history() -> OpenFilePicker {
    OpenFilePicker::new()
        .title(tr("ui.legacy_history_file"))
        .filter_extensions(tr("ui.legacy_history_file"), ["dat"])
        .filter_all()
}

#[must_use]
pub fn process_data() -> FolderPicker {
    FolderPicker::new().title(tr("ui.legacy_plugin_or_backup_folder"))
}

#[must_use]
pub fn skin() -> FolderPicker {
    FolderPicker::new().title(tr("ui.skin_folder_leave_blank_for_the_default"))
}

/// Shows a modal picker on the owning UI thread and fills only the source edit.
/// Cancellation preserves the path and status. Errors go to the existing status control.
pub fn browse_native(
    owner: HWND,
    source: i32,
    status: i32,
    show: impl FnOnce(*mut c_void) -> Result<Option<PathBuf>>,
) {
    let result: Result<()> = (|| {
        let _apartment = windows_core::init_sta()?;
        if let Some(path) = show(owner.0)? {
            set_text(owner, source, &path.to_string_lossy())?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        tracing::warn!(%error, "path picker failed");
        let _ = set_text(owner, status, &error.to_string());
    }
}

fn set_text(owner: HWND, id: i32, text: &str) -> Result<()> {
    let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the UI-thread owner keeps its children alive during this call;
    // GetDlgItem validates the control ID and SetWindowTextW copies the live buffer.
    unsafe { SetWindowTextW(GetDlgItem(Some(owner), id)?, PCWSTR(text.as_ptr())) }
}
