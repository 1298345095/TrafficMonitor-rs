//! Coordinates confirmed imports, completion reports and desktop preference changes.

use super::state::WindowState;
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    localization,
    login::{LoginSettings, LoginStartup},
    process_ranking::ProcessRankingSettings,
    taskbar_appearance::AppearanceStore,
    tray::TrayStore,
};
use windows::Win32::Foundation::HWND;

impl WindowState {
    pub(super) fn record_process_history_events(&self) {
        let handle = self.process.monitor.handle();
        if let Some(result) = handle.take_history_import_result() {
            self.complete_modern_process_import(&result);
            if let Some(window) = self.windows.process_import.borrow().as_ref() {
                let summary = result.as_ref().map_or_else(
                    |error| localization::format("ui.history_import_failed", &[error]),
                    Clone::clone,
                );
                window.append_result(&summary);
                window.finish_operation();
            }
            self.record_event(Event {
                level: if result.is_ok() {
                    Level::Info
                } else {
                    Level::Error
                },
                module: "process_import",
                operation: "history_import",
                result: if result.is_ok() { "saved" } else { "failed" },
                windows_error: None,
                details: result.as_ref().map_or_else(
                    String::as_str,
                    |_| "Confirmed process history snapshot saved; native observations retained",
                ),
            });
        }
        for diagnostic in handle.history_diagnostics() {
            self.record_event(Event {
                level: if diagnostic.result == "failed" {
                    Level::Error
                } else {
                    Level::Info
                },
                module: "process_history",
                operation: diagnostic.operation,
                result: diagnostic.result,
                windows_error: diagnostic.windows_error,
                details: &diagnostic.message,
            });
        }
    }

