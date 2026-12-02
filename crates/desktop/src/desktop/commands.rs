//! Maps native menus to `WinUI` features and controller operations.
use super::{
    CRASHES_CONTROL, EXIT_COMMAND, LOGS_CONTROL, OPEN_COMMAND, OPEN_TASK_MANAGER, TRAY_AUTO,
    TRAY_ICON_FIRST, TRAY_ICON_LAST, TRAY_SETTINGS, TRAY_SHOW,
    command_ids::{
        DISABLE_COLLECTION, ENABLE_COLLECTION, OPEN_APPEARANCE, OPEN_GEO_DATABASE, OPEN_HELP,
        OPEN_HISTORY, OPEN_HISTORY_IMPORT, OPEN_HOST_SETTINGS_IMPORT, OPEN_LANGUAGE,
        OPEN_LOGIN_SETTINGS, OPEN_NETWORK_DETAILS, OPEN_NOTIFICATIONS, OPEN_PROCESS_DETAILS,
        OPEN_PROCESS_IMPORT, OPEN_PROCESS_RANKING, OPEN_RANKING_OPTIONS, OPEN_SERVICE,
        OPEN_SHORTCUTS,
    },
    native::restore,
    state::WindowState,
    ui_protocol,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    floating::{
        ALLOW_OUTSIDE_FLOATING, FULLSCREEN_FLOATING, LOCK_FLOATING, MOUSE_THROUGH_FLOATING,
        OPACITY_FLOATING, RECOVER_FLOATING, SHOW_FLOATING, SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    process_monitor::CollectionStopReason,
    skins::{CHOOSE_SKIN, LARGE_SKIN, RESET_SKIN},
};
use windows::Win32::{
    Foundation::{HWND, LRESULT, WPARAM},
    UI::WindowsAndMessaging::DestroyWindow,
};
const FEATURES: &[(u16, ui_protocol::Feature)] = &[
    (OPEN_NETWORK_DETAILS, ui_protocol::Feature::Network),
    (OPEN_HISTORY, ui_protocol::Feature::History),
    (OPEN_SERVICE, ui_protocol::Feature::Service),
    (CHOOSE_SKIN, ui_protocol::Feature::Skin),
    (OPEN_APPEARANCE, ui_protocol::Feature::Appearance),
    (OPEN_LOGIN_SETTINGS, ui_protocol::Feature::Login),
    (OPEN_SHORTCUTS, ui_protocol::Feature::Shortcuts),
    (OPEN_NOTIFICATIONS, ui_protocol::Feature::Notifications),
    (OPEN_PROCESS_RANKING, ui_protocol::Feature::Ranking),
    (OPEN_RANKING_OPTIONS, ui_protocol::Feature::RankingOptions),
    (OPEN_PROCESS_DETAILS, ui_protocol::Feature::Details),
    (OPEN_GEO_DATABASE, ui_protocol::Feature::Geo),
    (OPEN_HISTORY_IMPORT, ui_protocol::Feature::HistoryImport),
    (OPEN_PROCESS_IMPORT, ui_protocol::Feature::ProcessImport),
    (OPEN_HOST_SETTINGS_IMPORT, ui_protocol::Feature::HostImport),
    (OPEN_HELP, ui_protocol::Feature::Help),
    (CRASHES_CONTROL, ui_protocol::Feature::Diagnostics),
];

fn feature_for_command(command: u16) -> Option<ui_protocol::Feature> {
    FEATURES
        .iter()
        .find_map(|&(id, feature)| (id == command).then_some(feature))
}

pub(super) fn desktop_command_id(command: ui_protocol::DesktopCommand) -> Option<u16> {
    use ui_protocol::DesktopCommand;
    Some(match command {
        DesktopCommand::Open(feature) => {
            return FEATURES
                .iter()
                .find_map(|&(id, candidate)| (candidate == feature).then_some(id));
        }
        DesktopCommand::OpenLogs => LOGS_CONTROL,
        DesktopCommand::Collection(true) => ENABLE_COLLECTION,
        DesktopCommand::Collection(false) => DISABLE_COLLECTION,
        DesktopCommand::RecoverFloating => RECOVER_FLOATING,
        DesktopCommand::FloatingOpacity(opacity) => {
            let index = traffic_monitor_rs::floating::OPACITY_CHOICES
                .iter()
                .position(|&value| value == opacity)?;
            OPACITY_FLOATING + u16::try_from(index).expect("four opacity choices")
        }
    })
}

pub(super) fn dispatch_command(state: &WindowState, hwnd: HWND, wp: WPARAM) -> LRESULT {
    let command = u16::try_from(wp.0 & 0xffff).expect("command masked to 16 bits");
    if let Some(feature) = feature_for_command(command) {
        if let Some(ui) = state.modern.ui.borrow().as_ref() {
            ui.open(feature);
        }
        return LRESULT(0);
    }
    match command {
        command @ (TRAY_SETTINGS | TRAY_AUTO | TRAY_SHOW | TRAY_ICON_FIRST..=TRAY_ICON_LAST) => {
            state.tray_command(hwnd, command);
        }
        OPEN_COMMAND => restore(hwnd),
        OPEN_TASK_MANAGER => state.task_manager(),
        OPEN_LANGUAGE => {
            if let Some(ui) = state.modern.ui.borrow().as_ref() {
                ui.show_general();
            }
        }
        ENABLE_COLLECTION => state.set_collection_preference(true),
        DISABLE_COLLECTION => state.set_collection_preference(false),
        LARGE_SKIN | RESET_SKIN => state.skin_command(command),
        SHOW_FLOATING
        | TOPMOST_FLOATING
        | LOCK_FLOATING
        | MOUSE_THROUGH_FLOATING
        | FULLSCREEN_FLOATING
        | RECOVER_FLOATING
        | ALLOW_OUTSIDE_FLOATING
        | SHOW_TASKBAR => state.floating_command(hwnd, command),
        c if (OPACITY_FLOATING..OPACITY_FLOATING + 4).contains(&c) => {
            state.floating_command(hwnd, c);
        }
        LOGS_CONTROL => state.open_logs(hwnd),
        EXIT_COMMAND => {
            if state.defer_import_exit() {
                return LRESULT(0);
            }
            state.stop_collection(CollectionStopReason::UserExit);
            state.record_event(Event {
                level: Level::Info,
                module: "desktop",
                operation: "exit_requested",
                result: "ok",
                windows_error: None,
                details: "user command",
            });
            // SAFETY: this command destroys only its own top-level window.
            if let Err(error) = unsafe { DestroyWindow(hwnd) } {
                state.windows_failure("DestroyWindow", &error);
            }
        }
        _ => {}
    }
    LRESULT(0)
}
