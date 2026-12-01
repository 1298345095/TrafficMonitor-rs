use super::{
    Button, CalendarDatePicker, CheckBox, ComboBox, Command, ComponentContext, DateTime,
    DialogInput, DialogWindow, Grid, GridLength, ItemsRepeater, Orientation, StackPanel, TextBlock,
    TextBox, TextWrapping, Thickness, VerticalAlignment, View, ViewContext, VirtualSource, info,
    mpsc, request, tr,
};
use std::sync::Arc;
use traffic_monitor_rs::{
    history::{DailyTraffic, LocalDate},
    history_browser::{
        BarScale, BrowserQuery, BrowserResult, BrowserSettings, CalendarMonth, Grouping,
        HistoryBrowser, SortColumn, Unit,
    },
};
use windows_reactor::{Border, CornerRadius, FontWeight, ProgressBar, TextAlignment, ThemeBrush};
const PAGE_SIZE: usize = 366;
#[derive(Clone)]
pub struct QueryResult {
    table: BrowserResult,
    calendar: Option<CalendarMonth>,
}
#[derive(Clone)]
pub enum Message {
    Start(String),
    End(String),
    Grouping(Option<usize>),
    Unit(Option<usize>),
    Scale(Option<usize>),
    Calendar(Option<bool>),
    Sunday(Option<bool>),
    Date(Option<DateTime>),
    Apply,
    All,
    Sort(usize),
    Page(bool),
    Result(u64, Result<Box<QueryResult>, String>),
}
pub struct History {
    settings: BrowserSettings,
    loaded: bool,
    start: String,
    end: String,
    rows: Vec<DailyTraffic>,
    result: Option<Arc<BrowserResult>>,
    calendar_month: Option<Arc<CalendarMonth>>,
    generation: u64,
    revision: u64,
    dirty: bool,
    save_dirty: bool,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    status: String,
    error: String,
    page: usize,
}
impl History {
    pub fn new(snapshot: &super::super::Snapshot) -> Self {
        let loaded = snapshot
            .root
            .as_deref()
            .map(BrowserSettings::load)
            .transpose();
        let (settings, error) = match loaded {
            Ok(value) => (value.unwrap_or_default(), String::new()),
            Err(error) => (BrowserSettings::default(), error.to_string()),
        };
        let rows = snapshot
            .history
            .as_ref()
            .map_or_else(Vec::new, |snapshot| snapshot.rows.clone());
        let start = rows
            .iter()
            .map(|row| row.date)
            .min()
            .unwrap_or_else(LocalDate::now)
            .to_string();
        let end = rows
            .iter()
            .map(|row| row.date)
            .max()
            .unwrap_or_else(LocalDate::now)
            .to_string();
        let loaded = error.is_empty();
        Self {
            loaded,
            settings,
            start,
            end,
            rows,
            result: None,
            calendar_month: None,
            generation: 0,
            revision: 0,
            dirty: true,
            save_dirty: false,
            pending: None,
            status: String::new(),
            error,
            page: 0,
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "history navigation and sorting update a single browser draft"
    )]
    pub fn update(&mut self, message: Message) {
        let mut save = false;
        match message {
            Message::Start(value) => self.start = value,
            Message::End(value) => self.end = value,
            Message::Grouping(Some(index)) => {
                if let Some(grouping) = [
                    Grouping::Day,
                    Grouping::Week,
                    Grouping::Month,
                    Grouping::Quarter,
                    Grouping::Year,
                ]
                .get(index)
                {
                    self.settings.grouping = *grouping;
                    save = true;
                }
            }
            Message::Unit(Some(index)) => {
                if let Some(unit) = [Unit::Bytes, Unit::KiB, Unit::MiB, Unit::GiB].get(index) {
                    self.settings.unit = *unit;
                    self.revision += 1;
                    save = true;
                }
            }
            Message::Scale(Some(index)) => {
                if let Some(scale) = BarScale::ALL.get(index) {
                    self.settings.scale = *scale;
                    save = true;
                }
            }
            Message::Calendar(value) => {
                self.settings.calendar = value == Some(true);
                save = true;
            }
            Message::Sunday(value) => {
                self.settings.sunday_first = value == Some(true);
                save = true;
            }
            Message::Date(values) => {
                if let Some(date) = values {
                    let date = date.to_local();
                    if let Some(date) = LocalDate::new(
                        u16::try_from(date.year()).unwrap_or(0),
                        u16::try_from(date.month()).unwrap_or(0),
                        u16::try_from(date.day()).unwrap_or(0),
                    ) {
                        self.start = LocalDate::new(date.year(), date.month(), 1)
                            .expect("valid month")
                            .to_string();
                        self.end = date.to_string();
                        self.dirty = true;
                    }
                }
            }
            Message::Apply => {
                self.dirty = true;
                self.page = 0;
            }
            Message::All => {
                self.start = self
                    .rows
                    .iter()
                    .map(|row| row.date)
                    .min()
                    .unwrap_or_else(LocalDate::now)
                    .to_string();
                self.end = self
                    .rows
                    .iter()
                    .map(|row| row.date)
                    .max()
                    .unwrap_or_else(LocalDate::now)
                    .to_string();
                self.dirty = true;
                self.page = 0;
            }
            Message::Sort(index) => {
                let sort = [
                    SortColumn::Date,
                    SortColumn::Upload,
                    SortColumn::Download,
                    SortColumn::Total,
                ][index.min(3)];
                if self.settings.sort == sort {
                    self.settings.descending = !self.settings.descending;
                } else {
                    self.settings.sort = sort;
                    self.settings.descending = true;
                }
                save = true;
            }
            Message::Page(next) => {
                let pages = self
                    .result
                    .as_ref()
                    .map_or(1, |result| result.rows.len().div_ceil(PAGE_SIZE).max(1));
                self.page = if next {
                    (self.page + 1).min(pages - 1)
                } else {
                    self.page.saturating_sub(1)
                };
                self.revision += 1;
            }
            Message::Result(generation, result) => {
                if generation == self.generation {
                    match result {
                        Ok(result) => {
                            self.calendar_month = result.calendar.map(Arc::new);
                            self.result = Some(Arc::new(result.table));
                            if self.loaded {
                                self.error.clear();
                            }
                            self.revision += 1;
                        }
                        Err(error) => self.error = error,
                    }
                }
            }
            Message::Grouping(None) | Message::Unit(None) | Message::Scale(None) => {}
        }
        if save {
            self.save_dirty = true;
            self.dirty = true;
        }
    }
    pub fn poll(
        &mut self,
        snapshot: &super::super::Snapshot,
        input: &DialogInput,
        context: &ComponentContext<DialogWindow>,
    ) {
        if let Some(snapshot) = snapshot.history.as_ref() {
            self.status.clone_from(&snapshot.status);
            if self.rows != snapshot.rows {
                self.rows.clone_from(&snapshot.rows);
                self.dirty = true;
            }
        }
        if let Some(result) = self
            .pending
            .as_ref()
            .and_then(|pending| pending.try_recv().ok())
        {
            self.pending = None;
            if let Err(error) = result {
                self.error = error;
            }
        }
        if self.loaded && self.save_dirty && self.pending.is_none() && snapshot.root.is_some() {
            self.pending = Some(request(input, Command::HistoryView(self.settings.clone())));
            self.save_dirty = false;
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let Some(start) = LocalDate::parse(&self.start) else {
            self.error = tr("ui.enter_a_valid_start_date_in_yyyy_mm_dd_format").into();
            return;
        };
        let Some(end) = LocalDate::parse(&self.end) else {
            self.error = tr("ui.enter_a_valid_end_date_in_yyyy_mm_dd_format").into();
            return;
        };
        let query = BrowserQuery {
            start,
            end,
            grouping: self.settings.grouping,
            sort: self.settings.sort,
            descending: self.settings.descending,
            sunday_first: self.settings.sunday_first,
        };
        self.generation += 1;
        let generation = self.generation;
        let rows = self.rows.clone();
        let calendar = self.settings.calendar;
        context.spawn_background(move |_| {
            let browser = HistoryBrowser::new(rows);
            let result = if calendar {
                browser
                    .calendar(start.year(), start.month(), query.sunday_first)
                    .map(|calendar| QueryResult {
                        table: calendar.clone().into_result(&query),
                        calendar: Some(calendar),
                    })
            } else {
                browser.query(&query).map(|table| QueryResult {
                    table,
                    calendar: None,
                })
            };
            super::Message::History(Message::Result(
                generation,
                result.map(Box::new).map_err(|error| error.to_string()),
            ))
        });
    }
    #[allow(
        clippy::too_many_lines,
        reason = "the browser toolbar, summary and virtual rows share one projection"
    )]
    pub fn view(&self, context: &ViewContext<DialogWindow>) -> View {
        let message = |value| super::Message::History(value);
        let result = self.result.clone();
        let unit = self.settings.unit;
        let mut rows: Vec<View> = vec![info(&self.error, true), info(&self.status, false)];
        rows.push(
            super::super::card(
                StackPanel::new().spacing(12.0).children((
                    Grid::new()
                        .columns([
                            GridLength::STAR,
                            GridLength::STAR,
                            GridLength::Auto,
                            GridLength::Auto,
                        ])
                        .column_spacing(8.0)
                        .children((
                            TextBox::new()
                                .header(tr("ui.start_date"))
                                .text(&self.start)
                                .on_text_changed(context.callback(|value: std::rc::Rc<str>| {
                                    super::Message::History(Message::Start(value.to_string()))
                                })),
                            TextBox::new()
                                .header(tr("ui.end_date"))
                                .is_enabled(!self.settings.calendar)
                                .text(&self.end)
                                .grid_column(1)
                                .on_text_changed(context.callback(|value: std::rc::Rc<str>| {
                                    super::Message::History(Message::End(value.to_string()))
                                })),
                            Button::new()
                                .content(tr("ui.apply_range"))
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Bottom)
                                .on_click(context.message(message(Message::Apply))),
                            Button::new()
                                .content(tr("ui.all_dates"))
                                .is_enabled(!self.settings.calendar)
                                .grid_column(3)
                                .vertical_alignment(VerticalAlignment::Bottom)
                                .on_click(context.message(message(Message::All))),
                        )),
                    Grid::new()
                        .columns([GridLength::STAR; 3])
                        .column_spacing(12.0)
                        .children((
                            ComboBox::new()
                                .header(tr("ui.group_by"))
                                .is_enabled(!self.settings.calendar)
                                .items_source([
                                    tr("ui.sun_2"),
                                    tr("ui.week"),
                                    tr("ui.month"),
                                    tr("ui.quarter"),
                                    tr("ui.year"),
                                ])
                                .selected_index(
                                    [
                                        Grouping::Day,
                                        Grouping::Week,
                                        Grouping::Month,
                                        Grouping::Quarter,
                                        Grouping::Year,
                                    ]
                                    .iter()
                                    .position(|value| *value == self.settings.grouping),
                                )
                                .on_selection_changed(context.callback(|value| {
                                    super::Message::History(Message::Grouping(value))
                                })),
                            ComboBox::new()
                                .header(tr("ui.unit"))
                                .grid_column(1)
                                .items_source(["B", "KiB", "MiB", "GiB"])
                                .selected_index(
                                    [Unit::Bytes, Unit::KiB, Unit::MiB, Unit::GiB]
                                        .iter()
                                        .position(|value| *value == self.settings.unit),
                                )
                                .on_selection_changed(context.callback(|value| {
                                    super::Message::History(Message::Unit(value))
                                })),
                            ComboBox::new()
                                .header(tr("ui.chart_scale"))
                                .automation_id("history-scale")
                                .grid_column(2)
                                .is_enabled(!self.settings.calendar)
                                .items_source([tr("ui.linear"), tr("ui.logarithmic")])
                                .selected_index(
                                    BarScale::ALL
                                        .iter()
                                        .position(|scale| *scale == self.settings.scale),
                                )
                                .on_selection_changed(context.callback(|value| {
                                    super::Message::History(Message::Scale(value))
                                })),
                        )),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .children((
                            CheckBox::new()
                                .content(tr("ui.calendar_view"))
                                .automation_id("history-calendar")
                                .is_checked(self.settings.calendar)
                                .on_is_checked_changed(context.callback(|value| {
                                    super::Message::History(Message::Calendar(value))
                                })),
                            CheckBox::new()
                                .content(tr("ui.start_the_week_on_sunday"))
                                .is_checked(self.settings.sunday_first)
                                .on_is_checked_changed(context.callback(|value| {
                                    super::Message::History(Message::Sunday(value))
                                })),
                        )),
                )),
            )
            .into(),
        );
        if self.settings.calendar {
            rows.push(
                CalendarDatePicker::new()
                    .header(tr("ui.select_a_date"))
                    .placeholder_text(tr("ui.select_a_date"))
                    .on_date_changed(
                        context.callback(|dates| super::Message::History(Message::Date(dates))),
                    )
                    .into(),
            );
        }
        if let Some(result) = result {
            rows.push(
                super::super::card(
                    TextBlock::new()
                        .text(result.summary.text(unit))
                        .font_size(17.0)
                        .text_wrapping(TextWrapping::Wrap),
                )
                .into(),
            );
            if self.settings.calendar {
                if let Some(calendar) = &self.calendar_month {
                    rows.push(calendar_view(calendar, self.settings.sunday_first, unit));
                }
                return StackPanel::new().spacing(16.0).children(rows).into();
            }
            rows.push(
                Grid::new()
                    .columns([GridLength::STAR; 4])
                    .children(
                        ["ui.date", "ui.upload", "ui.download", "ui.total"]
                            .map(tr)
                            .into_iter()
                            .enumerate()
                            .map(|(index, label)| {
                                Button::new()
                                    .content(label)
                                    .grid_column(i32::try_from(index).expect("four columns"))
                                    .on_click(context.message(message(Message::Sort(index))))
                                    .into()
                            })
                            .collect::<Vec<_>>(),
                    )
                    .into(),
            );
            let items = Arc::new(
                result
                    .rows
                    .iter()
                    .skip(self.page * PAGE_SIZE)
                    .take(PAGE_SIZE)
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            let maximum = result
                .rows
                .iter()
                .map(|row| row.traffic.total_bytes)
                .max()
                .unwrap_or(0);
            let scale = self.settings.scale;
            rows.push(
                super::super::caption(tr(
                    "ui.bars_show_total_traffic_relative_to_the_largest_total_in_the_current_range",
                ))
                .into(),
            );
            let keys = Arc::clone(&items);
            let source = VirtualSource::new(
                self.revision,
                items.len(),
                move |index| keys[index].label.clone(),
                move |index| {
                    let item = &items[index];
                    StackPanel::new()
                        .spacing(6.0)
                        .margin(Thickness::xy(8.0, 10.0))
                        .children((
                            Grid::new()
                                .columns([GridLength::STAR; 4])
                                .column_spacing(8.0)
                                .children((
                                    TextBlock::new().text(&item.label),
                                    TextBlock::new()
                                        .text(unit.format(item.traffic.upload_bytes))
                                        .grid_column(1),
                                    TextBlock::new()
                                        .text(unit.format(item.traffic.download_bytes))
                                        .grid_column(2),
                                    TextBlock::new()
                                        .text(unit.format(Some(item.traffic.total_bytes)))
                                        .grid_column(3),
                                )),
                            ProgressBar::new()
                                .automation_id(format!("history-bar-{}", item.label))
                                .minimum(0.0)
                                .maximum(1.0)
                                .value(scale.fraction(item.traffic.total_bytes, maximum))
                                .height(6.0),
                        ))
                },
            );
            rows.push(ItemsRepeater::new().virtual_source(source).into());
        }
        StackPanel::new().spacing(16.0).children(rows).into()
    }
    pub fn actions(&self, context: &ViewContext<DialogWindow>) -> View {
        let pages = self
            .result
            .as_ref()
            .map_or(1, |result| result.rows.len().div_ceil(PAGE_SIZE).max(1));
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children((
                Button::new()
                    .content(tr("ui.previous_page"))
                    .is_enabled(self.page > 0)
                    .on_click(context.message(super::Message::History(Message::Page(false)))),
                TextBlock::new()
                    .text(format!("{} / {}", self.page + 1, pages))
                    .vertical_alignment(VerticalAlignment::Center),
                Button::new()
                    .content(tr("ui.next_page"))
                    .is_enabled(self.page + 1 < pages)
                    .on_click(context.message(super::Message::History(Message::Page(true)))),
            ))
            .into()
    }
}

