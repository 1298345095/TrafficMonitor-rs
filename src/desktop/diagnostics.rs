//! Records desktop diagnostics and opens diagnostic views.

use super::{
    TITLE,
    native::{show_error, wide},
    state::WindowState,
};
use crate::help_window::HelpWindow;
use traffic_monitor_rs::{
    diagnostics::{BUILD_ID, Event, Level},
    localization,
    monitor::{BaseSnapshot, Reading},
    updates::UpdateStatus,
};
use windows::{
    Win32::{
        Foundation::{HWND, WPARAM},
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                BM_GETCHECK, BM_SETCHECK, MB_ICONERROR, MB_OK, MessageBoxW, SW_SHOWNORMAL,
                SendMessageW,
            },
        },
    },
    core::{PCWSTR, w},
};

impl WindowState {
    pub(super) fn poll_updates(&self) {
        let Some(help) = self.windows.help.borrow().as_ref().map(HelpWindow::poll) else {
            return;
        };
        for status in help {
            let (level, result) = match &status {
                UpdateStatus::SourceUnconfigured => (Level::Info, "source_unconfigured"),
                UpdateStatus::Latest => (Level::Info, "latest"),
                UpdateStatus::NewVersion { .. } => (Level::Info, "new_version"),
                UpdateStatus::Unavailable { .. } => (Level::Warning, "unavailable"),
            };
            self.record_event(Event {
                level,
                module: "updates",
                operation: "check_release",
                result,
                windows_error: None,
                details: &status.display_text(),
            });
        }
    }

    pub(super) fn windows_failure(&self, operation: &str, error: &windows::core::Error) {
        self.record_event(Event {
            level: Level::Error,
            module: "desktop",
            operation,
            result: "failed",
            windows_error: Some(error.code().0),
            details: &error.to_string(),
        });
        self.failure.replace(Some(format!("{operation}: {error}")));
    }

    pub(super) fn failure(&self, operation: &str, error: impl std::fmt::Display) {
        self.record_event(Event {
            level: Level::Error,
            module: "desktop",
            operation,
            result: "failed",
            windows_error: None,
            details: &error.to_string(),
        });
        self.failure.replace(Some(format!("{operation}: {error}")));
    }

    pub(super) fn record_event(&self, event: Event<'_>) {
        if let Err(error) = self.run_log.borrow_mut().record(event) {
            self.failure
                .replace(Some(format!("write diagnostic: {error}")));
        }
    }

    pub(super) fn record_metric_transition<T>(
        &self,
        operation: &str,
        previous: Option<&Reading<T>>,
        current: &Reading<T>,
    ) {
        let unchanged = match (previous, current) {
            (Some(Reading::Sampling), Reading::Sampling)
            | (Some(Reading::Available(_)), Reading::Available(_)) => true,
            (Some(Reading::Unavailable(old)), Reading::Unavailable(new)) => old == new,
            _ => false,
        };
        if unchanged {
            return;
        }
        let (level, result, windows_error, details) = match current {
            Reading::Sampling => (
                Level::Info,
                "sampling",
                None,
                localization::text("ui.establishing_a_new_counter_baseline"),
            ),
            Reading::Available(_) => (
                Level::Info,
                "available",
                None,
                localization::text("ui.a_valid_interval_sample_is_established"),
            ),
            Reading::Unavailable(error) => (
                Level::Warning,
                "unavailable",
                error.windows_error,
                error.message.as_str(),
            ),
        };
        self.record_event(Event {
            level,
            module: "base_monitor",
            operation,
            result,
            windows_error,
            details,
        });
    }

