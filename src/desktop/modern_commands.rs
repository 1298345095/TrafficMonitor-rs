use super::{
    modern_ui,
    native::wide,
    state::WindowState,
    ui_protocol::{Command, Reply},
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    display_settings::DisplaySettings,
    host_shortcuts::ShortcutStore,
    localization::{self, LanguageSettings, LanguageStore},
    login::LoginStartup,
    process_import::{ImportReply, ProcessImportWorker},
    taskbar_appearance::{AppearanceStore, ThemeState},
};
use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::SW_SHOWNORMAL},
    core::PCWSTR,
};

// Applies typed feature commands on the existing desktop owner.

pub(super) struct ProcessJob {
    worker: ProcessImportWorker,
    reply: Reply,
    summary: String,
    awaiting_history: bool,
}
impl WindowState {
    pub(super) fn modern_ui_failed(&self, hwnd: HWND, error: &str) {
        self.record_event(Event {
            level: Level::Error,
            module: "winui",
            operation: "startup",
            result: "failed",
            windows_error: None,
            details: error,
        });
        let ranking = self.windows.process_ranking.borrow().clone();
        if let Some(ranking) = ranking {
            ranking.set_hover_card(None);
        }
        self.modern.ui.borrow_mut().take();
        // SAFETY: preserve a usable settings entry if WinUI cannot initialize.
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        super::show_error(&localization::format("ui.winui_start_failed", &[error]));
    }

    pub(super) fn modern_hover_action(&self, action: modern_ui::HoverAction) {
        let ranking = self.windows.process_ranking.borrow().clone();
        if let Some(ranking) = ranking {
            match action {
                modern_ui::HoverAction::Pin(pinned) => ranking.set_pinned(pinned),
                modern_ui::HoverAction::Close | modern_ui::HoverAction::Details => {
                    ranking.dismiss();
                }
            }
        }
        if matches!(action, modern_ui::HoverAction::Details) {
            if let Some(ui) = self.modern.ui.borrow().as_ref() {
                ui.open(modern_ui::dialogs::Feature::Details);
            }
        }
    }

