//! Taskbar settings page.
use super::super::super::widgets::{card, row};
use super::super::{DesktopCommand, Feature, FloatingPreference, Message, SettingsWindow};
use traffic_monitor_rs::localization::text as tr;
use traffic_monitor_rs::{
    display_settings::{MemoryUnit, MonitorItem, NativeTaskbarPosition, NetworkUnit},
    ranking_interactions::RankingTarget,
};
use windows_reactor::{
    Button, ButtonStyle, CheckBox, ComboBox, Expander, Grid, GridLength, HorizontalAlignment,
    Orientation, StackPanel, View, ViewContext,
};

impl SettingsWindow {
    #[allow(
        clippy::too_many_lines,
        reason = "one declarative page layout with real WinUI controls"
    )]
    pub(in super::super) fn taskbar_page(&self, context: &ViewContext<Self>) -> View {
        let mut choices = self.snapshot.taskbars.clone();
        for choice in traffic_monitor_rs::taskbar_target::choice_labels(
            &[],
            None,
            &self.draft.display.taskbar.clone().unwrap_or_default(),
        ) {
            if !choices
                .iter()
                .any(|(target, _)| target.same_target(&choice.0))
            {
                choices.push(choice);
            }
        }
        let items: Vec<View> = MonitorItem::ALL
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_possible_wrap,
                    reason = "eleven item cells"
                )]
                CheckBox::new()
                    .automation_id(format!("monitor-item-{index}"))
                    .min_width(0.0)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .content(item.label())
                    .is_checked(self.draft.display.items.contains(&item))
                    .grid_row(index as i32 / 2)
                    .grid_column(index as i32 % 2)
                    .on_is_checked_changed(
                        context.callback(move |checked| Message::Item(item, checked == Some(true))),
                    )
                    .into()
            })
            .collect();
        StackPanel::new()
            .spacing(20.0)
            .children((
                card(
                    StackPanel::new().spacing(16.0).children((
                        Self::toggle(
                            context,
                            "ui.show_taskbar_window",
                            "ui.show_monitoring_data_directly_on_the_taskbar",
                            FloatingPreference::TaskbarVisible,
                            self.snapshot.floating.taskbar_visible,
                        ),
                        self.hover_toggle(context, RankingTarget::Taskbar),
                        row(
                            "ui.native_taskbar_position",
                            "ui.native_taskbar_position_description",
                            ComboBox::new()
                                .automation_id("native-taskbar-position")
                                .width(250.0)
                                .items_source(
                                    NativeTaskbarPosition::ALL.map(NativeTaskbarPosition::label),
                                )
                                .selected_index(NativeTaskbarPosition::ALL.iter().position(
                                    |position| {
                                        *position == self.draft.display.native_taskbar_position
                                    },
                                ))
                                .on_selection_changed(context.callback(|index: Option<usize>| {
                                    index
                                        .and_then(|index| NativeTaskbarPosition::ALL.get(index))
                                        .copied()
                                        .map_or(Message::Ready, Message::NativeTaskbarPosition)
                                }))
                                .into(),
                        ),
                    )),
                ),
                Self::section(
                    "ui.monitor_items",
                    vec![
                        Grid::new()
                            .columns([GridLength::STAR, GridLength::STAR])
                            .rows([GridLength::Auto; 6])
                            .row_spacing(12.0)
                            .column_spacing(20.0)
                            .children(items)
                            .into(),
                    ],
                ),
                Expander::new()
                    .automation_id("display-order")
                    .header(tr("ui.display_order"))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .content(
                        StackPanel::new().spacing(8.0).children(
                            self.draft
                                .display
                                .items
                                .iter()
                                .enumerate()
                                .map(|(index, item)| {
                                    let item = *item;
                                    row(
                                        item.label(),
                                        "",
                                        StackPanel::new()
                                            .orientation(Orientation::Horizontal)
                                            .spacing(4.0)
                                            .children((
                                                Button::new()
                                                    .content("↑")
                                                    .style(ButtonStyle::Subtle)
                                                    .automation_name(format!(
                                                        "{} {}",
                                                        tr("ui.move_up"),
                                                        item.label()
                                                    ))
                                                    .is_enabled(index > 0)
                                                    .on_click(
                                                        context
                                                            .message(Message::MoveItem(item, true)),
                                                    ),
                                                Button::new()
                                                    .content("↓")
                                                    .automation_id(format!("move-down-{index}"))
                                                    .style(ButtonStyle::Subtle)
                                                    .automation_name(format!(
                                                        "{} {}",
                                                        tr("ui.move_down"),
                                                        item.label()
                                                    ))
                                                    .is_enabled(
                                                        index + 1 < self.draft.display.items.len(),
                                                    )
                                                    .on_click(
                                                        context.message(Message::MoveItem(
                                                            item, false,
                                                        )),
                                                    ),
                                            ))
                                            .into(),
                                    )
                                })
                                .collect::<Vec<_>>(),
                        ),
                    ),
                Self::section(
                    "ui.units_and_appearance",
                    vec![
                        row(
                            "ui.display_location",
                            "ui.choose_the_taskbar_for_the_monitor",
                            StackPanel::new()
                                .spacing(8.0)
                                .children(
                                    choices
                                        .iter()
                                        .enumerate()
                                        .map(|(index, (target, label))| {
                                            let target = target.clone();
                                            let checked = self
                                                .draft
                                                .display
                                                .taskbar
                                                .clone()
                                                .unwrap_or_default()
                                                .includes(&target);
                                            CheckBox::new()
                                                .automation_id(format!("taskbar-display-{index}"))
                                                .content(label.clone())
                                                .is_checked(checked)
                                                .on_is_checked_changed(context.callback(
                                                    move |checked| {
                                                        Message::Taskbar(
                                                            target.clone(),
                                                            checked == Some(true),
                                                        )
                                                    },
                                                ))
                                                .into()
                                        })
                                        .collect::<Vec<View>>(),
                                )
                                .into(),
                        ),
                        row(
                            "ui.speed_unit_2",
                            "ui.choose_bytes_bits_and_automatic_scaling",
                            ComboBox::new()
                                .width(250.0)
                                .items_source(NetworkUnit::ALL.map(NetworkUnit::label))
                                .selected_index(
                                    NetworkUnit::ALL
                                        .iter()
                                        .position(|unit| *unit == self.draft.display.network_unit),
                                )
                                .on_selection_changed(context.callback(Message::NetworkUnit))
                                .into(),
                        ),
                        row(
                            "ui.memory_unit",
                            "ui.percentage_or_actual_capacity",
                            ComboBox::new()
                                .width(250.0)
                                .items_source(MemoryUnit::ALL.map(MemoryUnit::label))
                                .selected_index(
                                    MemoryUnit::ALL
                                        .iter()
                                        .position(|unit| *unit == self.draft.display.memory_unit),
                                )
                                .on_selection_changed(context.callback(Message::MemoryUnit))
                                .into(),
                        ),
                        Self::action_row(
                            context,
                            "ui.taskbar_appearance",
                            "ui.fonts_colors_and_layout",
                            DesktopCommand::Open(Feature::Appearance),
                        ),
                    ],
                ),
            ))
            .into()
    }
}