    pub(super) fn import_process_data(&self, _hwnd: HWND) {
        let owner = self.windows.process_import.borrow();
        let Some(window) = owner.as_ref() else {
            return;
        };
        let dpi = self
            .windows
            .process_details
            .borrow()
            .as_ref()
            .map_or(96, |window| window.dpi());
        if let Err(error) = window.begin_preview(&self.data_root, dpi) {
            window.set_result(&error.to_string());
            self.record_event(Event {
                level: Level::Error,
                module: "process_import",
                operation: "preview_or_apply",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
        }
    }

    pub(super) fn poll_process_import(&self, hwnd: HWND) {
        use traffic_monitor_rs::process_import::ImportReply;
        if self.ending.get() {
            return;
        }
        let owner = self.windows.process_import.borrow();
        let Some(window) = owner.as_ref() else {
            return;
        };
        let result = (|| -> std::io::Result<()> {
            match window.poll()? {
                Some(ImportReply::Prepared(prepared)) => {
                    let errors = [
                        prepared.import.settings.as_ref().err(),
                        prepared.import.history.as_ref().err(),
                    ]
                    .into_iter()
                    .flatten()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                    if !errors.is_empty() {
                        self.record_event(Event {
                            level: Level::Warning,
                            module: "process_import",
                            operation: "prepare",
                            result: "source_errors",
                            windows_error: None,
                            details: &errors.join("; "),
                        });
                    }
                    window.confirm_prepared(*prepared)?;
                }
                Some(ImportReply::Committed(result)) => {
                    self.process.monitor.handle().reload_refresh_settings();
                    let mut summary = result.summary;
                    if let Some(settings) = result.ranking {
                        self.process.ranking_preferences.replace(settings);
                        if let Err(error) = self.apply_process_theme() {
                            summary.push('\n');
                            summary.push_str(&error);
                        }
                    }
                    if let Some(settings) = result.details {
                        if let Some(details) = self.windows.process_details.borrow().as_ref() {
                            if let Err(error) = details.apply_settings(&settings) {
                                summary.push_str(&localization::format(
                                    "ui.details_runtime_apply_failed",
                                    &[&error.to_string()],
                                ));
                            }
                        }
                    }
                    self.refresh_memory(hwnd);
                    self.reconcile_taskbar(hwnd);
                    match result.history {
                        Ok(history) => {
                            self.process.monitor.handle().import_history(history);
                            summary.push_str(localization::text(
                                "ui.history_queued_for_independent_persistence_result_follows",
                            ));
                        }
                        Err(error) => {
                            window.finish_operation();
                            summary.push_str(&localization::format(
                                "ui.history_not_imported",
                                &[&error.to_string()],
                            ));
                        }
                    }
                    window.set_result(&summary);
                    self.record_event(Event{level:Level::Info,module:"process_import",operation:"confirmed_import",result:"settings_processed",windows_error:None,details:"Confirmed settings worker returned per-file outcomes; history result follows independently"});
                }
                Some(ImportReply::Failed(error)) => {
                    window.set_result(&error);
                    self.record_event(Event {
                        level: Level::Error,
                        module: "process_import",
                        operation: "prepare",
                        result: "failed",
                        windows_error: None,
                        details: &error,
                    });
                }
                None => {}
            }
            Ok(())
        })();
        if let Err(error) = result {
            window.set_result(&error.to_string());
            self.record_event(Event {
                level: Level::Error,
                module: "process_import",
                operation: "worker_prepare_or_apply",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one confirmed import applies concrete feature groups and reports their combined runtime result"
    )]
    pub(super) fn import_host_settings(&self, hwnd: HWND) {
        let import_window = self.windows.host_settings_import.borrow();
        let Some(window) = import_window.as_ref() else {
            return;
        };
        let result = (|| -> std::io::Result<Option<traffic_monitor_rs::host_settings::SettingsImportResult>> {
            let Some((import, policy)) = window.confirmed_snapshot(&self.preferences.host_settings_store)?
            else {
                return Ok(None);
            };
            self.commit_host_import(hwnd, &import, policy).map(Some)
        })();
        match result {
            Ok(Some(imported)) => {
                window.set_result(&imported.summary);
                self.record_event(Event {
                    level: if imported.has_failures {
                        Level::Warning
                    } else {
                        Level::Info
                    },
                    module: "host_settings",
                    operation: "import",
                    result: if imported.has_failures {
                        "partial_failure"
                    } else {
                        "completed"
                    },
                    windows_error: imported.windows_error,
                    details: &imported.summary,
                });
            }
            Ok(None) => window.set_result(localization::text(
                "ui.cancelled_this_configuration_snapshot_was_not_committed",
            )),
            Err(error) => {
                let message = localization::format(
                    "ui.configuration_import_failed_the_original_files_stay_unchanged",
                    &[&error.to_string()],
                );
                window.set_result(&message);
                self.record_event(Event {
                    level: Level::Error,
                    module: "host_settings",
                    operation: "import",
                    result: "failed",
                    windows_error: traffic_monitor_rs::host_settings::windows_error(&error),
                    details: &message,
                });
            }
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one confirmed transaction applies the imported feature groups and preserves their outcomes"
    )]
    pub(super) fn commit_host_import(
        &self,
        hwnd: HWND,
        import: &traffic_monitor_rs::host_settings::HostSettingsImport,
        policy: traffic_monitor_rs::host_settings::ReimportPolicy,
    ) -> std::io::Result<traffic_monitor_rs::host_settings::SettingsImportResult> {
        let executable = std::env::current_exe()?;
        let mut imported = self
            .preferences
            .host_settings_store
            .commit_with_login_registration(
                import,
                policy,
                &LoginStartup::default(),
                &executable,
            )?;
        if imported.tray_applied {
            self.tray
                .settings
                .set(TrayStore::new(&self.data_root).load()?);
            if let Err(error) = self.reconcile_tray_choice(hwnd, self.tray.settings.get()) {
                imported.has_failures = true;
                self.record_tray_error(&error);
                imported.summary.push_str(&localization::format(
                    "ui.tray_choice_saved_but_the_current_shell_request_is_incomplete",
                    &[&error],
                ));
            }
        }
        if self
            .preferences
            .host_settings_store
            .promote_retained_skin_themes()?
        {
            self.preferences
                .skin_theme
                .replace(self.preferences.skin_theme_store.load()?);
            self.skin_theme_changed();
            imported.summary.push_str(localization::text(
                "ui.theme_skin_choices_were_saved_independently_see_skin_settings_for_the_loading_result",
            ));
        }
        if imported.appearance_applied {
            self.preferences
                .taskbar_appearance
                .replace(AppearanceStore::new(&self.data_root).load()?);
            if let Some(window) = self.windows.appearance.borrow().as_ref() {
                window.set_settings();
            }
        }
        if imported.ranking_options_applied {
            self.process
                .ranking_preferences
                .replace(ProcessRankingSettings::load(&self.data_root)?);
            self.refresh_memory(hwnd);
            self.reconcile_taskbar(hwnd);
        }
        if imported.login_applied {
            let settings = LoginSettings::load(&self.data_root)?;
            self.preferences.login.set(settings);
            if let Some(window) = self.windows.login.borrow().as_ref() {
                window.set_settings(settings);
                let actual = LoginStartup::default()
                    .status(settings, &executable)
                    .map_or_else(
                        |error| {
                            localization::format(
                                "ui.could_not_read_actual_registration_status",
                                &[&error.to_string()],
                            )
                        },
                        |status| status.description().to_owned(),
                    );
                window.status(&localization::format(
                    "ui.imported_sign_in_choice_applied",
                    &[&actual],
                ));
            }
        }
        if imported.skins_applied {
            match self
                .preferences
                .skin_store
                .load()
                .map_err(|e| e.to_string())
                .and_then(|settings| self.apply_skin(settings, false))
            {
                Ok(()) => {}
                Err(error) => {
                    imported.has_failures = true;
                    imported.summary.push_str(&localization::format(
                        "ui.skin_settings_saved_resources_not_applied_choose_an_existing_resource_directory_in_skin",
                        &[&error],
                    ));
                }
            }
        }
        if imported.floating_applied {
            match self.preferences.floating_store.load() {
                Ok(settings) => {
                    if let Some(view) = self.floating.window.borrow().as_ref() {
                        if let Err(error) = view.apply(settings) {
                            imported.has_failures = true;
                            imported.windows_error =
                                imported.windows_error.or(Some(error.code().0));
                            imported.summary.push_str(&localization::format(
                                "ui.floating_settings_saved_but_could_not_apply_them_to_the_current_window",
                                &[&error.to_string()],
                            ));
                        } else {
                            self.floating.activation_pending.set(false);
                        }
                    }
                    if let Err(error) = self.apply_floating_taskbar_visibility(hwnd) {
                        imported.has_failures = true;
                        imported.summary.push_str(&localization::format(
                            "ui.floating_settings_saved_but_taskbar_visibility_was_not_fully_applied",
                            &[&error],
                        ));
                    }
                }
                Err(error) => {
                    imported.has_failures = true;
                    imported.windows_error =
                        imported.windows_error.or_else(|| error.raw_os_error());
                    imported.summary.push_str(&localization::format(
                        "ui.floating_settings_saved_but_could_not_read_them_now",
                        &[&error.to_string()],
                    ));
                }
            }
        }
        if let Some(settings) = imported.display.take() {
            if let Err(error) = self
                .sampling
                .worker
                .set_refresh_interval(settings.refresh_interval())
            {
                imported.has_failures = true;
                imported.summary.push_str(&localization::format(
                    "ui.display_settings_saved_but_the_sampling_interval_was_not_applied",
                    &[&error],
                ));
            }
            self.sampling
                .worker
                .set_cpu_usage_method(settings.cpu_usage_method());
            self.sampling
                .worker
                .select_disk(settings.disk_device().map(str::to_owned));
            self.preferences.display.replace(settings.clone());
            if let Some(controls) = self.windows.settings.borrow().as_ref() {
                controls.set_settings(&settings);
                controls.status(localization::text(
                    "ui.imported_display_settings_applied_and_saved",
                ));
            }
            self.refresh_memory(hwnd);
            self.reconcile_taskbar(hwnd);
        }
        if imported.notifications_applied {
            if let Some(notifications) = self.windows.notifications.borrow().as_ref() {
                if let Err(error) = notifications.reload() {
                    imported.has_failures = true;
                    imported.windows_error =
                        imported.windows_error.or_else(|| error.raw_os_error());
                    imported.summary.push_str(&localization::format(
                        "ui.alert_settings_saved_but_could_not_read_them_now",
                        &[&error.to_string()],
                    ));
                }
            }
        }
        if imported.updates_applied {
            if let Some(help) = self.windows.help.borrow().as_ref() {
                if let Err(error) = help.reload() {
                    imported.has_failures = true;
                    imported.windows_error =
                        imported.windows_error.or_else(|| error.raw_os_error());
                    imported.summary.push_str(&localization::format(
                        "ui.update_settings_saved_but_could_not_read_them_now",
                        &[&error.to_string()],
                    ));
                }
            }
        }
        Ok(imported)
    }
}
