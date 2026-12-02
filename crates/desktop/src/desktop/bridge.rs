//! Projects desktop state into the UI contract and applies UI actions.

use super::{
    EXIT_COMMAND,
    commands::desktop_command_id,
    modern_ui,
    state::WindowState,
    ui_protocol::{Action, DeviceChoice, FloatingPreference, Snapshot},
};
use crate::settings_controls::SettingsControls;
use traffic_monitor_rs::{
    diagnostics::BUILD_ID,
    floating::{
        FULLSCREEN_FLOATING, FloatingWindow, LOCK_FLOATING, MOUSE_THROUGH_FLOATING, SHOW_FLOATING,
        SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    localization,
    monitor::NetworkSelection,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{BM_SETCHECK, PostMessageW, SendMessageW, WM_COMMAND},
};

impl WindowState {
    #[allow(
        clippy::too_many_lines,
        reason = "one snapshot projects the desktop owners for the WinUI thread"
    )]
    pub(super) fn modern_snapshot(&self) -> Snapshot {
        use traffic_monitor_rs::display_settings::MonitorItem;
        let snapshot = self.sampling.snapshot.borrow();
        let display = self.preferences.display.borrow();
        let mut gpus = vec![DeviceChoice {
            key: None,
            session: None,
            label: localization::text("ui.automatic_all_hardware_gpus").into(),
        }];
        let mut disks = vec![DeviceChoice {
            key: None,
            session: None,
            label: localization::text("ui.all_physical_disks").into(),
        }];
        if let Some(snapshot) = snapshot.as_ref() {
            gpus.extend(snapshot.gpu.devices.iter().map(|device| {
                DeviceChoice {
                    key: Some(device.key.clone()),
                    session: (snapshot
                        .gpu
                        .devices
                        .iter()
                        .filter(|other| other.key == device.key)
                        .count()
                        > 1)
                    .then(|| device.id.clone()),
                    label: format!("{} ({})", device.name, device.id),
                }
            }));
            disks.extend(snapshot.disk.devices.iter().map(|device| {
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
        }
        Snapshot {
            display: display.clone(),
            silent_startup: self.preferences.login.get().silent_startup,
            root: Some(self.data_root.clone()),
            monitor: Some(self.process.monitor.handle()),
            base: snapshot
                .as_ref()
                .map(|snapshot| std::sync::Arc::new(snapshot.clone())),
            history: self
                .sampling
                .worker
                .history_snapshot()
                .map(std::sync::Arc::new),
            diagnostics: {
                let log = self.run_log.borrow();
                format!(
                    "{}: {}
{}: {}
{}: {}
{}: {}",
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
                        .display()
                )
            },
            process: Some(self.process.monitor.handle().snapshot()),
            process_settings: self.modern.details_settings.borrow().clone(),
            process_theme: self.process.ranking_preferences.borrow().color_mode,
            ranking_settings: self.process.ranking_preferences.borrow().clone(),
            geo: self.geolocation.last_status.borrow().clone(),
            geo_enabled: self
                .geolocation
                .updates
                .borrow()
                .as_ref()
                .is_some_and(|m| m.settings().enabled),
            floating: self
                .floating
                .window
                .borrow()
                .as_ref()
                .map_or_else(Default::default, FloatingWindow::settings),
            metrics: [
                MonitorItem::Upload,
                MonitorItem::Download,
                MonitorItem::Cpu,
                MonitorItem::Memory,
            ]
            .map(|item| {
                (
                    item.label().into(),
                    display.item_value(item, snapshot.as_ref()),
                )
            })
            .into(),
            networks: self.sampling.connections.borrow().clone(),
            network: snapshot
                .as_ref()
                .map_or(NetworkSelection::Automatic, |snapshot| snapshot.selection),
            gpus,
            disks,
            collection: self.preferences.login.get().process_monitoring_enabled,
            debug: self.run_log.borrow().debug_enabled(),
            gpu_session: self.sampling.worker.gpu_current_luid(),
            taskbars: self
                .windows
                .settings
                .borrow()
                .as_ref()
                .map_or_else(Vec::new, SettingsControls::taskbar_choices),
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one ordered drain applies typed UI actions to the existing desktop owners"
    )]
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
                    if let Some(ui) = self.modern.ui.borrow().as_ref() {
                        ui.publish(self.modern_snapshot());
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
                    // SAFETY: the existing logging command reads this owned native checkbox.
                    unsafe {
                        SendMessageW(
                            self.controls.debug.get(),
                            BM_SETCHECK,
                            Some(WPARAM(usize::from(enabled))),
                            None,
                        );
                    }
                    self.toggle_debug(hwnd);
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
