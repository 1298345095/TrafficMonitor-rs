//! Publishes fresh monitoring observations to the native presentations.

use super::state::WindowState;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    localization,
    monitor::NetworkSelection,
};
use windows::Win32::{
    Foundation::HWND,
    UI::Shell::{NIM_MODIFY, Shell_NotifyIconW},
};

impl WindowState {
    #[allow(
        clippy::too_many_lines,
        reason = "keep one snapshot refresh and its native control updates together"
    )]
    pub(super) fn refresh_memory(&self, hwnd: HWND) {
        self.poll_modern_import(hwnd);
        self.refresh_geo_updates();
        self.record_process_history_events();
        self.refresh_history();
        let Some((publication, snapshot)) = self.sampling.worker.snapshot_observation() else {
            return;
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
        self.refresh_notifications(hwnd);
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
        if let Some(view) = self.floating.window.borrow().as_ref()
            && let Err(error) = view.update(self.floating_content())
        {
            self.windows_failure("floating_update", &error);
        }
        if let Some(taskbar) = self.taskbar.display.borrow().as_ref() {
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
        self.record_event(Event {
            level: Level::Debug,
            module: "desktop",
            operation: "refresh",
            result: "ok",
            windows_error: None,
            details: &self.sampling.memory.get().display_text(),
        });
        if self.tray.registration.get().present() {
            let data = self.tray_data(hwnd);
            // SAFETY: updates only this window's registered icon with an owned UTF-16 tooltip.
            if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.as_bool() {
                // Explorer can disappear before TaskbarCreated arrives. Keep the failed update
                // in diagnostics, but do not turn a recoverable shell outage into an exit error.
                self.record_event(Event {
                    level: Level::Error,
                    module: "desktop",
                    operation: "tray_tooltip",
                    result: "failed",
                    windows_error: None,
                    details: "Shell_NotifyIconW(NIM_MODIFY) returned false",
                });
            }
        }
    }
}
