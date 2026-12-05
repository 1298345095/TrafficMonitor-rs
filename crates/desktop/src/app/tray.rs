//! Owns the notification-area registration policy and notification delivery.

use super::{
    TRAY_AUTO, TRAY_ICON_FIRST, TRAY_ICON_LAST, TRAY_ID, TRAY_MESSAGE, TRAY_SETTINGS, TRAY_SHOW,
    native::{restore, show_error, show_popup, wide},
    state::WindowState,
};
use std::mem::size_of;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    history::LocalDate,
    localization,
    monitor::BaseSnapshot,
    notifications::Notification,
    tray::{TrayOperation, TrayRegistration, TraySettings, TrayStore},
};
use windows::Win32::{
    Foundation::HWND,
    UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
    },
};

impl WindowState {
    pub(super) fn update_tray_menu(&self) {
        use windows::Win32::UI::WindowsAndMessaging::{
            CheckMenuItem, EnableMenuItem, MF_BYCOMMAND, MF_CHECKED, MF_ENABLED, MF_GRAYED,
            MF_UNCHECKED,
        };
        let settings = self.tray.settings.get();
        let access = self.recovery_access();
        let protected = self.tray.registration.get().present()
            && !access.taskbar_operable
            && !access.floating_operable;
        let selected = self.tray.registration.get().icon().unwrap_or_else(|| {
            settings.effective_icon(traffic_monitor_rs::tray::native::system_light())
        });
        // SAFETY: these menus and value-only item IDs belong to this UI thread.
        unsafe {
            for index in 0..6u16 {
                CheckMenuItem(
                    self.tray.menu,
                    u32::from(TRAY_ICON_FIRST + index),
                    (MF_BYCOMMAND
                        | if selected == u8::try_from(index).expect("six icons") {
                            MF_CHECKED
                        } else {
                            MF_UNCHECKED
                        })
                    .0,
                );
            }
            CheckMenuItem(
                self.tray.menu,
                u32::from(TRAY_AUTO),
                (MF_BYCOMMAND
                    | if settings.auto_adapt {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    })
                .0,
            );
            CheckMenuItem(
                self.tray.menu,
                u32::from(TRAY_SHOW),
                (MF_BYCOMMAND
                    | if self.tray.registration.get().present() {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    })
                .0,
            );
            let _ = EnableMenuItem(
                self.tray.menu,
                u32::from(TRAY_SHOW),
                MF_BYCOMMAND | if protected { MF_GRAYED } else { MF_ENABLED },
            );
        }
    }

    pub(super) fn tray_command(&self, hwnd: HWND, command: u16) {
        if command == TRAY_SETTINGS {
            self.update_tray_menu();
            show_popup(hwnd, self.tray.menu, None);
            return;
        }
        let mut candidate = self.tray.settings.get();
        match command {
            TRAY_AUTO => {
                if candidate.auto_adapt {
                    candidate = TraySettings::new(self.tray.registration.get().icon().unwrap_or_else(|| candidate.effective_icon(traffic_monitor_rs::tray::native::system_light())), false, candidate.show).expect("effective icon is valid");
                } else {
                    candidate.auto_adapt = true;
                }
            }
            TRAY_SHOW => candidate.show = !self.tray.registration.get().present(),
            TRAY_ICON_FIRST..=TRAY_ICON_LAST => {
                candidate = TraySettings::new(
                    u8::try_from(command - TRAY_ICON_FIRST).expect("six icons"),
                    candidate.auto_adapt,
                    candidate.show,
                )
                .expect("menu icon is valid");
            }
            _ => return,
        }
        if command == TRAY_SHOW
            && !candidate.show
            && candidate.effective_visible(self.recovery_access())
        {
            show_error(localization::text(
                "ui.the_tray_stays_visible_because_the_taskbar_entry_is_unavailable_and_the_floating_window",
            ));
            return;
        }
        match self.reconcile_tray_choice(hwnd, candidate) {
            Ok(()) => {
                self.tray.settings.set(candidate);
                if let Err(error) = TrayStore::new(&self.data_root).save(candidate) {
                    self.record_event(Event {
                        level: Level::Error,
                        module: "tray",
                        operation: "save",
                        result: "failed",
                        windows_error: error.raw_os_error(),
                        details: &error.to_string(),
                    });
                    show_error(&localization::format(
                        "ui.tray_choice_applied_but_could_not_be_saved",
                        &[&error.to_string()],
                    ));
                } else {
                    self.record_event(Event {
                        level: Level::Info,
                        module: "tray",
                        operation: "save",
                        result: "saved",
                        windows_error: None,
                        details: &format!("{} selected={} auto_adapt={} requested_show={} actual_icon={:?} actual_show={}", TrayStore::new(&self.data_root).path().display(), candidate.selected(), candidate.auto_adapt, candidate.show, self.tray.registration.get().icon(), self.tray.registration.get().present()),
                    });
                }
            }
            Err(error) => {
                self.record_tray_error(&error);
                show_error(&localization::format(
                    "ui.tray_request_incomplete_actual_state_retained",
                    &[&error],
                ));
            }
        }
        self.update_tray_menu();
    }

