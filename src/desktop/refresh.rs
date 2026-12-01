//! Publishes fresh monitoring observations to the native presentations.

use super::{native::wide, state::WindowState};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    history::LocalDate,
    localization,
    monitor::NetworkSelection,
    native_metric_label::update as update_metric_label,
    taskbar_appearance::ThemeState,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{
        Shell::{NIM_MODIFY, Shell_NotifyIconW},
        WindowsAndMessaging::{CB_ADDSTRING, CB_RESETCONTENT, CB_SETCURSEL, SendMessageW},
    },
};

impl WindowState {
    #[allow(
        clippy::too_many_lines,
        reason = "keep one snapshot refresh and its native control updates together"
    )]
    pub(super) fn refresh_memory(&self, hwnd: HWND) {
        self.poll_modern_import(hwnd);
        self.refresh_geo_updates();
        self.refresh_process_ranking();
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
        if let Some(settings) = self.windows.settings.borrow().as_ref() {
            settings.update_gpu(&snapshot.gpu);
            settings.update_disk(&snapshot.disk);
        }
        if let Some(details) = self.windows.network_details.borrow().as_ref() {
            details.update(&snapshot);
            for error in details.diagnostics() {
                self.record_event(Event {
                    level: Level::Warning,
                    module: "network_details",
                    operation: "read",
                    result: "unavailable",
                    windows_error: error.windows_error,
                    details: &error.message,
                });
            }
        }
        self.sampling.memory.set(snapshot.memory);
        self.refresh_notifications(hwnd);
        let texts = [
            snapshot.network_text(),
            snapshot.cpu_text(),
            snapshot.selection_text(),
            localization::format(
                "ui.target_interval_ms_current_interval_1_kib_1024_bytes",
                &[
                    &self.preferences.display.borrow().refresh_ms().to_string(),
                    &snapshot.interval.map_or_else(
                        || localization::text("ui.waiting_for_the_next_sample").into(),
                        |d| localization::format("ui.s", &[&format!("{:.2}", d.as_secs_f64())]),
                    ),
                ],
            ),
        ];
        for (label, text) in self.controls.metrics.get().into_iter().zip(texts) {
            let _ = update_metric_label(label, &text);
        }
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
        if let NetworkSelection::Interface(id) = snapshot.selection {
            if !items
                .iter()
                .any(|(selection, _)| *selection == snapshot.selection)
            {
                items.push((
                    snapshot.selection,
                    localization::format("ui.removed_interface", &[&id.to_string()]),
                ));
            }
        }
        if *self.sampling.connections.borrow() != items {
            // SAFETY: combo is this thread's live child; SendMessage copies each string synchronously.
            unsafe {
                SendMessageW(self.controls.connection.get(), CB_RESETCONTENT, None, None);
                for (_, name) in &items {
                    let name = wide(name);
                    SendMessageW(
                        self.controls.connection.get(),
                        CB_ADDSTRING,
                        None,
                        Some(LPARAM(name.as_ptr() as isize)),
                    );
                }
                let selected = items
                    .iter()
                    .position(|(selection, _)| *selection == snapshot.selection)
                    .unwrap_or(0);
                SendMessageW(
                    self.controls.connection.get(),
                    CB_SETCURSEL,
                    Some(WPARAM(selected)),
                    None,
                );
            }
            self.sampling.connections.replace(items);
        }
        self.sampling.snapshot.replace(Some(snapshot));
        if let Some(window) = self.windows.appearance.borrow().as_ref() {
            window.refresh(
                &self.preferences.display.borrow(),
                self.sampling.snapshot.borrow().as_ref(),
                self.today_bytes(LocalDate::now()),
                self.sampling.observation.get(),
                ThemeState::read(),
            );
        }
        if let Some(view) = self.floating.window.borrow().as_ref() {
            if let Err(error) = view.update(self.floating_content()) {
                self.windows_failure("floating_update", &error);
            }
        }
        if let Some(taskbar) = self.taskbar.display.borrow().as_ref() {
            // The module retains this snapshot even while Explorer's child is gone. The separate
            // reconciliation timer records outage/recovery transitions without per-sample errors.
            if let Err(error) = taskbar.update(self.display_content()) {
                if !error.contains("child no longer exists") {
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
        self.record_event(Event {
            level: Level::Debug,
            module: "desktop",
            operation: "refresh",
            result: "ok",
            windows_error: None,
            details: &self.sampling.memory.get().display_text(),
        });
        if let Err(error) = update_metric_label(
            self.controls.memory.get(),
            &self.sampling.memory.get().display_text(),
        ) {
            self.windows_failure("SetWindowTextW", &error);
        }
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
