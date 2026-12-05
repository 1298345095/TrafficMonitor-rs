//! Runs the production settings editing rules without starting a `WinUI` application.

#[allow(
    dead_code,
    reason = "this suite uses the draft contract, not the desktop command dispatcher"
)]
#[path = "../src/app/ui_protocol.rs"]
mod ui_protocol;

use ui_protocol::{DeviceChoice, DisplayDraft, SavedSettings, SettingsRequest};

#[path = "../src/app/modern_ui/settings"]
mod settings {
    #[path = "draft.rs"]
    mod draft;
}
