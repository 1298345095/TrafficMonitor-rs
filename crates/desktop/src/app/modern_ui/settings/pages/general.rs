//! General settings page.
use super::super::super::widgets::{compact_toggle, row};
use super::super::{DesktopCommand, Feature, Message, SettingsWindow};
use traffic_monitor_rs::localization::text as tr;
use traffic_monitor_rs::monitor::CpuUsageMethod;
use windows_reactor::{
    ComboBox, HorizontalAlignment, InfoBar, InfoBarSeverity, NumberBox,
    NumberBoxSpinButtonPlacementMode, StackPanel, View, ViewContext,
};

impl SettingsWindow {
    #[allow(
        clippy::too_many_lines,
        reason = "one declarative page layout with real WinUI controls"
    )]
    pub(in super::super) fn general_page(&self, context: &ViewContext<Self>) -> View {
        let gpus = self.gpu_choices();
        let disks = self.disk_choices();
        let languages = self.draft.language_choices();
        StackPanel::new()
            .spacing(20.0)
            .children((
                Self::section(
                    "ui.sampling_and_devices",
                    vec![
                        row(
                            "ui.cpu_usage_method",
                            "ui.pdh_cpu_time_fallback",
                            ComboBox::new()
                                .automation_id("cpu-usage-method")
                                .automation_name(tr("ui.cpu_usage_method"))
                                .width(300.0)
                                .items_source(CpuUsageMethod::ALL.map(CpuUsageMethod::label))
                                .selected_index(
                                    CpuUsageMethod::ALL
                                        .iter()
                                        .position(|method| *method == self.draft.display.cpu_usage_method),
                                )
                                .on_selection_changed(context.callback(Message::CpuUsageMethod))
                                .into(),
                        ),
                        row(
                            "ui.interval",
                            "ui.250_3000_milliseconds",
                            NumberBox::new()
                                .automation_id("refresh-interval")
                                .width(180.0)
                                .minimum(250.0)
                                .maximum(3000.0)
                                .small_change(250.0)
                                .value(self.draft.display.refresh_ms)
                                .spin_button_placement_mode(
                                    NumberBoxSpinButtonPlacementMode::Inline,
                                )
                                .on_value_changed(context.callback(Message::Interval))
                                .into(),
                        ),
                        row(
                            "GPU",
                            "ui.monitor_all_gpus_or_a_specific_adapter",
                            ComboBox::new()
                                .width(300.0)
                                .items_source(gpus.iter().map(|choice| choice.label.as_str()))
                                .automation_id("gpu-device")
                                .selected_index(gpus.iter().position(|choice| {
                                    choice.key == self.draft.display.gpu
                                        && choice.session == self.draft.display.gpu_session
                                }))
                                .on_selection_changed(context.callback(Message::Gpu))
                                .into(),
                        ),
                        row(
                            "ui.disk_2",
                            "ui.monitor_all_physical_disks_or_a_specific_device",
                            ComboBox::new()
                                .width(300.0)
                                .items_source(disks.iter().map(|choice| choice.label.as_str()))
                                .automation_id("disk-device")
                                .selected_index(
                                    disks
                                        .iter()
                                        .position(|choice| choice.key == self.draft.display.disk),
                                )
                                .on_selection_changed(context.callback(Message::Disk))
                                .into(),
                        ),
                    ],
                ),
                Self::section(
                    "ui.application_preferences",
                    vec![
                        row(
                            "ui.silent_startup",
                            "ui.silent_startup_description",
                            compact_toggle()
                                .automation_id("silent-startup")
                                .automation_name(tr("ui.silent_startup"))
                                .is_on(self.draft.silent_startup)
                                .on_content(tr("ui.on"))
                                .off_content(tr("ui.off"))
                                .on_toggled(context.callback(Message::SilentStartup))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.startup_and_process_monitoring",
                            "ui.sign_in_startup_and_collection_preferences",
                            DesktopCommand::Open(Feature::Login),
                        ),
                        Self::action_row(
                            context,
                            "ui.notify",
                            "ui.configure_traffic_and_resource_alerts",
                            DesktopCommand::Open(Feature::Notifications),
                        ),
                        Self::action_row(
                            context,
                            "ui.shortcuts",
                            "ui.mouse_actions_for_the_main_window_and_taskbar",
                            DesktopCommand::Open(Feature::Shortcuts),
                        ),
                        row(
                            "ui.interface_language",
                            "ui.changes_apply_on_the_next_start_the_current_interface_language_stays_unchanged",
                            StackPanel::new().width(300.0).spacing(8.0).children((
                                ComboBox::new()
                                    .automation_id("interface-language")
                                    .automation_name(tr("ui.interface_language"))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .items_source(languages.iter().map(|language| match language.requested() {
                                        "system" => tr("ui.follow_system"),
                                        "zh-CN" => "简体中文",
                                        "en-US" => "English",
                                        other => other,
                                    }))
                                    .selected_index(languages.iter().position(|choice| Some(choice) == self.draft.language.as_ref()))
                                    .on_selection_changed(context.callback(Message::Language)),
                                InfoBar::new()
                                    .is_open(self.draft.language_error.is_some())
                                    .is_closable(false)
                                    .severity(InfoBarSeverity::Error)
                                    .message(self.draft.language_error.as_deref().unwrap_or("")),
                            )).into(),
                        ),
                    ],
                ),
                Self::section(
                    "ui.diagnostics_2",
                    vec![
                        row(
                            "ui.debug_logging",
                            "ui.record_detailed_diagnostic_information",
                            compact_toggle()
                                .is_on(self.snapshot.debug)
                                .automation_id("debug-logging")
                                .on_content(tr("ui.on"))
                                .off_content(tr("ui.off"))
                                .automation_name(tr("ui.debug_logging"))
                                .on_toggled(context.callback(Message::Debug))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.run_logs",
                            "ui.open_the_diagnostic_folder_for_this_run",
                            DesktopCommand::OpenLogs,
                        ),
                        Self::action_row(
                            context,
                            "ui.crash_reports",
                            "ui.view_crash_reports_and_dumps",
                            DesktopCommand::Open(Feature::Diagnostics),
                        ),
                    ],
                ),
            ))
            .into()
    }
}
