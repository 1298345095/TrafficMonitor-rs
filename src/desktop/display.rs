//! Projects display content and commits display preferences.

use super::{modern_ui, state::WindowState, taskbar_appearance_window::AppearanceWindow};
use crate::settings_controls::SettingsControls;
use std::rc::Rc;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    display_settings::{DisplayContent, DisplaySettings},
    history::LocalDate,
    localization,
    taskbar_appearance::ThemeState,
};
use windows::Win32::Foundation::HWND;

impl WindowState {
    pub(super) fn display_content(&self) -> DisplayContent {
        let preferences = self.process.ranking_preferences.borrow();
        let content = self
            .preferences
            .display
            .borrow()
            .content_with_processes(
                self.sampling.snapshot.borrow().as_ref(),
                &self.process.ranking.borrow(),
                preferences.show_process_name,
            )
            .with_today_traffic(self.today_bytes(LocalDate::now()))
            .with_ranking_area(if preferences.transparent_area {
                preferences.transparent_width
            } else {
                0
            });
        self.preferences.taskbar_appearance.borrow().content(
            content,
            self.sampling.snapshot.borrow().as_ref(),
            self.sampling.observation.get(),
            ThemeState::read(),
        )
    }

    pub(super) fn open_appearance(&self, hwnd: HWND) {
        if let Some(ui) = self.modern.ui.borrow().as_ref() {
            ui.open(modern_ui::dialogs::Feature::Appearance);
            return;
        }
        if self.windows.appearance.borrow().is_none() {
            match AppearanceWindow::create(
                hwnd,
                self.data_root.clone(),
                Rc::clone(&self.preferences.taskbar_appearance),
            ) {
                Ok(window) => {
                    window.set_log(Rc::clone(&self.run_log));
                    self.windows.appearance.replace(Some(window));
                }
                Err(error) => {
                    self.windows_failure("open_taskbar_appearance", &error);
                    return;
                }
            }
        }
        if let Some(window) = self.windows.appearance.borrow().as_ref() {
            window.refresh(
                &self.preferences.display.borrow(),
                self.sampling.snapshot.borrow().as_ref(),
                self.today_bytes(LocalDate::now()),
                self.sampling.observation.get(),
                ThemeState::read(),
            );
            window.show();
        }
    }

    pub(super) fn apply_display_settings(&self, hwnd: HWND) {
        let candidate = self
            .windows
            .settings
            .borrow()
            .as_ref()
            .expect("settings controls created")
            .read();
        let candidate = match candidate {
            Ok(settings) => settings,
            Err(error) => {
                self.windows
                    .settings
                    .borrow()
                    .as_ref()
                    .expect("settings controls created")
                    .status(&error);
                self.record_event(Event {
                    level: Level::Warning,
                    module: "settings",
                    operation: "validate_display",
                    result: "rejected",
                    windows_error: None,
                    details: &error,
                });
                return;
            }
        };
        let gpu_session = self
            .windows
            .settings
            .borrow()
            .as_ref()
            .and_then(SettingsControls::gpu_current_luid);
        let result = self.commit_display_settings(hwnd, candidate, gpu_session);
        if let Some(controls) = self.windows.settings.borrow().as_ref() {
            controls.status(&result.unwrap_or_else(|error| error));
        }
    }

    pub(super) fn commit_display_settings(
        &self,
        hwnd: HWND,
        candidate: DisplaySettings,
        gpu_session: Option<String>,
    ) -> Result<String, String> {
        self.preferences
            .display_store
            .save(&candidate)
            .map_err(|error| {
                self.record_event(Event {
                    level: Level::Error,
                    module: "settings",
                    operation: "save_display",
                    result: "failed",
                    windows_error: error.windows_error,
                    details: &error.to_string(),
                });
                localization::format("ui.not_applied_or_saved", &[&error.to_string()])
            })?;
        self.sampling
            .worker
            .set_refresh_interval(candidate.refresh_interval())
            .map_err(|error| {
                self.record_event(Event {
                    level: Level::Error,
                    module: "settings",
                    operation: "apply_display",
                    result: "failed",
                    windows_error: None,
                    details: &error,
                });
                localization::format(
                    "ui.settings_saved_but_the_sampling_interval_was_not_applied",
                    &[&error],
                )
            })?;
        self.sampling
            .worker
            .set_cpu_usage_method(candidate.cpu_usage_method());
        self.sampling
            .worker
            .select_gpu_current(candidate.gpu_device().map(str::to_owned), gpu_session);
        self.sampling
            .worker
            .select_disk(candidate.disk_device().map(str::to_owned));
        if let Some(controls) = self.windows.settings.borrow().as_ref() {
            controls.set_settings(&candidate);
        }
        self.preferences.display.replace(candidate);
        self.record_event(Event {
            level: Level::Info,
            module: "settings",
            operation: "save_display",
            result: "ok",
            windows_error: None,
            details: &self.preferences.display_store.path().display().to_string(),
        });
        self.refresh_memory(hwnd);
        self.reconcile_taskbar(hwnd);
        Ok(localization::format(
            "ui.applied_and_saved",
            &[&self.preferences.display_store.path().display().to_string()],
        ))
    }
}
