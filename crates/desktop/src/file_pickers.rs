//! File and folder picker options for `WinUI` path fields.

use crate::localization::text as tr;
use windows_pickers::{FolderPicker, OpenFilePicker};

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
