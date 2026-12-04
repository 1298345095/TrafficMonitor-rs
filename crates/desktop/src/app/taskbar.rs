//! Coordinates taskbar selection and Explorer recovery.

use super::state::WindowState;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    taskbar::{ReconcileOutcome, TaskbarTargets},
};
use windows::Win32::Foundation::HWND;

impl WindowState {
    pub(super) fn taskbar_inventory(&self) -> Result<TaskbarTargets, String> {
        let targets = traffic_monitor_rs::taskbar::discover_targets();
        let choices = targets
            .as_ref()
            .map_or_else(|_| Vec::new(), TaskbarTargets::choices);
        if targets.is_ok()
            && matches!(
                self.preferences.display.borrow().taskbar_target(),
                Some(
                    traffic_monitor_rs::taskbar_target::TaskbarTargetPreference::LegacySecondary(_)
                )
            )
            && let Some(settings) = self
                .preferences
                .host_settings_store
                .bind_taskbar_target(&choices)
                .map_err(|error| error.to_string())?
        {
            self.preferences.display.replace(settings);
        }
        let preference = self
            .preferences
            .display
            .borrow()
            .taskbar_target()
            .cloned()
            .unwrap_or_default();
        self.taskbar
            .choices
            .replace(traffic_monitor_rs::taskbar_target::choice_labels(
                &choices,
                targets
                    .as_ref()
                    .ok()
                    .and_then(|targets| targets.primary_device()),
                &preference,
            ));
        targets
    }

    pub(super) fn reconcile_taskbar(&self, hwnd: HWND) {
        let content = self.display_content();
        let targets = self.taskbar_inventory();
        let preference = self
            .preferences
            .display
            .borrow()
            .taskbar_target()
            .cloned()
            .unwrap_or_default();
        let result = {
            let mut views = self.taskbar.display.borrow_mut();
            if self
                .floating
                .window
                .borrow()
                .as_ref()
                .is_some_and(|view| !view.settings().taskbar_visible)
            {
                views.release_all().map(|()| ReconcileOutcome::Unchanged)
            } else {
                targets.and_then(|targets| views.reconcile(hwnd, &content, &targets, &preference))
            }
        };
        match result {
            Ok(ReconcileOutcome::Unchanged) if self.taskbar.unavailable_since.get().is_none() => {}
            Ok(outcome) => {
                let elapsed = self
                    .taskbar
                    .unavailable_since
                    .take()
                    .map(|start| start.elapsed());
                let status = self
                    .taskbar
                    .display
                    .borrow()
                    .iter()
                    .map(traffic_monitor_rs::taskbar::TaskbarDisplay::status)
                    .collect::<Vec<_>>();
                self.record_event(Event {
                    level: Level::Info,
                    module: "taskbar",
                    operation: "reconcile",
                    result: if outcome == ReconcileOutcome::Recovered || elapsed.is_some() {
                        "recovered"
                    } else {
                        "layout_changed"
                    },
                    windows_error: None,
                    details: &format!(
                        "outcome={outcome:?} since_unavailable_ms={:?} status={status:?}",
                        elapsed.map(|duration| duration.as_millis())
                    ),
                });
                self.taskbar
                    .result
                    .replace(format!("{outcome:?}: {status:?}"));
            }
            Err(error) => {
                if self.taskbar.unavailable_since.get().is_none() {
                    self.taskbar
                        .unavailable_since
                        .set(Some(std::time::Instant::now()));
                }
                let details = format!("reconcile failed: {error}");
                if *self.taskbar.result.borrow() != details {
                    self.record_event(Event {
                        level: Level::Warning,
                        module: "taskbar",
                        operation: "reconcile",
                        result: "pending",
                        windows_error: None,
                        details: &details,
                    });
                    self.taskbar.result.replace(details);
                }
            }
        }
        self.reconcile_tray(hwnd);
    }
}
