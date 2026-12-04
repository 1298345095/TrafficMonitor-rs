//! Projects desktop state into the UI contract and applies UI actions.

use super::{
    EXIT_COMMAND,
    commands::desktop_command_id,
    modern_ui,
    state::WindowState,
    ui_protocol::{Action, DeviceChoice, FloatingPreference, Snapshot},
};
use std::sync::Arc;
use traffic_monitor_rs::{
    diagnostics::BUILD_ID,
    floating::{
        FULLSCREEN_FLOATING, FloatingWindow, LOCK_FLOATING, MOUSE_THROUGH_FLOATING, SHOW_FLOATING,
        SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    geolocation::update::GeoUpdateManager,
    localization,
    monitor::NetworkSelection,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_COMMAND},
};

/// Borrow current owner state first; allocate a UI projection only after it changes.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent saved preferences in the immutable UI projection"
)]
struct SnapshotInputs<'a> {
    local_date: traffic_monitor_rs::history::LocalDate,
    display: &'a traffic_monitor_rs::display_settings::DisplaySettings,
    silent_startup: bool,
    base: Option<&'a traffic_monitor_rs::monitor::BaseSnapshot>,
    history: Option<Arc<traffic_monitor_rs::monitor::HistorySnapshot>>,
    process: Option<Arc<traffic_monitor_rs::process_monitor::ProcessMonitorView>>,
    process_settings: Option<&'a traffic_monitor_rs::process_details::ProcessDetailsSettings>,
    ranking_settings: &'a traffic_monitor_rs::process_ranking::ProcessRankingSettings,
    geo: Option<&'a traffic_monitor_rs::geolocation::update::GeoUpdateStatus>,
    geo_enabled: bool,
    geo_database_revision: u64,
    floating: traffic_monitor_rs::floating::FloatingSettings,
    networks: &'a [(NetworkSelection, String)],
    taskbars: &'a [(
        traffic_monitor_rs::taskbar_target::TaskbarTargetPreference,
        String,
    )],
    collection: bool,
    debug: bool,
    gpu_session: Option<String>,
}

fn same_publication<T>(left: Option<&Arc<T>>, right: Option<&Arc<T>>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => Arc::ptr_eq(left, right),
        (None, None) => true,
        _ => false,
    }
}

fn gpu_choices(
    base: Option<&traffic_monitor_rs::monitor::BaseSnapshot>,
    previous: Option<&Snapshot>,
) -> Arc<[DeviceChoice]> {
    let devices = base.map_or(&[][..], |base| base.gpu.devices.as_slice());
    if let Some(previous) = previous.filter(|previous| {
        previous
            .base
            .as_deref()
            .map_or(&[][..], |base| base.gpu.devices.as_slice())
            == devices
    }) {
        return Arc::clone(&previous.gpus);
    }
    let mut choices = vec![DeviceChoice {
        key: None,
        session: None,
        label: localization::text("ui.automatic_all_hardware_gpus").into(),
    }];
    let mut counts = std::collections::BTreeMap::new();
    for device in devices {
        *counts.entry(device.key.as_str()).or_insert(0_usize) += 1;
    }
    choices.extend(devices.iter().map(|device| DeviceChoice {
        key: Some(device.key.clone()),
        session: (counts[device.key.as_str()] > 1).then(|| device.id.clone()),
        label: format!("{} ({})", device.name, device.id),
    }));
    choices.into()
}

fn disk_choices(
    base: Option<&traffic_monitor_rs::monitor::BaseSnapshot>,
    previous: Option<&Snapshot>,
) -> Arc<[DeviceChoice]> {
    let devices = base.map_or(&[][..], |base| base.disk.devices.as_slice());
    if let Some(previous) = previous.filter(|previous| {
        previous
            .base
            .as_deref()
            .map_or(&[][..], |base| base.disk.devices.as_slice())
            == devices
    }) {
        return Arc::clone(&previous.disks);
    }
    let mut choices = vec![DeviceChoice {
        key: None,
        session: None,
        label: localization::text("ui.all_physical_disks").into(),
    }];
    choices.extend(devices.iter().map(|device| {
        DeviceChoice {
            key: Some(
                device
                    .key
                    .clone()
                    .unwrap_or_else(|| format!("unidentified:{}", device.instance)),
            ),
            session: None,
            label: device.instance.clone(),
        }
    }));
    choices.into()
}

