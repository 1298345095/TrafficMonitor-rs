//! Pumps messages while coordinating native dialog navigation and completed work.

use super::state::WindowState;
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, IsDialogMessageW, MSG, TranslateMessage,
    },
};

pub(super) fn run(state: &WindowState, hwnd: HWND) -> windows::core::Result<()> {
    let mut message = MSG::default();
    loop {
        // SAFETY: message is writable, and this thread owns the unfiltered window loop.
        let result = unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0;
        if result == -1 {
            return Err(windows::core::Error::from_thread().into());
        }
        if result == 0 {
            break;
        }
        let details_navigation = state
            .windows
            .network_details
            .borrow()
            .as_ref()
            .is_some_and(|details| details.navigate(&message));
        let geo_window = state.windows.geolocation.borrow().clone();
        let geo_navigation = geo_window
            .as_ref()
            .is_some_and(|window| window.navigate(&message));
        let ranking_window = state.windows.process_ranking.borrow().clone();
        if !details_navigation
            && !geo_navigation
            && !state
                .windows
                .shortcuts
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state.language_navigation(&message)
            && !state
                .windows
                .skin
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !ranking_window
                .as_ref()
                .is_some_and(|window| window.translate_dialog(&message))
            && !state
                .windows
                .login
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .windows
                .notifications
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .windows
                .host_settings_import
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .windows
                .history
                .borrow()
                .as_ref()
                .is_some_and(|history| history.navigate(&message))
            && !state
                .windows
                .history_import
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .windows
                .help
                .borrow()
                .as_ref()
                .is_some_and(|help| help.navigate(&message))
            && !state
                .windows
                .process_details
                .borrow()
                .as_ref()
                .is_some_and(|window| window.handle_message(&message))
            && !state
                .windows
                .appearance
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
            && !state
                .windows
                .process_import
                .borrow()
                .as_ref()
                .is_some_and(|window| window.navigate(&message))
        {
            // SAFETY: GetMessageW supplied a valid message for this thread.
            unsafe {
                if !IsDialogMessageW(hwnd, &raw const message).as_bool() {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
            }
        }
        state.poll_updates();
        if let Err(error) = traffic_monitor_rs::graphics::poll_device_loss() {
            state.record_event(traffic_monitor_rs::diagnostics::Event {
                level: traffic_monitor_rs::diagnostics::Level::Error,
                module: "graphics",
                operation: "device_recovery",
                result: "failed",
                windows_error: None,
                details: &error,
            });
        }
        state.finish_deferred_import_exit(hwnd);
        // Geometry callbacks only mark pending work. Submit complete frames after dispatch,
        // once synchronous SetWindowPos/WM_PAINT reentry has returned.
        if let Some(display) = state.taskbar.display.borrow().as_ref() {
            if let Err(error) = display.render_pending() {
                state.record_event(traffic_monitor_rs::diagnostics::Event {
                    level: traffic_monitor_rs::diagnostics::Level::Error,
                    module: "graphics",
                    operation: "taskbar_render",
                    result: "failed",
                    windows_error: None,
                    details: &error,
                });
            }
        }
        if let Some(view) = state.floating.window.borrow().as_ref() {
            if let Err(error) = view.render_pending() {
                state.windows_failure("floating_render", &error);
            }
        }
        if let Some(ui) = state.modern.ui.borrow().as_ref() {
            ui.publish(state.modern_snapshot());
        }
    }

    Ok(())
}
