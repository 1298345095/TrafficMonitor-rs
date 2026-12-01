//! Projects process monitoring into desktop views and manages the desktop collection preference.

use super::{modern_ui, native::show_error, state::WindowState};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    localization,
    login::{LoginSettings, LoginStartup},
    process_monitor::{CollectionStopReason, Direction},
};

impl WindowState {
    pub(super) fn apply_process_theme(&self) -> Result<(), String> {
        let mode = self.process.ranking_preferences.borrow().color_mode;
        // Retain the owners, then release RefCell guards before native color/theme
        // messages can synchronously reenter desktop dispatch (including dialog navigation).
        let details = self.windows.process_details.borrow().clone();
        let ranking = self.windows.process_ranking.borrow().clone();
        let mut errors = Vec::new();
        if let Some(window) = details.as_ref() {
            if let Err(error) = window.apply_color_mode(mode) {
                errors.push(localization::format(
                    "ui.could_not_apply_the_details_theme",
                    &[&error.to_string()],
                ));
            }
        }
        if let Some(window) = ranking.as_ref() {
            if let Err(error) = window.apply_theme() {
                errors.push(localization::format(
                    "ui.could_not_apply_the_ranking_theme",
                    &[&error.to_string()],
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\r\n"))
        }
    }

    pub(super) fn refresh_process_ranking(&self) {
        let view = self.process.monitor.handle().snapshot();
        if self.process.ranking_revision.replace(view.revision) != view.revision {
            self.process.ranking.replace((*view.ranking).clone());
        }
        if let Some(window) = self.windows.process_ranking.borrow().as_ref() {
            window.refresh(self.preferences.display.borrow().network_unit(), &view.text);
        }
    }

    pub(super) fn open_process_ranking(&self, direction: Option<Direction>) {
        if let Some(ui) = self.modern.ui.borrow().as_ref() {
            ui.open(modern_ui::dialogs::Feature::Ranking);
            return;
        }
        self.refresh_process_ranking();
        if let Some(window) = self.windows.process_ranking.borrow().as_ref() {
            if let Some(direction) = direction {
                window.show_direction(direction);
            } else {
                window.show();
            }
        }
        self.record_event(Event {
            level: Level::Info,
            module: "process_ranking",
            operation: "open",
            result: "ok",
            windows_error: None,
            details: &format!(
                "direction={direction:?}; shared process snapshot; no collection/lease change"
            ),
        });
    }

    pub(super) fn stop_collection(&self, reason: CollectionStopReason) {
        if self.ending.replace(true) {
            return;
        }
        self.process.monitor.handle().shutdown(reason);
        if let Some(manager) = self.geolocation.updates.borrow_mut().as_mut() {
            manager.shutdown();
        }
        self.sampling.worker.request_stop();
        self.record_event(Event {level:Level::Info,module:"process_monitor",operation:match reason {CollectionStopReason::UserExit=>"user_exit",CollectionStopReason::SessionEnding=>"session_ending"},result:"stop_requested",windows_error:None,details:"desktop lifecycle ending; collection request released; automatic recovery disabled"});
    }

    pub(super) fn apply_login_settings(&self) {
        if self.ending.get() {
            return;
        }
        let window = self.windows.login.borrow();
        let Some(window) = window.as_ref() else {
            return;
        };
        let candidate = LoginSettings {
            silent_startup: self.preferences.login.get().silent_startup,
            ..window.read()
        };
        let result = std::env::current_exe().and_then(|executable| {
            candidate.apply(&self.data_root, &LoginStartup::default(), &executable)
        });
        match result {
            Ok(()) => {
                self.preferences.login.set(candidate);
                self.process
                    .monitor
                    .handle()
                    .request_collection(candidate.process_monitoring_enabled);
                let actual = std::env::current_exe()
                    .and_then(|executable| LoginStartup::default().status(candidate, &executable))
                    .map_or_else(
                        |error| {
                            localization::format(
                                "ui.could_not_confirm_the_actual_sign_in_registration_status",
                                &[&error.to_string()],
                            )
                        },
                        |status| status.description().to_owned(),
                    );
                window.status(&localization::format("ui.saved_see_the_service_panel_for_process_monitoring_service_status_and_failures_installat", &[&actual]));
            }
            Err(ref error) => {
                window.status(&localization::format(
                    "ui.save_failed_the_original_file_is_retained_and_the_collection_choice_was_not_changed",
                    &[&error.to_string()],
                ));
            }
        }
        self.record_event(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Error
            },
            module: "login",
            operation: "apply_settings",
            result: if result.is_ok() { "saved" } else { "failed" },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &result.as_ref().map_or_else(ToString::to_string, |()| {
                format!(
                    "startup={} collection={}",
                    candidate.login_startup_enabled, candidate.process_monitoring_enabled
                )
            }),
        });
    }

    pub(super) fn set_collection_preference(&self, enabled: bool) {
        if self.ending.get() {
            return;
        }
        let candidate = LoginSettings {
            process_monitoring_enabled: enabled,
            ..self.preferences.login.get()
        };
        // A user's stop must release the live request even when preferences cannot be saved.
        if !enabled {
            self.process.monitor.handle().request_collection(false);
        }
        let result = candidate.save(&self.data_root);
        if result.is_ok() {
            self.preferences.login.set(candidate);
            if enabled {
                self.process.monitor.handle().request_collection(true);
            }
            if let Some(window) = self.windows.login.borrow().as_ref() {
                window.set_settings(candidate);
                window.status(localization::text(
                    "ui.process_monitoring_choice_saved_sign_in_registration_keeps_its_last_explicitly_applied_s",
                ));
            }
        } else if let Err(ref error) = result {
            if !enabled {
                self.preferences.login.set(candidate);
                if let Some(window) = self.windows.login.borrow().as_ref() {
                    window.set_settings(candidate);
                    window.status(&localization::format(
                        "ui.collection_stopped_but_the_disabled_choice_could_not_be_saved_the_original_choice_may_ap",
                        &[&error.to_string()],
                    ));
                }
            }
            show_error(&if enabled {
                localization::format(
                    "ui.could_not_save_the_process_monitoring_choice_collection_was_not_enabled",
                    &[&error.to_string()],
                )
            } else {
                localization::format(
                    "ui.collection_stopped_but_the_disabled_choice_could_not_be_saved_the_original_choice_may_ap",
                    &[&error.to_string()],
                )
            });
        }
        self.record_event(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Error
            },
            module: "login",
            operation: "collection_preference",
            result: if result.is_ok() { "saved" } else { "failed" },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &result
                .as_ref()
                .map_or_else(ToString::to_string, |()| format!("enabled={enabled}")),
        });
    }

    pub(super) fn refresh_process_details(&self, timed: bool) {
        let handle = self.process.monitor.handle();
        self.record_process_history_events();
        let view = handle.snapshot();
        let changed = self.process.details_revision.replace(view.revision) != view.revision;
        if changed {
            self.process
                .details
                .borrow_mut()
                .replace_activity(view.retained_activity());
        }
        if let Some(window) = self.windows.process_details.borrow().as_ref() {
            if !timed && changed {
                window.refresh();
            }
        }
    }

    pub(super) fn refresh_geo_updates(&self) {
        if self.ending.get() {
            return;
        }
        let snapshot = {
            let mut owner = self.geolocation.updates.borrow_mut();
            owner.as_mut().map(|manager| {
                let installed = manager.poll();
                manager.tick(std::time::SystemTime::now());
                (
                    installed,
                    manager.settings().enabled,
                    manager.status().clone(),
                )
            })
        };
        if let Some((installed, enabled, status)) = snapshot {
            if let Some(details) = self.windows.process_details.borrow().as_ref() {
                details.sync_geolocation(enabled, installed);
            }
            let previous = self.geolocation.last_status.borrow().clone();
            for (family, old) in [
                (&status.ipv4, previous.as_ref().map(|status| &status.ipv4)),
                (&status.ipv6, previous.as_ref().map(|status| &status.ipv6)),
            ] {
                if old == Some(family) {
                    continue;
                }
                if matches!(
                    family.phase,
                    traffic_monitor_rs::geolocation::update::UpdatePhase::Updated
                        | traffic_monitor_rs::geolocation::update::UpdatePhase::Failed
                ) {
                    let error = family.update_error.as_ref();
                    self.record_event(Event {
                        level: if error.is_some() {
                            Level::Warning
                        } else {
                            Level::Info
                        },
                        module: "geolocation-updates",
                        operation: error.map_or("install database", |error| error.operation),
                        result: if error.is_some() { "failed" } else { "updated" },
                        windows_error: error.and_then(|error| error.windows_error),
                        details: &format!(
                            "family={} available={} source={} {}",
                            family.family.name(),
                            family.available,
                            family.source.as_deref().unwrap_or("none"),
                            error.map_or_else(String::new, ToString::to_string)
                        ),
                    });
                }
            }
            self.geolocation.last_status.replace(Some(status));
        }
        let geo_window = self.windows.geolocation.borrow().clone();
        if let Some(window) = geo_window {
            window.refresh();
        }
    }
}