impl SnapshotInputs<'_> {
    fn matches(&self, previous: &Snapshot) -> bool {
        // Compare the effective base values, not just its publication timestamp:
        // independent disk/GPU results and freshness invalidation can change them.
        self.local_date == previous.local_date
            && *self.display == previous.display
            && self.silent_startup == previous.silent_startup
            && self.base == previous.base.as_deref()
            && same_publication(self.history.as_ref(), previous.history.as_ref())
            && same_publication(self.process.as_ref(), previous.process.as_ref())
            && self.process_settings == previous.process_settings.as_ref()
            && *self.ranking_settings == previous.ranking_settings
            && self.ranking_settings.color_mode == previous.process_theme
            && self.geo == previous.geo.as_ref()
            && self.geo_enabled == previous.geo_enabled
            && self.geo_database_revision == previous.geo_database_revision
            && self.floating == previous.floating
            && self.networks == previous.networks.as_slice()
            && self.taskbars == previous.taskbars.as_slice()
            && self.collection == previous.collection
            && self.debug == previous.debug
            && self.gpu_session == previous.gpu_session
    }

    fn into_snapshot(
        self,
        previous: Option<&Snapshot>,
        root: Option<std::path::PathBuf>,
        monitor: Option<traffic_monitor_rs::process_monitor::ProcessMonitorHandle>,
        diagnostics: String,
    ) -> Snapshot {
        use traffic_monitor_rs::display_settings::MonitorItem;
        let same_base = previous.is_some_and(|previous| previous.base.as_deref() == self.base);
        let base = if same_base {
            previous.and_then(|previous| previous.base.clone())
        } else {
            self.base.cloned().map(Arc::new)
        };
        let gpus = gpu_choices(self.base, previous);
        let disks = disk_choices(self.base, previous);
        let metrics = previous
            .filter(|previous| same_base && previous.display == *self.display)
            .map_or_else(
                || {
                    [
                        MonitorItem::Upload,
                        MonitorItem::Download,
                        MonitorItem::Cpu,
                        MonitorItem::Memory,
                    ]
                    .map(|item| {
                        (
                            item.label().into(),
                            self.display.item_value(item, self.base),
                        )
                    })
                    .into()
                },
                |previous| previous.metrics.clone(),
            );
        Snapshot {
            local_date: self.local_date,
            display: self.display.clone(),
            silent_startup: self.silent_startup,
            root,
            monitor,
            base,
            history: self.history,
            diagnostics,
            process: self.process,
            process_settings: self.process_settings.cloned(),
            process_theme: self.ranking_settings.color_mode,
            ranking_settings: self.ranking_settings.clone(),
            geo: self.geo.cloned(),
            geo_enabled: self.geo_enabled,
            geo_database_revision: self.geo_database_revision,
            floating: self.floating,
            metrics,
            networks: self.networks.to_vec(),
            network: self
                .base
                .map_or(NetworkSelection::Automatic, |base| base.selection),
            gpus,
            disks,
            collection: self.collection,
            debug: self.debug,
            gpu_session: self.gpu_session,
            taskbars: self.taskbars.to_vec(),
        }
    }
}

impl WindowState {
    pub(super) fn modern_snapshot(&self) -> Snapshot {
        self.next_modern_snapshot(None)
            .expect("initial UI snapshot")
    }

    pub(super) fn publish_modern_snapshot(&self) {
        if let Some(ui) = self.modern.ui.borrow().as_ref() {
            let previous = ui.current_snapshot();
            if let Some(snapshot) = self.next_modern_snapshot(Some(&previous)) {
                ui.publish(snapshot);
            }
        }
    }

    fn next_modern_snapshot(&self, previous: Option<&Snapshot>) -> Option<Snapshot> {
        let base = self.sampling.snapshot.borrow();
        let display = self.preferences.display.borrow();
        let process_settings = self.modern.details_settings.borrow();
        let ranking_settings = self.process.ranking_preferences.borrow();
        let geo = self.geolocation.last_status.borrow();
        let geo_updates = self.geolocation.updates.borrow();
        let networks = self.sampling.connections.borrow();
        let taskbars = self.taskbar.choices.borrow();
        let monitor = self.process.monitor.handle();
        let inputs = SnapshotInputs {
            local_date: traffic_monitor_rs::history::LocalDate::now(),
            display: &display,
            silent_startup: self.preferences.login.get().silent_startup,
            base: base.as_ref(),
            history: self.sampling.worker.history_snapshot(),
            process: Some(monitor.snapshot()),
            process_settings: process_settings.as_ref(),
            ranking_settings: &ranking_settings,
            geo: geo.as_ref(),
            geo_enabled: geo_updates
                .as_ref()
                .is_some_and(|manager| manager.settings().enabled),
            geo_database_revision: geo_updates
                .as_ref()
                .map_or(0, GeoUpdateManager::database_revision),
            floating: self
                .floating
                .window
                .borrow()
                .as_ref()
                .map_or_else(Default::default, FloatingWindow::settings),
            networks: &networks,
            taskbars: &taskbars,
            collection: self.preferences.login.get().process_monitoring_enabled,
            debug: self.run_log.borrow().debug_enabled(),
            gpu_session: self.sampling.worker.gpu_current_luid(),
        };
        if previous.is_some_and(|previous| inputs.matches(previous)) {
            return None;
        }
        // Run identity and log paths stay fixed for this desktop session.
        let diagnostics = previous.map_or_else(
            || self.modern_diagnostics(),
            |previous| previous.diagnostics.clone(),
        );
        Some(inputs.into_snapshot(
            previous,
            Some(self.data_root.clone()),
            Some(monitor),
            diagnostics,
        ))
    }

