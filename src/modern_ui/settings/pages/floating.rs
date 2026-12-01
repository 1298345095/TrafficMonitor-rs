//! Floating settings page.
use super::super::super::widgets::{caption, row};
use super::super::{DesktopCommand, Feature, FloatingPreference, Message, SettingsWindow};
use traffic_monitor_rs::localization::text as tr;
use traffic_monitor_rs::ranking_interactions::RankingTarget;
use windows_reactor::{ComboBox, StackPanel, View, ViewContext};

impl SettingsWindow {
    pub(in super::super) fn floating_page(&self, context: &ViewContext<Self>) -> View {
        use traffic_monitor_rs::floating::OPACITY_CHOICES;
        let s = &self.snapshot.floating;
        StackPanel::new()
            .spacing(20.0)
            .children((
                Self::section(
                    "ui.display_and_interaction",
                    vec![
                        Self::toggle(
                            context,
                            "ui.show_main_window",
                            "ui.show_the_floating_monitor_on_your_desktop",
                            FloatingPreference::Visible,
                            s.visible,
                        ),
                        self.hover_toggle(context, RankingTarget::Floating),
                        Self::toggle(
                            context,
                            "ui.always_on_top_4",
                            "ui.keep_above_other_windows",
                            FloatingPreference::AlwaysOnTop,
                            s.always_on_top,
                        ),
                        Self::toggle(
                            context,
                            "ui.lock_position",
                            "ui.prevent_accidental_movement",
                            FloatingPreference::Locked,
                            s.locked,
                        ),
                        Self::toggle(
                            context,
                            "ui.mouse_penetrate",
                            "ui.let_mouse_input_pass_through_the_window",
                            FloatingPreference::ClickThrough,
                            s.click_through,
                        ),
                        Self::toggle(
                            context,
                            "ui.hide_in_full_screen",
                            "ui.hide_while_a_full_screen_application_is_active",
                            FloatingPreference::HideFullscreen,
                            s.hide_fullscreen,
                        ),
                    ],
                ),
                Self::section(
                    "ui.appearance",
                    vec![
                        Self::action_row(
                            context,
                            "ui.skins_and_layout",
                            "ui.choose_a_skin_size_and_monitor_layout",
                            DesktopCommand::Open(Feature::Skin),
                        ),
                        row(
                            "ui.opacity",
                            "ui.adjust_the_floating_window_opacity",
                            ComboBox::new()
                                .width(160.0)
                                .items_source(["100%", "80%", "60%", "40%"])
                                .selected_index(
                                    OPACITY_CHOICES
                                        .iter()
                                        .position(|value| *value == s.opacity.unwrap_or(100)),
                                )
                                .on_selection_changed(context.callback(|index: Option<usize>| {
                                    index.and_then(|i| OPACITY_CHOICES.get(i).copied()).map_or(
                                        Message::Ready,
                                        |percent| {
                                            Message::Command(DesktopCommand::FloatingOpacity(
                                                percent,
                                            ))
                                        },
                                    )
                                }))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.recover_main_window",
                            "ui.bring_the_window_back_into_view",
                            DesktopCommand::RecoverFloating,
                        ),
                    ],
                ),
                caption(tr("ui.switches_on_this_page_take_effect_immediately")),
            ))
            .into()
    }
}
