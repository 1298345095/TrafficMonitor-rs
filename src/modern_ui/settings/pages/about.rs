//! About settings page.
use super::super::super::widgets::{caption, card};
use super::super::{DesktopCommand, Feature, SettingsWindow};
use traffic_monitor_rs::localization::text as tr;
use windows_reactor::{FontWeight, StackPanel, TextBlock, TextWrapping, View, ViewContext};

impl SettingsWindow {
    pub(in super::super) fn about_page(context: &ViewContext<Self>) -> View {
        StackPanel::new()
            .spacing(20.0)
            .children((
                card(
                    StackPanel::new().spacing(12.0).children((
                        TextBlock::new()
                            .text("TrafficMonitor")
                            .font_size(32.0)
                            .font_weight(FontWeight::SEMI_BOLD),
                        caption(tr("ui.network_resource_and_process_traffic_monitoring")),
                        TextBlock::new()
                            .text(format!(
                                "{} · {}",
                                env!("CARGO_PKG_VERSION"),
                                traffic_monitor_rs::diagnostics::BUILD_ID
                            ))
                            .font_size(12.0)
                            .opacity(0.65)
                            .text_wrapping(TextWrapping::Wrap),
                    )),
                ),
                Self::section(
                    "ui.help_and_data",
                    vec![
                        Self::action_row(
                            context,
                            "ui.help_2",
                            "ui.explore_features_and_frequently_asked_questions",
                            DesktopCommand::Open(Feature::Help),
                        ),
                        Self::action_row(
                            context,
                            "ui.import_original_settings",
                            "ui.migrate_existing_display_preferences",
                            DesktopCommand::Open(Feature::HostImport),
                        ),
                        Self::action_row(
                            context,
                            "ui.import_traffic_history",
                            "ui.migrate_existing_network_traffic_records",
                            DesktopCommand::Open(Feature::HistoryImport),
                        ),
                    ],
                ),
            ))
            .into()
    }
}
