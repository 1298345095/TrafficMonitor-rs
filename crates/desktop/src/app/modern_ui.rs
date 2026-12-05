//! `WinUI` adapter: the runtime owns its STA; components own their drafts and views.
//!
//! The desktop and UI exchange the shared `ui_protocol` values without depending
//! on each other's window implementation.
use traffic_monitor_rs::localization::text as tr;

pub(super) use super::ui_protocol::{
    Action, DesktopCommand, DeviceChoice, DisplayDraft, Feature, FloatingPreference, HoverAction,
    SavedSettings, SettingsRequest, Snapshot,
};
use runtime::Controller;
pub(super) use runtime::{Input, ModernUi};
use shell::ShellMessage;
use widgets::{caption, card, compact_toggle, row};

mod runtime;
mod settings;
mod shell;
mod widgets;

pub(super) mod dialogs;
mod hover;
mod native;

#[cfg(test)]
mod native_tests;
