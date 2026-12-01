//! Process settings page.
use super::super::super::widgets::{caption, card};
use super::super::{DesktopCommand, Feature, Message, SettingsWindow};
use traffic_monitor_rs::localization::text as tr;
use windows_reactor::{Button, ButtonStyle, FontWeight, StackPanel, TextBlock, View, ViewContext};

impl SettingsWindow {
    pub(in super::super) fn process_page(&self, context: &ViewContext<Self>) -> View {
        StackPanel::new()
            .spacing(20.0)
            .children((
                card(
                    StackPanel::new().spacing(12.0).children((
                        TextBlock::new()
                            .text(tr(if self.snapshot.collection {
                                "ui.process_collection_requested"
                            } else {
                                "ui.process_collection_disabled"
                            }))
                            .font_size(20.0)
                            .font_weight(FontWeight::SEMI_BOLD),
                        caption(tr("ui.the_collection_service_provides_per_process_rates_traffic_totals_and_connections")),
                        Button::new()
                            .content(tr("ui.manage_collection_service"))
                            .style(ButtonStyle::Accent)
                            .on_click(
                                context.message(Message::Command(DesktopCommand::Open(Feature::Service))),
                            ),
                    )),
                ),
                Self::section(
                    "ui.view",
                    vec![
                        Self::action_row(
                            context,
                            "ui.live_process_details_2",
                            "ui.view_process_rates_connections_and_historical_totals",
                            DesktopCommand::Open(Feature::Details),
                        ),
                        Self::action_row(
                            context,
                            "ui.top_5_processes_2",
                            "ui.find_the_processes_currently_using_the_most_bandwidth",
                            DesktopCommand::Open(Feature::Ranking),
                        ),
                        Self::action_row(
                            context,
                            "ui.ranking_settings",
                            "ui.choose_direction_filters_and_appearance",
                            DesktopCommand::Open(Feature::RankingOptions),
                        ),
                    ],
                ),
                Self::section(
                    "ui.data_and_location",
                    vec![
                        Self::action_row(
                            context,
                            "ui.import_process_history",
                            "ui.import_existing_process_traffic_records",
                            DesktopCommand::Open(Feature::ProcessImport),
                        ),
                        Self::action_row(
                            context,
                            "ui.ip_geolocation_database",
                            "ui.manage_the_location_database_for_connection_addresses",
                            DesktopCommand::Open(Feature::Geo),
                        ),
                    ],
                ),
            ))
            .into()
    }
}
