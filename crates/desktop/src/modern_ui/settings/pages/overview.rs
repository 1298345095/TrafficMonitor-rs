//! Overview settings page.
use super::super::super::widgets::{caption, card};
use super::super::{DesktopCommand, Feature, Message, SettingsWindow};
use traffic_monitor_rs::localization::text as tr;
use windows_reactor::{
    ComboBox, FontWeight, Grid, GridLength, HorizontalAlignment, StackPanel, TextBlock, ThemeBrush,
    View, ViewContext,
};

impl SettingsWindow {
    pub(in super::super) fn overview_page(&self, context: &ViewContext<Self>) -> View {
        let mut metrics: Vec<View> = self
            .snapshot
            .metrics
            .iter()
            .take(4)
            .enumerate()
            .map(|(index, (label, value))| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_possible_wrap,
                    reason = "four metric cards"
                )]
                card(
                    StackPanel::new().spacing(10.0).children((
                        caption(label),
                        TextBlock::new()
                            .text(value)
                            .font_size(26.0)
                            .font_weight(FontWeight::SEMI_BOLD)
                            .foreground(ThemeBrush::AccentText),
                    )),
                )
                .grid_row(index as i32 / 2)
                .grid_column(index as i32 % 2)
                .into()
            })
            .collect();
        if metrics.is_empty() {
            metrics.push(card(caption(tr("ui.reading_system_resources"))).into());
        }
        let network = ComboBox::new()
            .header(tr("ui.network_connection"))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .items_source(self.snapshot.networks.iter().map(|(_, name)| name.as_str()))
            .selected_index(
                self.snapshot
                    .networks
                    .iter()
                    .position(|(id, _)| *id == self.snapshot.network),
            )
            .on_selection_changed(context.callback(Message::Network));
        StackPanel::new()
            .spacing(20.0)
            .children((
                Grid::new()
                    .columns([GridLength::STAR, GridLength::STAR])
                    .rows([GridLength::Auto, GridLength::Auto])
                    .column_spacing(12.0)
                    .row_spacing(12.0)
                    .children(metrics),
                card(StackPanel::new().spacing(16.0).children((
                    network,
                    Self::action_row(
                        context,
                        "ui.network_details",
                        "ui.addresses_interface_status_and_connection_information",
                        DesktopCommand::Open(Feature::Network),
                    ),
                    Self::action_row(
                        context,
                        "ui.history",
                        "ui.view_daily_upload_and_download_totals",
                        DesktopCommand::Open(Feature::History),
                    ),
                ))),
            ))
            .into()
    }
}
