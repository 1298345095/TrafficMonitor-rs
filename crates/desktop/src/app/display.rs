//! Projects display content and commits display preferences.

use super::state::WindowState;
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
                &self.process.monitor.handle().snapshot().ranking,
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
        self.preferences.display.replace(candidate);
        self.record_event(Event {
            level: Level::Info,
            module: "settings",
            operation: "save_display",
            result: "ok",
            windows_error: None,
            details: &self.preferences.display_store.path().display().to_string(),
        });
        // Project the newly selected GPU and disk before acknowledging the settings save.
        self.accept_latest_sample();
        self.refresh_display_preferences(hwnd);
        Ok(localization::format(
            "ui.applied_and_saved",
            &[&self.preferences.display_store.path().display().to_string()],
        ))
    }
}
