//! Compact retained `WinUI` surface; the desktop still owns hover timing and collection.
use super::{Action, HoverAction, Input, ShellMessage, Snapshot, dialogs, tr};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};
use traffic_monitor_rs::{
    process_icons::ProcessIconCache,
    process_monitor::{CaptureState, Direction, ProcessIdentity},
    process_ranking::{RankedProcess, RankingColorMode},
    ranking_interactions::HoverCardPresentation,
};
use windows_reactor::{
    Border, Button, ButtonStyle, Callback, Component, ComponentContext, ComponentTimer,
    EncodedImage, FontIcon, FontWeight, Grid, GridLength, HorizontalAlignment, Image, Orientation,
    ScreenPoint, StackPanel, Stretch, TextBlock, TextTrimming, ThemeBrush, Thickness,
    VerticalAlignment, View, ViewContext, Viewbox, WindowTheme, WindowVisuals,
};
#[path = "modern_hover_native.rs"]
pub(super) mod native;
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const TOP_COUNT: usize = 5;
// Prepare outside the desktop until the native passive-window policy is installed.
const INITIAL_HIDDEN_POSITION: ScreenPoint = ScreenPoint::new(-32_000, -32_000);

#[derive(Clone, PartialEq)]
pub(super) struct HoverInput {
    pub common: Input,
    pub shell: Callback<ShellMessage>,
}
#[derive(Clone)]
pub(super) enum Message {
    Ready(Result<(), String>),
    Poll,
    Action(HoverAction),
}
pub(super) struct HoverWindow {
    input: HoverInput,
    snapshot: Snapshot,
    presentation: HoverCardPresentation,
    timer: Option<ComponentTimer>,
    icons: Option<ProcessIconCache>,
    images: BTreeMap<ProcessIdentity, EncodedImage>,
}
impl Component for HoverWindow {
    type Input = HoverInput;
    type Message = Message;
    fn create(input: &HoverInput, context: &ComponentContext<Self>) -> Self {
        input
            .shell
            .call(ShellMessage::Opened(dialogs::Feature::Hover));
        let controller = input.common.controller.clone();
        let bridge = input.common.hover.clone();
        let _ = context.run_window(move |window| {
            Message::Ready(
                native::configure(window.as_raw(), controller, &bridge).map_err(|e| e.to_string()),
            )
        });
        Self {
            input: input.clone(),
            snapshot: input.common.snapshot.lock().expect("snapshot lock").clone(),
            presentation: HoverCardPresentation::default(),
            timer: Some(context.set_timeout(POLL_INTERVAL, Message::Poll)),
            icons: None,
            images: BTreeMap::new(),
        }
    }
    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Ready(Ok(())) => {}
            Message::Ready(Err(error)) => {
                self.input.common.controller.send(Action::Failed(error));
            }
            Message::Action(action) => {
                self.input.common.controller.send(Action::Hover(action));
            }
            Message::Poll => {
                self.presentation = self.input.common.hover.presentation();
                if self.presentation.visible {
                    self.snapshot = self
                        .input
                        .common
                        .snapshot
                        .lock()
                        .expect("snapshot lock")
                        .clone();
                    self.refresh_icons();
                }
                let presentation = self.presentation;
                let _ = context.run_window(move |window| {
                    Message::Ready(
                        native::present(window.as_raw(), presentation).map_err(|e| e.to_string()),
                    )
                });
                self.timer = Some(context.set_timeout(POLL_INTERVAL, Message::Poll));
            }
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one declarative card shares its metric header and two Top 5 columns"
    )]
    fn view(&self, _: &HoverInput, context: &mut ViewContext<Self>) -> View {
        context.window_title(native::title());
        context.window_visuals(
            WindowVisuals::new()
                .client_size(f64::from(native::WIDTH_DIP), f64::from(native::HEIGHT_DIP))
                .initial_position(INITIAL_HIDDEN_POSITION)
                .always_on_top(true)
                .minimizable(false)
                .maximizable(false)
                .theme(match self.snapshot.process_theme {
                    RankingColorMode::System => WindowTheme::System,
                    RankingColorMode::Light => WindowTheme::Light,
                    RankingColorMode::Dark => WindowTheme::Dark,
                }),
        );
        let header = Grid::new()
            .columns([GridLength::STAR, GridLength::STAR])
            .column_spacing(24.0)
            .children(
                [Direction::Upload, Direction::Download]
                    .into_iter()
                    .enumerate()
                    .map(|(index, direction)| {
                        let value = self
                            .snapshot
                            .metrics
                            .get(index)
                            .map_or("—", |(_, value)| value.as_str());
                        StackPanel::new()
                            .spacing(2.0)
                            .grid_column(i32::try_from(index).expect("two columns"))
                            .children((
                                TextBlock::new().font_size(12.0).opacity(0.65).text(tr(
                                    if direction == Direction::Upload {
                                        "ui.upload"
                                    } else {
                                        "ui.download"
                                    },
                                )),
                                TextBlock::new()
                                    .font_size(22.0)
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .text(value),
                            ))
                            .into()
                    })
                    .collect::<Vec<View>>(),
            );
        let state = self
            .snapshot
            .process
            .as_ref()
            .map_or(CaptureState::Idle, |view| view.ranking.state());
        let status = TextBlock::new()
            .automation_id("hover-status")
            .font_size(12.0)
            .foreground(
                if matches!(state, CaptureState::Interrupted | CaptureState::Failed) {
                    ThemeBrush::SystemCritical
                } else {
                    ThemeBrush::PrimaryText
                },
            )
            .opacity(0.7)
            .text(tr(match state {
                CaptureState::Available => "ui.hover_sampling_available",
                CaptureState::Partial => "ui.partial_network_attribution",
                CaptureState::Starting => "ui.hover_sampling_starting",
                CaptureState::Idle => "ui.hover_sampling_disabled",
                CaptureState::Interrupted => "ui.hover_sampling_interrupted",
                CaptureState::Failed => "ui.hover_sampling_failed",
            }));
        let columns = Grid::new()
            .grid_row(2)
            .columns([GridLength::STAR, GridLength::Auto, GridLength::STAR])
            .column_spacing(12.0)
            .children((
                self.ranking_column(Direction::Upload),
                Border::new()
                    .grid_column(1)
                    .width(1.0)
                    .background(ThemeBrush::CardStroke),
                Border::new()
                    .grid_column(2)
                    .content(self.ranking_column(Direction::Download)),
            ));
        let footer = Grid::new()
            .grid_row(3)
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                Button::new()
                    .automation_id("hover-details")
                    .style(ButtonStyle::TextLink)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .content(tr("ui.view_process_details"))
                    .on_click(context.message(Message::Action(HoverAction::Details))),
                Button::new()
                    .automation_id("hover-pin")
                    .grid_column(1)
                    .style(ButtonStyle::Subtle)
                    .automation_name(tr(if self.presentation.pinned {
                        "ui.unpin_hover_card"
                    } else {
                        "ui.pin_hover_card"
                    }))
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children((
                                FontIcon::new().glyph("\u{e718}").font_size(14.0),
                                TextBlock::new().font_size(12.0).text(tr(
                                    if self.presentation.pinned {
                                        "ui.unpin_hover_card"
                                    } else {
                                        "ui.pin_hover_card"
                                    },
                                )),
                            )),
                    )
                    .on_click(
                        context
                            .message(Message::Action(HoverAction::Pin(!self.presentation.pinned))),
                    ),
            ));
        let card = Border::new()
            .automation_id("hover-card")
            .width(f64::from(native::WIDTH_DIP))
            .height(f64::from(native::HEIGHT_DIP))
            .background(ThemeBrush::SolidBackground)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(Thickness::uniform(1.0))
            .corner_radius(10.0)
            .padding(Thickness::uniform(14.0))
            .content(
                Grid::new()
                    .rows([
                        GridLength::Auto,
                        GridLength::Auto,
                        GridLength::STAR,
                        GridLength::Auto,
                    ])
                    .row_spacing(8.0)
                    .children((
                        header,
                        Border::new().grid_row(1).content(status),
                        columns,
                        footer,
                    )),
            );
        Viewbox::new()
            .stretch(Stretch::Uniform)
            .content(card)
            .into()
    }
}
impl HoverWindow {
    fn top(&self, direction: Direction) -> Vec<RankedProcess> {
        self.snapshot
            .process
            .as_ref()
            .map_or_else(Vec::new, |view| view.ranking.top(direction))
    }
    fn refresh_icons(&mut self) {
        if self.icons.is_none() {
            self.icons = ProcessIconCache::start().ok();
        }
        let targets: BTreeSet<_> = [Direction::Upload, Direction::Download]
            .into_iter()
            .flat_map(|direction| self.top(direction).into_iter().map(|row| row.identity))
            .collect();
        self.images.retain(|identity, _| targets.contains(identity));
        if let Some(cache) = &mut self.icons {
            cache.poll();
            for identity in targets {
                if self.images.contains_key(&identity) {
                    continue;
                }
                if let Some(icon) = cache.icon(&identity) {
                    if let Ok(image) = dialogs::icons::encode(icon) {
                        self.images.insert(identity, image);
                    }
                } else if !cache.resolved(&identity) {
                    cache.request(&identity);
                }
            }
        }
    }
    fn ranking_column(&self, direction: Direction) -> View {
        let rows = self.top(direction);
        let tag = if direction == Direction::Upload {
            "upload"
        } else {
            "download"
        };
        let mut content = vec![
            TextBlock::new()
                .font_size(12.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .margin(Thickness::new(0.0, 0.0, 0.0, 4.0))
                .text(tr(if direction == Direction::Upload {
                    "ui.top_5_uploads_2"
                } else {
                    "ui.top_5_downloads_2"
                }))
                .into(),
        ];
        for index in 0..TOP_COUNT {
            let row = rows.get(index);
            let icon: View = row
                .and_then(|row| self.images.get(&row.identity))
                .map_or_else(
                    || {
                        FontIcon::new()
                            .glyph("\u{e8a5}")
                            .font_size(14.0)
                            .opacity(if row.is_some() { 1.0 } else { 0.25 })
                            .into()
                    },
                    |image| {
                        Image::new()
                            .source_data(image.clone())
                            .width(16.0)
                            .height(16.0)
                            .into()
                    },
                );
            let rate = row.map_or_else(
                || "—".into(),
                |row| {
                    self.snapshot
                        .display
                        .network_unit()
                        .format(row.rate(direction))
                },
            );
            content.push(
                Grid::new()
                    .automation_id(format!("hover-{tag}-{index}"))
                    .height(28.0)
                    .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                    .column_spacing(8.0)
                    .children((
                        Border::new()
                            .width(16.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .content(icon),
                        TextBlock::new()
                            .grid_column(1)
                            .automation_id(format!("hover-{tag}-name-{index}"))
                            .font_size(12.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .text(row.map_or("—", |row| row.identity.name.as_str())),
                        TextBlock::new()
                            .grid_column(2)
                            .automation_id(format!("hover-{tag}-rate-{index}"))
                            .font_size(12.0)
                            .min_width(80.0)
                            .text_alignment(windows_reactor::TextAlignment::Right)
                            .vertical_alignment(VerticalAlignment::Center)
                            .text(rate),
                    ))
                    .into(),
            );
        }
        StackPanel::new().children(content).into()
    }
}
impl Drop for HoverWindow {
    fn drop(&mut self) {
        self.input.common.hover.hide();
        self.input.common.hover.set_window(0);
        self.input
            .shell
            .call(ShellMessage::Closed(dialogs::Feature::Hover));
    }
}