    pub(super) fn commit_modern_settings(
        &self,
        hwnd: HWND,
        candidate: DisplaySettings,
        gpu_session: Option<String>,
        language: Option<LanguageSettings>,
        silent_startup: Option<bool>,
    ) -> Result<modern_ui::SavedSettings, String> {
        let display_changed = candidate != *self.preferences.display.borrow()
            || gpu_session != self.sampling.worker.gpu_current_luid();
        if display_changed {
            self.commit_display_settings(hwnd, candidate.clone(), gpu_session.clone())?;
        }
        if let Some(choice) = &language {
            LanguageStore::new(&self.data_root)
                .save(choice)
                .map_err(|error| {
                    if display_changed {
                        localization::format(
                            "ui.display_settings_saved_but_language_not_saved",
                            &[&error.to_string()],
                        )
                    } else {
                        error.to_string()
                    }
                })?;
        }
        if let Some(enabled) = silent_startup {
            let settings = traffic_monitor_rs::login::LoginSettings::save_silent_startup(
                &self.data_root,
                enabled,
            )
            .map_err(|error| {
                localization::format(
                    if display_changed || language.is_some() {
                        "ui.silent_startup_save_failed"
                    } else {
                        "ui.silent_startup_only_save_failed"
                    },
                    &[&error.to_string()],
                )
            })?;
            self.preferences.login.set(settings);
        }
        Ok((candidate, gpu_session, language, silent_startup))
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the controller dispatches concrete domain commands without UI control access"
    )]
    pub(super) fn modern_dialog_command(&self, hwnd: HWND, command: Command, reply: Reply) {
        if self.modern.exit_after_import.get() {
            let _ = reply.send(Err(
                localization::text("ui.the_application_is_exiting").into()
            ));
            return;
        }
        let command = match command {
            Command::HistoryImport(import) => {
                if self.modern.history_import.borrow().is_some() {
                    let _ = reply.send(Err(localization::text(
                        "ui.the_previous_import_is_still_in_progress",
                    )
                    .into()));
                } else {
                    self.modern.history_import.replace(Some(reply));
                    self.sampling.worker.import_history(import);
                }
                return;
            }
            Command::ProcessImport(worker, prepared) => {
                if self.modern.process_import.borrow().is_some() {
                    let _ = reply.send(Err(localization::text(
                        "ui.the_previous_import_is_still_in_progress",
                    )
                    .into()));
                    return;
                }
                if let Err(error) = worker.confirm(prepared) {
                    let _ = reply.send(Err(error.to_string()));
                    return;
                }
                self.modern.process_import.replace(Some(ProcessJob {
                    worker,
                    reply,
                    summary: String::new(),
                    awaiting_history: false,
                }));
                return;
            }
            command => command,
        };
        let result: Result<String, String> = (|| {
            match command {
                Command::HistoryImport(_) | Command::ProcessImport(_, _) => {
                    unreachable!("deferred imports handled above")
                }
                Command::HostImport(import, policy) => {
                    let result = self
                        .commit_host_import(hwnd, &import, policy)
                        .map_err(|e| e.to_string())?;
                    return if result.has_failures {
                        Err(result.summary)
                    } else {
                        Ok(result.summary)
                    };
                }
                Command::DetailsSettings(settings) => {
                    settings.save(&self.data_root).map_err(|e| e.to_string())?;
                    self.modern.details_settings.replace(Some(settings));
                }
                Command::Skin(settings, theme) => {
                    settings.validate().map_err(|error| error.to_string())?;
                    self.preferences
                        .skin_theme_store
                        .save(&theme)
                        .map_err(|e| e.to_string())?;
                    self.preferences.skin_theme.replace(theme);
                    self.apply_skin(settings, true)?;
                }
                Command::Appearance(mut appearance) => {
                    if appearance.auto_save_preset {
                        let index = if appearance.follow_system {
                            if ThemeState::read().light {
                                appearance.light_preset
                            } else {
                                appearance.dark_preset
                            }
                        } else {
                            appearance.selected_preset
                        };
                        appearance.presets[usize::from(index)] = appearance.colors.clone();
                    }
                    AppearanceStore::new(&self.data_root)
                        .save(&appearance)
                        .map_err(|e| e.to_string())?;
                    self.record_event(Event {
                        level: Level::Info,
                        module: "taskbar_appearance",
                        operation: "apply",
                        result: "saved",
                        windows_error: None,
                        details: &format!("preset={} follow_system={} background=0x{:06X} transparent={} first_label=0x{:06X} first_value=0x{:06X}",
                            appearance.selected_preset + 1, appearance.follow_system,
                            appearance.colors.background, appearance.colors.is_background_transparent(),
                            appearance.colors.items[0][0], appearance.colors.items[0][1]),
                    });
                    self.preferences.taskbar_appearance.replace(*appearance);
                    self.refresh_memory(hwnd);
                    self.reconcile_taskbar(hwnd);
                }
                Command::Geo(settings, update) => {
                    let mut owner = self.geolocation.updates.borrow_mut();
                    let manager = owner.as_mut().ok_or_else(|| {
                        localization::text("ui.the_database_updater_is_unavailable").to_string()
                    })?;
                    manager.save_settings(settings).map_err(|e| e.to_string())?;
                    if update {
                        manager.request_update(std::time::SystemTime::now());
                    }
                }
                Command::Update(settings) => {
                    settings.save(&self.data_root).map_err(|e| e.to_string())?;
                    if let Some(window) = self.windows.help.borrow().as_ref() {
                        window.reload().map_err(|e| e.to_string())?;
                    }
                }
                Command::ServiceLogs => {
                    let location = traffic_monitor_rs::service::ServiceLocation::resolve()
                        .map_err(|e| e.to_string())?;
                    let path = wide(&location.diagnostics.join("logs").to_string_lossy());
                    // SAFETY: terminated owned path; the shell retains no borrowed arguments.
                    unsafe {
                        windows::Win32::UI::Shell::ShellExecuteW(
                            Some(hwnd),
                            windows::core::w!("open"),
                            PCWSTR(path.as_ptr()),
                            None,
                            None,
                            SW_SHOWNORMAL,
                        );
                    }
                }
                Command::HistoryView(settings) => settings
                    .save(&self.data_root)
                    .map_err(|error| error.to_string())?,
                Command::Service(action) => {
                    self.process.monitor.handle().manage(action);
                    return Ok(localization::text(
                        "ui.service_operation_submitted_refer_to_the_service_status_for_the_result",
                    )
                    .into());
                }
                Command::RefreshService => {
                    self.process.monitor.handle().refresh();
                    return Ok(localization::text("ui.service_status_refresh_requested").into());
                }
                Command::ProcessRefresh(ms) => self
                    .process
                    .monitor
                    .handle()
                    .set_refresh_ms(ms)
                    .map_err(|error| error.to_string())?,
                Command::Login(candidate) => {
                    let candidate = traffic_monitor_rs::login::LoginSettings {
                        silent_startup: self.preferences.login.get().silent_startup,
                        ..candidate
                    };
                    if self.ending.get() {
                        return Err("程序正在退出。".into());
                    }
                    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
                    candidate
                        .apply(&self.data_root, &LoginStartup::default(), &executable)
                        .map_err(|error| error.to_string())?;
                    self.preferences.login.set(candidate);
                    self.process
                        .monitor
                        .handle()
                        .request_collection(candidate.process_monitoring_enabled);
                    if let Some(window) = self.windows.login.borrow().as_ref() {
                        window.set_settings(candidate);
                    }
                    let actual = LoginStartup::default()
                        .status(candidate, &executable)
                        .map_err(|error| error.to_string())?;
                    return Ok(format!(
                        "{} {}",
                        localization::text("ui.settings_applied_and_saved"),
                        actual.description()
                    ));
                }
                Command::Shortcut(host, choice) => ShortcutStore::new(&self.data_root)
                    .save(host, &choice)
                    .map_err(|error| error.to_string())?,
                Command::Notifications(settings) => {
                    settings
                        .save(&self.data_root)
                        .map_err(|error| error.to_string())?;
                    if let Some(window) = self.windows.notifications.borrow().as_ref() {
                        window.reload().map_err(|error| error.to_string())?;
                    }
                }
                Command::Ranking(settings) => {
                    settings
                        .save(&self.data_root)
                        .map_err(|error| error.to_string())?;
                    *self.process.ranking_preferences.borrow_mut() = settings;
                    self.apply_process_theme()?;
                    self.refresh_memory(hwnd);
                    self.reconcile_taskbar(hwnd);
                }
                Command::HoverEnabled(target, enabled) => {
                    use traffic_monitor_rs::ranking_interactions::RankingTarget;
                    let mut settings = self.process.ranking_preferences.borrow().clone();
                    match target {
                        RankingTarget::Floating => settings.floating_tooltip_enabled = enabled,
                        RankingTarget::Taskbar => settings.taskbar_tooltip_enabled = enabled,
                    }
                    settings
                        .save(&self.data_root)
                        .map_err(|error| error.to_string())?;
                    self.process.ranking_preferences.replace(settings);
                    if let Some(ranking) = self.windows.process_ranking.borrow().as_ref() {
                        ranking.dismiss();
                    }
                }
            }
            Ok(localization::text("ui.settings_applied_and_saved").into())
        })();
        self.record_event(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Error
            },
            module: "settings",
            operation: "winui_feature_command",
            result: if result.is_ok() {
                "completed"
            } else {
                "failed"
            },
            windows_error: None,
            details: result
                .as_ref()
                .map_or_else(std::string::String::as_str, |message| message.as_str()),
        });
        let _ = reply.send(result);
    }

    pub(super) fn poll_modern_import(&self, hwnd: HWND) {
        let result = {
            let owner = self.modern.process_import.borrow();
            let Some(job) = owner.as_ref() else {
                return;
            };
            if job.awaiting_history {
                return;
            }
            job.worker.poll()
        };
        match result {
            Ok(Some(ImportReply::Committed(result))) => {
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
                    self.modern.details_settings.replace(Some(settings.clone()));
                    if let Some(window) = self.windows.process_details.borrow().as_ref() {
                        if let Err(error) = window.apply_settings(&settings) {
                            summary.push('\n');
                            summary.push_str(&error.to_string());
                        }
                    }
                }
                self.refresh_memory(hwnd);
                self.reconcile_taskbar(hwnd);
                match result.history {
                    Ok(history) => {
                        if let Some(job) = self.modern.process_import.borrow_mut().as_mut() {
                            job.summary = summary;
                            job.awaiting_history = true;
                        }
                        self.process.monitor.handle().import_history(history);
                    }
                    Err(error) => {
                        summary.push('\n');
                        summary.push_str(&error.to_string());
                        if let Some(job) = self.modern.process_import.borrow_mut().take() {
                            let _ = job.reply.send(Err(summary));
                        }
                    }
                }
            }
            Ok(Some(ImportReply::Failed(error))) => {
                if let Some(job) = self.modern.process_import.borrow_mut().take() {
                    let _ = job.reply.send(Err(error));
                }
            }
            Err(error) => {
                if let Some(job) = self.modern.process_import.borrow_mut().take() {
                    let _ = job.reply.send(Err(error.to_string()));
                }
            }
            Ok(None | Some(ImportReply::Prepared(_))) => {}
        }
    }
    pub(super) fn complete_modern_process_import(&self, result: &Result<String, String>) {
        if !self
            .modern
            .process_import
            .borrow()
            .as_ref()
            .is_some_and(|job| job.awaiting_history)
        {
            return;
        }
        if let Some(job) = self.modern.process_import.borrow_mut().take() {
            let result = result
                .as_ref()
                .map(|value| format!("{}\n{value}", job.summary))
                .map_err(|error| format!("{}\n{error}", job.summary));
            let _ = job.reply.send(result);
        }
    }

    pub(super) fn defer_import_exit(&self) -> bool {
        if self.modern.history_import.borrow().is_none()
            && self.modern.process_import.borrow().is_none()
        {
            return false;
        }
        if !self.modern.exit_after_import.replace(true) {
            // Release the lease promptly, keeping the history queue open for the confirmed import.
            self.process.monitor.handle().request_collection(false);
            self.record_event(Event {
                level: Level::Info,
                module: "settings",
                operation: "exit_after_import",
                result: "waiting",
                windows_error: None,
                details: "Finish the confirmed import before closing its history admission queue",
            });
        }
        true
    }
    pub(super) fn finish_deferred_import_exit(&self, hwnd: HWND) {
        if self.modern.exit_after_import.get()
            && self.modern.history_import.borrow().is_none()
            && self.modern.process_import.borrow().is_none()
        {
            self.modern.exit_after_import.set(false);
            // SAFETY: the controller is live and the queued exit command contains only an integer.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(hwnd),
                    windows::Win32::UI::WindowsAndMessaging::WM_COMMAND,
                    windows::Win32::Foundation::WPARAM(usize::from(super::EXIT_COMMAND)),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
    }
}