    pub(super) fn record_tray_error(&self, error: &str) {
        if self.tray.error.borrow().as_deref() != Some(error) {
            self.record_event(Event {
                level: Level::Error,
                module: "tray",
                operation: "reconcile",
                result: "failed",
                windows_error: None,
                details: error,
            });
            self.tray.error.replace(Some(error.to_owned()));
        }
    }

    pub(super) fn reconcile_tray_choice(
        &self,
        hwnd: HWND,
        settings: TraySettings,
    ) -> Result<(), String> {
        let selected = settings.effective_icon(traffic_monitor_rs::tray::native::system_light());
        let visible = settings.effective_visible(self.recovery_access());
        if visible && self.tray.icons.is_none() {
            return Err(localization::text("ui.tray_icon_resources_are_unavailable_basic_monitoring_and_settings_remain_available").into());
        }
        let revision = self.shell_revision.get();
        let mut registration = self.tray.registration.get();
        let was_registered = registration.present() && registration.version4();
        let result = registration.reconcile(selected, visible, |operation| {
            let mut data = self.tray_data(hwnd);
            let (action, name) = match operation {
                TrayOperation::Add(index) => {
                    data.hIcon = self
                        .tray
                        .icons
                        .as_ref()
                        .and_then(|icons| icons.get(index))
                        .ok_or_else(|| "Tray icon resource unavailable".to_owned())?;
                    (NIM_ADD, "NIM_ADD")
                }
                TrayOperation::Modify(index) => {
                    data.hIcon = self
                        .tray
                        .icons
                        .as_ref()
                        .and_then(|icons| icons.get(index))
                        .ok_or_else(|| "Tray icon resource unavailable".to_owned())?;
                    (NIM_MODIFY, "NIM_MODIFY")
                }
                TrayOperation::Delete => (NIM_DELETE, "NIM_DELETE"),
                TrayOperation::SetVersion => {
                    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                    (NIM_SETVERSION, "NIM_SETVERSION")
                }
            };
            // SAFETY: this initialized notification references our live owner and owned icon; the
            // buffers and resources outlive Shell's synchronous request. ID is stable across retries.
            if unsafe { Shell_NotifyIconW(action, &raw const data) }.as_bool() {
                Ok(())
            } else {
                Err(format!("Shell_NotifyIconW({name}) returned false"))
            }
        });
        // A nested reconstruction notification invalidates any observation from the previous Shell.
        if revision == self.shell_revision.get() {
            self.tray.registration.set(registration);
        } else {
            return Err("Shell reconstruction interrupted the tray request".into());
        }
        if result.is_ok() && !was_registered && registration.present() && registration.version4() {
            self.record_event(Event {
                level: Level::Info,
                module: "desktop",
                operation: if revision != 0 || self.tray.error.borrow().is_some() {
                    "tray_recovery"
                } else {
                    "tray_register"
                },
                result: "ok",
                windows_error: None,
                details: &format!(
                    "notification registration and version negotiation completed; actual_icon={:?}",
                    registration.icon()
                ),
            });
        }
        result
    }

