//! Routes host shortcuts and language navigation on the desktop thread.

use super::command_ids::{OPEN_HISTORY, OPEN_NETWORK_DETAILS};
use super::{OPEN_COMMAND, native::show_error, state::WindowState};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    host_shortcuts::{self, ExistingWindow, Host as ShortcutHost, ShortcutStore, ShortcutTargets},
    localization,
    skins::{CHOOSE_SKIN, LARGE_SKIN},
};
use windows::Win32::{
    Foundation::{HWND, WPARAM},
    UI::WindowsAndMessaging::{SendMessageW, WM_COMMAND},
};

struct DesktopShortcutTargets<'a> {
    state: &'a WindowState,
    hwnd: HWND,
}
impl ShortcutTargets for DesktopShortcutTargets<'_> {
    fn open(&mut self, target: ExistingWindow) {
        let command = match target {
            ExistingWindow::Connection => OPEN_NETWORK_DETAILS,
            ExistingWindow::History => OPEN_HISTORY,
            ExistingWindow::Settings => OPEN_COMMAND,
            ExistingWindow::Skin => CHOOSE_SKIN,
        };
        // SAFETY: value-only command reuses this controller's existing native targets.
        unsafe {
            SendMessageW(
                self.hwnd,
                WM_COMMAND,
                Some(WPARAM(usize::from(command))),
                None,
            );
        }
    }
    fn more_info(&mut self, host: ShortcutHost) {
        if host == ShortcutHost::Floating {
            self.state.skin_command(LARGE_SKIN);
        } else {
            self.state.toggle_taskbar_more_info(self.hwnd);
        }
    }
    fn task_manager(&mut self) {
        self.state.task_manager();
    }
    fn program(&mut self, path: &std::path::Path) {
        self.state.launch_shortcut_program(path);
    }
}
impl WindowState {
    pub(super) fn launch_shortcut_program(&self, program: &std::path::Path) {
        match host_shortcuts::launch_program(program) {
            Ok(mut child) => {
                // Reap only this explicitly launched child on an ordinary short-lived waiter.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                self.record_event(Event {
                    level: Level::Info,
                    module: "host_shortcuts",
                    operation: "launch",
                    result: "process_created",
                    windows_error: None,
                    details: &program.display().to_string(),
                });
            }
            Err(error) => {
                self.record_event(Event {
                    level: Level::Error,
                    module: "host_shortcuts",
                    operation: "launch",
                    result: "failed",
                    windows_error: error.raw_os_error(),
                    details: &error.to_string(),
                });
                show_error(&localization::format(
                    "ui.cannot_start_the_selected_program_no_other_target_was_run",
                    &[&program.display().to_string(), &error.to_string()],
                ));
            }
        }
    }

    pub(super) fn task_manager(&self) {
        match host_shortcuts::task_manager_path() {
            Ok(path) => self.launch_shortcut_program(&path),
            Err(error) => show_error(&localization::format(
                "ui.cannot_locate_task_manager",
                &[&error.to_string()],
            )),
        }
    }

    pub(super) fn host_shortcut(&self, hwnd: HWND, host: ShortcutHost) {
        let choice = match ShortcutStore::new(&self.data_root).load(host) {
            Ok(choice) => choice,
            Err(error) => {
                self.failure("load_host_shortcut", &error);
                show_error(&localization::format(
                    "ui.cannot_execute_the_double_click_action_repair_it_in_host_shortcut_settings",
                    &[&error.to_string()],
                ));
                return;
            }
        };
        if let Err(error) = host_shortcuts::dispatch(
            host,
            &choice,
            &mut DesktopShortcutTargets { state: self, hwnd },
        ) {
            self.failure("dispatch_host_shortcut", &error);
            show_error(&localization::format(
                "ui.double_click_action_was_not_executed",
                &[&error.to_string()],
            ));
        }
    }

    pub(super) fn toggle_taskbar_more_info(&self, hwnd: HWND) {
        let current = self.preferences.display.borrow().clone();
        let result = host_shortcuts::toggle_taskbar_more_info(&current).and_then(|candidate| {
            self.preferences
                .display_store
                .save(&candidate)
                .map_err(|error| error.to_string())?;
            Ok(candidate)
        });
        match result {
            Ok(candidate) => {
                self.preferences.display.replace(candidate);
                self.refresh_memory(hwnd);
                self.reconcile_taskbar(hwnd);
            }
            Err(error) => show_error(&localization::format(
                "ui.more_info_visibility_was_not_changed",
                &[&error],
            )),
        }
    }
}
