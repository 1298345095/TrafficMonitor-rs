//! Projects process monitoring into desktop views and manages the desktop collection preference.

use super::{native::show_error, state::WindowState};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    localization,
    login::LoginSettings,
    process_monitor::CollectionStopReason,
};

impl WindowState {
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

    pub(super) fn record_service_events(&self) {
        for update in self.process.monitor.events() {
            self.record_event(Event {
                level: if update.windows_error.is_some() {
                    Level::Error
                } else {
                    Level::Info
                },
                module: "service",
                operation: update.operation,
                result: if update.windows_error.is_some() {
                    "failed"
                } else {
                    "observed"
                },
                windows_error: update.windows_error,
                details: &update.text,
            });
        }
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
        } else if let Err(ref error) = result {
            if !enabled {
                self.preferences.login.set(candidate);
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

    pub(super) fn refresh_geo_updates(&self) {
        if self.ending.get() {
            return;
        }
        let snapshot = {
            let mut owner = self.geolocation.updates.borrow_mut();
            owner.as_mut().map(|manager| {
                manager.poll();
                manager.tick(std::time::SystemTime::now());
                manager.status().clone()
            })
        };
        if let Some(status) = snapshot {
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
    }
}