    pub(super) fn reconcile_tray(&self, hwnd: HWND) {
        match self.reconcile_tray_choice(hwnd, self.tray.settings.get()) {
            Ok(()) => {
                if self.tray.error.borrow_mut().take().is_some() {
                    self.record_event(Event {
                        level: Level::Info,
                        module: "tray",
                        operation: "reconcile",
                        result: "recovered",
                        windows_error: None,
                        details: "notification icon state reconciled",
                    });
                }
            }
            Err(error) => {
                self.record_tray_error(&error);
                if !self.tray.registration.get().present()
                    && !self.recovery_access().taskbar_operable
                    && !self.recovery_access().floating_operable
                {
                    restore(hwnd);
                }
            }
        }
    }

    pub(super) fn reload_notifications(&self) -> std::io::Result<()> {
        self.notifications.borrow_mut().apply_settings(
            traffic_monitor_rs::notifications::NotificationSettings::load(&self.data_root)?,
        )
    }
    pub(super) fn refresh_notifications(&self, hwnd: HWND) {
        let date = LocalDate::now();
        let notifications = self.notifications.borrow_mut().evaluate(
            date,
            self.today_bytes(date),
            self.sampling.memory.get(),
        );
        for notification in notifications {
            self.deliver_notification(hwnd, &notification);
        }
    }
    pub(super) fn deliver_notification(&self, hwnd: HWND, notification: &Notification) {
        let result = if self.tray.registration.get().present() {
            traffic_monitor_rs::notifications::submit_to_tray(hwnd, TRAY_ID, notification)
        } else {
            Err(std::io::Error::other("tray icon unavailable"))
        };
        self.record_event(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Warning
            },
            module: "notifications",
            operation: "tray_notification",
            result: if result.is_ok() {
                "submitted"
            } else {
                "failed"
            },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &format!(
                "{}; {}; {:?}; Windows controls display/suppression",
                notification.title, notification.message, result
            ),
        });
    }

    pub(super) fn refresh_tray_tooltip(&self, hwnd: HWND) {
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

    pub(super) fn tray_data(&self, hwnd: HWND) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>())
                .expect("notify icon structure fits DWORD"),
            hWnd: hwnd,
            uID: TRAY_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TRAY_MESSAGE,
            hIcon: self
                .tray
                .registration
                .get()
                .icon()
                .and_then(|index| self.tray.icons.as_ref().and_then(|icons| icons.get(index)))
                .unwrap_or(self.icon),
            ..Default::default()
        };
        let tip = wide(&format!(
            "TrafficMonitor Rust\n{}\n{}\n{}",
            self.sampling.snapshot.borrow().as_ref().map_or_else(
                || localization::text("ui.network_sampling").into(),
                BaseSnapshot::network_text
            ),
            self.sampling.snapshot.borrow().as_ref().map_or_else(
                || localization::text("ui.cpu_sampling").into(),
                BaseSnapshot::cpu_text
            ),
            self.sampling.memory.get().display_text(),
        ));
        for (destination, source) in data.szTip.iter_mut().take(127).zip(tip) {
            *destination = source;
        }
        data
    }

    pub(super) fn remove_tray(&self, hwnd: HWND) {
        if self.tray.registration.get().present() {
            let data = self.tray_data(hwnd);
            // SAFETY: only the notification icon registered for this window/ID is removed.
            if unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const data) }.as_bool() {
                self.tray.registration.set(TrayRegistration::default());
            } else {
                self.record_tray_error(
                    "Shell_NotifyIconW(NIM_DELETE) returned false during shutdown",
                );
            }
        }
    }
}