fn calendar_view(month: &CalendarMonth, sunday_first: bool, unit: Unit) -> View {
    const DAYS_PER_WEEK: usize = 7;
    let mut headers = [
        "ui.sun", "ui.mon", "ui.tue", "ui.wed", "ui.thu", "ui.fri", "ui.sat",
    ];
    if !sunday_first {
        headers.rotate_left(1);
    }
    let mut cells: Vec<View> = headers
        .into_iter()
        .enumerate()
        .map(|(column, title)| {
            TextBlock::new()
                .text(tr(title))
                .text_alignment(TextAlignment::Center)
                .text_wrapping(TextWrapping::Wrap)
                .grid_column(i32::try_from(column).expect("weekday column"))
                .into()
        })
        .collect();
    for (index, day) in month.days.iter().enumerate() {
        let slot = usize::from(month.first_weekday) + index;
        let mut content = vec![
            TextBlock::new()
                .text(day.date.day().to_string())
                .font_weight(FontWeight::SEMI_BOLD)
                .into(),
        ];
        if let Some(traffic) = &day.traffic {
            content.push(
                TextBlock::new()
                    .text(format!("↑ {}", unit.format(traffic.upload_bytes)))
                    .font_size(12.0)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
            content.push(
                TextBlock::new()
                    .text(format!("↓ {}", unit.format(traffic.download_bytes)))
                    .font_size(12.0)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
            if traffic.upload_bytes.is_none() || traffic.download_bytes.is_none() {
                content.push(
                    TextBlock::new()
                        .text(format!("Σ {}", unit.format(Some(traffic.total_bytes))))
                        .font_size(12.0)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                );
            }
        } else {
            content.push(
                TextBlock::new()
                    .text(tr("ui.no_records"))
                    .font_size(12.0)
                    .opacity(0.6)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        cells.push(
            Border::new()
                .grid_row(i32::try_from(slot / DAYS_PER_WEEK + 1).expect("calendar row"))
                .grid_column(i32::try_from(slot % DAYS_PER_WEEK).expect("calendar column"))
                .padding(Thickness::uniform(6.0))
                .min_height(90.0)
                .background(ThemeBrush::CardBackground)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(Thickness::uniform(1.0))
                .corner_radius(CornerRadius::uniform(6.0))
                .content(StackPanel::new().spacing(4.0).children(content))
                .into(),
        );
    }
    let week_rows = (usize::from(month.first_weekday) + month.days.len()).div_ceil(DAYS_PER_WEEK);
    StackPanel::new()
        .spacing(12.0)
        .children((
            TextBlock::new()
                .automation_id("history-calendar-month")
                .text(month.days.first().map_or_else(String::new, |day| {
                    format!("{}-{:02}", day.date.year(), day.date.month())
                }))
                .font_size(20.0),
            Grid::new()
                .columns([GridLength::STAR; DAYS_PER_WEEK])
                .rows(vec![GridLength::Auto; week_rows + 1])
                .row_spacing(6.0)
                .column_spacing(6.0)
                .children(cells),
        ))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initial_and_all_dates_are_order_independent() {
        let mut snapshot = super::super::super::native_tests::snapshot();
        let history = Arc::make_mut(snapshot.history.as_mut().unwrap());
        let mut older = history.rows[0].clone();
        let mut newer = older.clone();
        older.date = LocalDate::new(2025, 12, 31).unwrap();
        newer.date = LocalDate::new(2026, 1, 2).unwrap();
        history.rows = vec![newer, older];
        let mut model = History::new(&snapshot);
        assert_eq!(model.start, "2025-12-31");
        assert_eq!(model.end, "2026-01-02");
        model.start.clear();
        model.end.clear();
        model.update(Message::All);
        assert_eq!(model.start, "2025-12-31");
        assert_eq!(model.end, "2026-01-02");
    }
}
