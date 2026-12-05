//! Polls desktop workers on the sampling timer and presents the accepted observation.

use super::state::WindowState;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    localization,
    monitor::NetworkSelection,
};
use windows::Win32::Foundation::HWND;

impl WindowState {
    pub(super) fn on_sample_timer(&self, hwnd: HWND) {
        self.record_service_events();
        let import_committed = self.poll_modern_import();
        self.refresh_geo_updates();
        self.record_process_history_events();
        self.refresh_history();
        if self.accept_latest_sample() {
            self.refresh_notifications(hwnd);
            self.redraw_displays();
            self.record_event(Event {
                level: Level::Debug,
                module: "desktop",
                operation: "refresh",
                result: "ok",
                windows_error: None,
                details: &self.sampling.memory.get().display_text(),
            });
            self.refresh_tray_tooltip(hwnd);
        }
        if import_committed {
            self.reconcile_taskbar(hwnd);
        }
    }

    pub(super) fn accept_latest_sample(&self) -> bool {
        let Some((publication, snapshot)) = self.sampling.worker.snapshot_observation() else {
            return false;
        };
        if self.sampling.publication.replace(Some(publication)) != Some(publication) {
            self.sampling
                .observation
                .set(self.sampling.observation.get().wrapping_add(1));
        }
        // Observe actual base selection transitions as well as explicit combo commands.
        // Repeated old snapshots must not revert a newly queued user selection.
        if self.process.base_selection.replace(snapshot.selection) != snapshot.selection {
            self.process
                .monitor
                .handle()
                .select_network(snapshot.selection);
        }
        self.record_metric_changes(&snapshot);
        self.sampling.memory.set(snapshot.memory);
        let mut items = vec![
            (
                NetworkSelection::Automatic,
                localization::text("ui.automatic_prefer_the_ipv4_external_route").into(),
            ),
            (
                NetworkSelection::All,
                localization::text("ui.all_interfaces_no_loopback_may_include_virtual_adapters")
                    .into(),
            ),
        ];
        items.extend(snapshot.interfaces.iter().map(|i| {
            (
                NetworkSelection::Interface(i.id),
                format!(
                    "{}{}",
                    i.name,
                    if i.connected {
                        ""
                    } else {
                        localization::text("ui.disconnected_2")
                    }
                ),
            )
        }));
        if let NetworkSelection::Interface(id) = snapshot.selection
            && !items
                .iter()
                .any(|(selection, _)| *selection == snapshot.selection)
        {
            items.push((
                snapshot.selection,
                localization::format("ui.removed_interface", &[&id.to_string()]),
            ));
        }
        self.sampling.connections.replace(items);
        self.sampling.snapshot.replace(Some(snapshot));
        true
    }

    pub(super) fn refresh_display_preferences(&self, hwnd: HWND) {
        if self.sampling.snapshot.borrow().is_some() {
            self.redraw_displays();
        }
        self.reconcile_taskbar(hwnd);
    }

    fn redraw_displays(&self) {
        if let Some(view) = self.floating.window.borrow().as_ref()
            && let Err(error) = view.update(self.floating_content())
        {
            self.windows_failure("floating_update", &error);
        }
        for taskbar in self.taskbar.display.borrow().iter() {
            // The module retains this snapshot even while Explorer's child is gone. The separate
            // reconciliation timer records outage/recovery transitions without per-sample errors.
            if let Err(error) = taskbar.update(self.display_content())
                && !error.contains("child no longer exists")
            {
                let details = format!("update failed: {error}");
                if *self.taskbar.result.borrow() != details {
                    self.record_event(Event {
                        level: Level::Error,
                        module: "taskbar",
                        operation: "update",
                        result: "failed",
                        windows_error: None,
                        details: &details,
                    });
                    self.taskbar.result.replace(details);
                }
            }
        }
    }
}
