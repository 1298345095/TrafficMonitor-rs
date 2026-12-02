//! Coordinates taskbar selection and Explorer recovery.

use super::state::WindowState;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    taskbar::{ReconcileOutcome, TaskbarDisplay, TaskbarTargets},
};
use windows::Win32::Foundation::HWND;

impl WindowState {
    pub(super) fn selected_taskbar_root(
        &self,
        previous: Option<&TaskbarDisplay>,
    ) -> Result<HWND, String> {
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
        let targets = targets?;
        Ok(previous.map_or_else(
            || targets.root_for(&preference),
            |view| view.resolve_root(&targets, &preference),
        ))
    }

    pub(super) fn reconcile_taskbar(&self, hwnd: HWND) {
        let content = self.display_content();
        let result = {
            let mut slot = self.taskbar.display.borrow_mut();
            if self
                .floating
                .window
                .borrow()
                .as_ref()
                .is_some_and(|view| !view.settings().taskbar_visible)
            {
                // The settings page still needs current choices while its native display is hidden.
                let _ = self.selected_taskbar_root(None);
                let released = slot
                    .as_mut()
                    .map_or(Ok(()), |taskbar| taskbar.try_detach().map(|_| ()));
                if released.is_ok() {
                    slot.take();
                }
                released.map(|()| ReconcileOutcome::Unchanged)
            } else {
                self.selected_taskbar_root(slot.as_ref()).and_then(|root| {
                    if let Some(taskbar) = slot.as_mut() {
                        let _ = taskbar.update(content);
                        taskbar.reconcile_to(root)
                    } else {
                        TaskbarDisplay::attach_to(hwnd, content, root).map(|taskbar| {
                            *slot = Some(taskbar);
                            ReconcileOutcome::Recovered
                        })
                    }
                })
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
                    .as_ref()
                    .map(TaskbarDisplay::status);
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
