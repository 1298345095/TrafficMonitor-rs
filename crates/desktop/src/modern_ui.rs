//! `WinUI` adapter: the runtime owns its STA; components own their drafts and views.
//!
//! The desktop and UI exchange the shared `ui_protocol` values without depending
//! on each other's window implementation.
use traffic_monitor_rs::localization::text as tr;

pub(super) use super::ui_protocol::{
    Action, DesktopCommand, DeviceChoice, Feature, FloatingPreference, HoverAction, SavedSettings,
    Snapshot,
};
use runtime::Controller;
pub(super) use runtime::{Input, ModernUi};
use shell::ShellMessage;
use widgets::{caption, card, compact_toggle, row};

#[path = "modern_ui/runtime.rs"]
mod runtime;
#[path = "modern_ui/settings.rs"]
mod settings;
#[path = "modern_ui/shell.rs"]
mod shell;
#[path = "modern_ui/widgets.rs"]
mod widgets;

#[path = "modern_dialogs.rs"]
pub(super) mod dialogs;
#[path = "modern_hover.rs"]
mod hover;
#[path = "modern_ui_native.rs"]
mod native;

#[cfg(test)]
#[path = "modern_ui_test.rs"]
mod native_tests;