    pub(super) fn record_metric_changes(&self, current: &BaseSnapshot) {
        let previous = self.sampling.snapshot.borrow();
        if previous
            .as_ref()
            .is_none_or(|old| old.disk.devices != current.disk.devices)
        {
            let details = current
                .disk
                .devices
                .iter()
                .map(|device| {
                    device.identity_error.as_ref().map_or_else(
                        || device.instance.clone(),
                        |error| format!("{}: {error}", device.instance),
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            self.record_event(Event {
                level: Level::Info,
                module: "base_monitor",
                operation: "disk_devices",
                result: "updated",
                windows_error: current.disk.devices.iter().find_map(|device| {
                    device
                        .identity_error
                        .as_ref()
                        .and_then(|error| error.windows_error)
                }),
                details: &details,
            });
        }
        if previous.as_ref().is_none_or(|old| {
            old.selection != current.selection
                || old.effective_interfaces != current.effective_interfaces
        }) {
            self.record_event(Event {
                level: Level::Info,
                module: "base_monitor",
                operation: "network_selection",
                result: "applied",
                windows_error: None,
                details: &current.selection_text(),
            });
        }
        self.record_metric_transition(
            "network_sample",
            previous.as_ref().map(|s| &s.network),
            &current.network,
        );
        self.record_metric_transition(
            "cpu_sample",
            previous.as_ref().map(|s| &s.cpu_percent),
            &current.cpu_percent,
        );
        self.record_metric_transition(
            "gpu_sample",
            previous.as_ref().map(|s| &s.gpu.percent),
            &current.gpu.percent,
        );
        self.record_metric_transition(
            "disk_sample",
            previous.as_ref().map(|s| &s.disk.percent),
            &current.disk.percent,
        );
        self.record_metric_transition(
            "cpu_frequency_sample",
            previous.as_ref().map(|s| &s.cpu_frequency_ghz),
            &current.cpu_frequency_ghz,
        );
    }

    pub(super) fn toggle_debug(&self, hwnd: HWND) {
        // SAFETY: the checkbox is owned by this UI thread, and BM_GETCHECK has no pointers.
        let enabled =
            unsafe { SendMessageW(self.controls.debug.get(), BM_GETCHECK, None, None) }.0 == 1;
        let result = self.run_log.borrow_mut().set_debug(enabled);
        if let Err(error) = result {
            let previous = self.run_log.borrow().debug_enabled();
            // SAFETY: same live checkbox; BM_SETCHECK takes an integer state only.
            unsafe {
                SendMessageW(
                    self.controls.debug.get(),
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(previous))),
                    None,
                )
            };
            let message = wide(&localization::format(
                "ui.could_not_save_detailed_debugging_settings",
                &[&error.to_string()],
            ));
            // SAFETY: no state borrow crosses the modal message box.
            unsafe {
                MessageBoxW(
                    Some(hwnd),
                    PCWSTR(message.as_ptr()),
                    TITLE,
                    MB_OK | MB_ICONERROR,
                )
            };
        }
    }

    pub(super) fn open_logs(&self, hwnd: HWND) {
        let directory = self
            .run_log
            .borrow()
            .path()
            .parent()
            .expect("log has a directory")
            .to_owned();
        let path = wide(&directory.to_string_lossy());
        // SAFETY: opens the app's own directory through the shell; strings live through the call.
        let result = unsafe {
            ShellExecuteW(
                Some(hwnd),
                w!("open"),
                PCWSTR(path.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            )
        }
        .0 as isize;
        let failed = result <= 32;
        self.record_event(Event {
            level: if failed { Level::Error } else { Level::Info },
            module: "desktop",
            operation: "open_log_directory",
            result: if failed { "failed" } else { "ok" },
            windows_error: if failed {
                i32::try_from(result).ok()
            } else {
                None
            },
            details: &directory.to_string_lossy(),
        });
        if failed {
            show_error(localization::text(
                "ui.could_not_open_the_log_folder_copy_the_current_log_path_to_locate_it",
            ));
        }
    }

    pub(super) fn show_crash_details(&self, hwnd: HWND) {
        let log = self.run_log.borrow();
        let directory = log
            .path()
            .parent()
            .expect("log has a directory")
            .join("crashes");
        let message = wide(&localization::format(
            "ui.current_run_build_current_log_crash_artifacts_up_to_16_events_and_matching_dumps_are_ret",
            &[
                log.run_id(),
                BUILD_ID,
                &log.path().display().to_string(),
                &directory.display().to_string(),
            ],
        ));
        drop(log);
        // SAFETY: owned UTF-16 message lives across the synchronous dialog; no state borrow crosses it.
        unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), TITLE, MB_OK);
        }
    }
}
