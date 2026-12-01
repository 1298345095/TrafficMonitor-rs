//! Projects durable daily history into desktop views.

use super::{native::show_error, state::WindowState};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    history::LocalDate,
    localization,
};

impl WindowState {
    pub(super) fn today_bytes(&self, date: LocalDate) -> Option<u64> {
        self.sampling
            .worker
            .history_snapshot()
            .and_then(|snapshot| snapshot.today_bytes(date))
    }

    pub(super) fn refresh_history(&self) {
        if let Some(result) = self.sampling.worker.take_import_result() {
            if let Some(reply) = self.modern.history_import.borrow_mut().take() {
                let _ = reply.send(
                    result
                        .as_ref()
                        .map(|value| value.summary.clone())
                        .map_err(Clone::clone),
                );
            }
            if let Some(window) = self.windows.history_import.borrow().as_ref() {
                window.set_result(&result.map_or_else(
                    |error| {
                        localization::format("ui.import_failed_the_previous_import_and_this_application_s_totals_are_retained", &[&error])
                    },
                    |result| result.summary,
                ));
            }
        }
        for event in self.sampling.worker.history_events() {
            self.record_event(Event {
                level: if event.error.is_some() {
                    Level::Error
                } else {
                    Level::Info
                },
                module: "host_history",
                operation: event.operation,
                result: if event.error.is_some() {
                    "failed"
                } else {
                    "ok"
                },
                windows_error: event.windows_error,
                details: event.error.as_deref().unwrap_or(&event.details),
            });
        }
        if let Some(snapshot) = self.sampling.worker.history_snapshot() {
            if snapshot.error != *self.sampling.history_error.borrow() {
                if snapshot.error.is_some() {
                    show_error(&snapshot.status);
                }
                self.sampling.history_error.replace(snapshot.error.clone());
            }
            if let Some(history) = self.windows.history.borrow().as_ref() {
                if let Err(error) = history.refresh(&snapshot) {
                    self.windows_failure("refresh history", &error);
                }
                for diagnostic in history.diagnostics() {
                    self.record_event(Event {
                        level: Level::Warning,
                        module: "history_browser",
                        operation: "view",
                        result: "failed",
                        windows_error: diagnostic.windows_error,
                        details: &diagnostic.message,
                    });
                }
            }
        }
    }
}
