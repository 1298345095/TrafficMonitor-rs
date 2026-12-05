//! Settings navigation, page frame, and controls shared by settings pages.
use super::super::widgets::{caption, card, compact_toggle, row};
use super::{DesktopCommand, FloatingPreference, Message, SettingsWindow};
use traffic_monitor_rs::{localization::text as tr, ranking_interactions::RankingTarget};
use windows_reactor::{
    Border, Button, ButtonStyle, FontWeight, Grid, GridLength, Icon, InfoBar, InfoBarSeverity,
    NavigationView, NavigationViewBackButtonVisible, NavigationViewItem,
    NavigationViewPaneDisplayMode, Orientation, ScrollBarVisibility, ScrollViewer, StackPanel,
    SystemBackdrop, TextBlock, ThemeBrush, Thickness, VerticalAlignment, View, ViewContext,
    WindowConstraints, WindowTheme, WindowVisuals,
};

impl SettingsWindow {
    pub(super) fn settings_view(&self, context: &mut ViewContext<Self>) -> View {
        context.window_visuals(
            WindowVisuals::new()
                .client_size(1060.0, 760.0)
                .constraints(WindowConstraints {
                    min_width: Some(820.0),
                    min_height: Some(580.0),
                    ..Default::default()
                })
                .backdrop(SystemBackdrop::Mica)
                .theme(WindowTheme::System),
        );
        let pages = [
            ("overview", "ui.overview", "\u{e80f}"),
            ("floating", "ui.floating_window", "\u{e737}"),
            ("taskbar", "ui.taskbar", "\u{e7f4}"),
            ("general", "ui.general", "\u{e713}"),
            ("process", "ui.process_monitoring", "\u{e9d9}"),
            ("about", "ui.about_2", "\u{e946}"),
        ];
        let navigation = NavigationView::new()
            .pane_title("TrafficMonitor")
            .pane_display_mode(NavigationViewPaneDisplayMode::Auto)
            .open_pane_length(220.0)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .is_settings_visible(false)
            .always_show_header(false)
            .menu_items(pages.map(|(tag, title, glyph)| {
                NavigationViewItem::new()
                    .tag(tag)
                    .content(tr(title))
                    .icon(Icon::font(glyph))
                    .is_selected(self.page == tag)
                    .into()
            }))
            .on_selected_tag_changed(context.callback(|tag: Option<std::rc::Rc<str>>| {
                Message::Navigate(tag.map(|tag| tag.to_string()))
            }))
            .content(self.page_view(context));
        context.window_frame("TrafficMonitor", navigation)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one declarative page layout with real WinUI controls"
    )]
    fn page_view(&self, context: &ViewContext<Self>) -> View {
        let (title, subtitle, body) = match self.page.as_str() {
            "floating" => (
                "ui.floating_window",
                "ui.keep_the_information_you_need_within_reach",
                self.floating_page(context),
            ),
            "taskbar" => (
                "ui.taskbar",
                "ui.choose_what_appears_on_your_taskbar",
                self.taskbar_page(context),
            ),
            "general" => (
                "ui.general",
                "ui.sampling_devices_and_application_preferences",
                self.general_page(context),
            ),
            "process" => (
                "ui.process_monitoring",
                "ui.see_which_processes_are_using_your_network",
                self.process_page(context),
            ),
            "about" => (
                "ui.about_2",
                "TrafficMonitor for Windows",
                Self::about_page(context),
            ),
            _ => (
                "ui.overview",
                "ui.your_network_and_system_resources_at_a_glance",
                self.overview_page(context),
            ),
        };
        let header = StackPanel::new()
            .spacing(6.0)
            .margin(Thickness::new(0.0, 0.0, 0.0, 24.0))
            .children((
                TextBlock::new()
                    .text(tr(title))
                    .font_size(28.0)
                    .font_weight(FontWeight::SEMI_BOLD),
                caption(tr(subtitle)),
            ));
        let scroller = ScrollViewer::new()
            .automation_id("settings-scroller")
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .content(
                StackPanel::new()
                    .spacing(16.0)
                    .max_width(1000.0)
                    .margin(Thickness::new(30.0, 24.0, 30.0, 24.0))
                    .children((header, body)),
            );
        let mut footer: Vec<View> = Vec::new();
        if !self.status.is_empty() {
            footer.push(
                InfoBar::new()
                    .automation_id("settings-feedback")
                    .is_open(true)
                    .is_closable(false)
                    .severity(if self.error {
                        InfoBarSeverity::Error
                    } else {
                        InfoBarSeverity::Success
                    })
                    .message(&self.status)
                    .into(),
            );
        }
        footer.push(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(16.0)
                .children((
                    TextBlock::new()
                        .text(tr(if self.saving.is_some() {
                            "ui.saving"
                        } else if self.draft.dirty() {
                            "ui.unsaved_settings"
                        } else {
                            "ui.settings_saved"
                        }))
                        .opacity(0.65)
                        .vertical_alignment(VerticalAlignment::Center),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .grid_column(1)
                        .children((
                            Button::new()
                                .content(tr("ui.revert"))
                                .is_enabled(self.draft.dirty() && self.saving.is_none())
                                .on_click(context.message(Message::Revert)),
                            Button::new()
                                .content(tr("ui.apply_and_save"))
                                .automation_id("apply-settings")
                                .style(ButtonStyle::Accent)
                                .is_enabled(self.draft.dirty() && self.saving.is_none())
                                .on_click(context.message(Message::Apply)),
                            Button::new()
                                .content(tr("ui.close"))
                                .on_click(context.message(Message::Hide)),
                        )),
                ))
                .into(),
        );
        Grid::new()
            .rows([GridLength::STAR, GridLength::Auto])
            .children((
                scroller,
                Border::new()
                    .grid_row(1)
                    .padding(Thickness::xy(30.0, 16.0))
                    .background(ThemeBrush::CardBackground)
                    .border_brush(ThemeBrush::CardStroke)
                    .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                    .content(StackPanel::new().spacing(12.0).children(footer)),
            ))
            .into()
    }

    pub(super) fn section(title: &'static str, rows: Vec<View>) -> View {
        StackPanel::new()
            .spacing(10.0)
            .children((
                TextBlock::new()
                    .text(tr(title))
                    .font_size(14.0)
                    .font_weight(FontWeight::SEMI_BOLD),
                card(StackPanel::new().spacing(20.0).children(rows)),
            ))
            .into()
    }

    pub(super) fn action_row(
        context: &ViewContext<Self>,
        title: &'static str,
        description: &'static str,
        command: DesktopCommand,
    ) -> View {
        row(
            title,
            description,
            Button::new()
                .content(tr("ui.open"))
                .automation_id(command_automation_id(command))
                .automation_name(tr(title))
                .on_click(context.message(Message::Command(command)))
                .into(),
        )
    }

    pub(super) fn hover_toggle(&self, context: &ViewContext<Self>, target: RankingTarget) -> View {
        let (id, enabled) = match target {
            RankingTarget::Floating => (
                "floating-hover-top-five",
                self.snapshot.ranking_settings.floating_tooltip_enabled,
            ),
            RankingTarget::Taskbar => (
                "taskbar-hover-top-five",
                self.snapshot.ranking_settings.taskbar_tooltip_enabled,
            ),
        };
        row(
            "ui.show_top_five_on_hover",
            "ui.hover_card_shows_rates_and_top_five",
            compact_toggle()
                .automation_id(id)
                .automation_name(tr("ui.show_top_five_on_hover"))
                .is_on(enabled)
                .is_enabled(self.hover_save.is_none())
                .on_content(tr("ui.on"))
                .off_content(tr("ui.off"))
                .on_toggled(context.callback(move |value| Message::HoverEnabled(target, value)))
                .into(),
        )
    }

    pub(super) fn toggle(
        context: &ViewContext<Self>,
        title: &'static str,
        description: &'static str,
        command: FloatingPreference,
        enabled: bool,
    ) -> View {
        row(
            title,
            description,
            compact_toggle()
                .is_on(enabled)
                .on_content(tr("ui.on"))
                .off_content(tr("ui.off"))
                .automation_name(tr(title))
                .on_toggled(context.callback(move |value| Message::Floating(command, value)))
                .into(),
        )
    }
}

fn command_automation_id(command: DesktopCommand) -> String {
    let key = match command {
        DesktopCommand::Open(feature) => feature.key().to_owned(),
        DesktopCommand::OpenLogs => "logs".into(),
        DesktopCommand::Collection(enabled) => format!("collection-{enabled}"),
        DesktopCommand::RecoverFloating => "recover-floating".into(),
        DesktopCommand::FloatingOpacity(percent) => format!("floating-opacity-{percent}"),
    };
    format!("settings-action-{key}")
}