    fn modern_diagnostics(&self) -> String {
        let log = self.run_log.borrow();
        format!(
            "{}: {}\n{}: {}\n{}: {}\n{}: {}",
            localization::text("ui.current_run"),
            log.run_id(),
            localization::text("ui.build_label"),
            BUILD_ID,
            localization::text("ui.current_log"),
            log.path().display(),
            localization::text("ui.crash_evidence"),
            log.path()
                .parent()
                .expect("logs directory")
                .join("crashes")
                .display(),
        )
    }

    pub(super) fn modern_actions(&self, hwnd: HWND) {
        // Release the endpoint borrow before commands that can run a nested native message loop.
        let actions = self
            .modern
            .ui
            .borrow()
            .as_ref()
            .map_or_else(Vec::new, modern_ui::ModernUi::actions);
        for action in actions {
            match action {
                Action::Hover(action) => self.modern_hover_action(action),
                Action::Dialog(command, reply) => {
                    self.modern_dialog_command(hwnd, command, reply);
                }
                Action::Close => {
                    let access = self.recovery_access();
                    if self.tray.registration.get().present()
                        || access.taskbar_operable
                        || access.floating_operable
                    {
                        if let Some(ui) = self.modern.ui.borrow().as_ref() {
                            ui.hide();
                        }
                    } else {
                        // SAFETY: the same recovery rule as the legacy close path; exit instead of
                        // leaving a hidden application with no usable entry point.
                        unsafe {
                            let _ = PostMessageW(
                                Some(hwnd),
                                WM_COMMAND,
                                WPARAM(usize::from(EXIT_COMMAND)),
                                LPARAM(0),
                            );
                        }
                    }
                }
                Action::Save(candidate, gpu_session, language, silent_startup) => {
                    let result = self.commit_modern_settings(
                        hwnd,
                        candidate,
                        gpu_session,
                        language,
                        silent_startup,
                    );
                    self.publish_modern_snapshot();
                    if let Some(ui) = self.modern.ui.borrow().as_ref() {
                        ui.saved(result);
                    }
                }
                Action::Network(selection) => {
                    self.sampling.worker.select(selection);
                    self.process.monitor.handle().select_network(selection);
                }
                Action::Floating(command, enabled) => {
                    let current = self
                        .floating
                        .window
                        .borrow()
                        .as_ref()
                        .map(FloatingWindow::settings);
                    let current = current.map(|settings| match command {
                        FloatingPreference::Visible => settings.visible,
                        FloatingPreference::AlwaysOnTop => settings.always_on_top,
                        FloatingPreference::Locked => settings.locked,
                        FloatingPreference::ClickThrough => settings.click_through,
                        FloatingPreference::HideFullscreen => settings.hide_fullscreen,
                        FloatingPreference::TaskbarVisible => settings.taskbar_visible,
                    });
                    if current.is_some_and(|current| current != enabled) {
                        let native_command = match command {
                            FloatingPreference::Visible => SHOW_FLOATING,
                            FloatingPreference::AlwaysOnTop => TOPMOST_FLOATING,
                            FloatingPreference::Locked => LOCK_FLOATING,
                            FloatingPreference::ClickThrough => MOUSE_THROUGH_FLOATING,
                            FloatingPreference::HideFullscreen => FULLSCREEN_FLOATING,
                            FloatingPreference::TaskbarVisible => SHOW_TASKBAR,
                        };
                        self.floating_command(hwnd, native_command);
                    }
                }
                Action::Debug(enabled) => {
                    let result = self.set_debug(enabled);
                    self.publish_modern_snapshot();
                    if let Some(ui) = self.modern.ui.borrow().as_ref() {
                        ui.debug_saved(result);
                    }
                }
                Action::Command(command) => {
                    let Some(command) = desktop_command_id(command) else {
                        continue;
                    };
                    // SAFETY: posting a value-only command to this live controller avoids retaining
                    // a state borrow across dialogs, elevation prompts or other nested message loops.
                    unsafe {
                        let _ = PostMessageW(
                            Some(hwnd),
                            WM_COMMAND,
                            WPARAM(usize::from(command)),
                            LPARAM(0),
                        );
                    }
                }
                Action::Failed(error) => self.modern_ui_failed(hwnd, &error),
            }
        }
    }
}

#[cfg(test)]
mod tests;
