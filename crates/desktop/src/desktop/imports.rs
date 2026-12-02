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
            self.refresh_memory(hwnd);
            self.reconcile_taskbar(hwnd);
        }
        if imported.notifications_applied
            && let Err(error) = self.reload_notifications()
        {
            imported.has_failures = true;
            imported.windows_error = imported.windows_error.or_else(|| error.raw_os_error());
            imported.summary.push_str(&error.to_string());
        }
        if imported.updates_applied {
            self.updates.borrow_mut().take();
        }
        Ok(imported)
    }
}
