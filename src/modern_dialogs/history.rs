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
        BrowserQuery, BrowserResult, BrowserSettings, Grouping, HistoryBrowser, SortColumn, Unit,
    },
};
const PAGE_SIZE: usize = 366;
#[derive(Clone)]
pub enum Message {
    Start(String),
    End(String),
    Grouping(Option<usize>),
    Unit(Option<usize>),
    Calendar(Option<bool>),
    Sunday(Option<bool>),
    Date(Option<DateTime>),
    Apply,
    All,
    Sort(usize),
    Page(bool),
    Result(u64, Result<BrowserResult, String>),
}
pub struct History {
    settings: BrowserSettings,
    loaded: bool,
    start: String,
    end: String,
    rows: Vec<DailyTraffic>,
    result: Option<Arc<BrowserResult>>,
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
            .first()
            .map_or_else(|| LocalDate::now().to_string(), |row| row.date.to_string());
        let end = rows
            .last()
            .map_or_else(|| LocalDate::now().to_string(), |row| row.date.to_string());
        let loaded = error.is_empty();
        Self {
            loaded,
            settings,
            start,
            end,
            rows,
            result: None,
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
                    .first()
                    .map_or_else(|| LocalDate::now().to_string(), |row| row.date.to_string());
                self.end = self
                    .rows
                    .last()
                    .map_or_else(|| LocalDate::now().to_string(), |row| row.date.to_string());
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
                            self.result = Some(Arc::new(result));
                            if self.loaded {
                                self.error.clear();
                            }
                            self.revision += 1;
                        }
                        Err(error) => self.error = error,
                    }
                }
            }
            Message::Grouping(None) | Message::Unit(None) => {}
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
            self.error = tr("请输入 YYYY-MM-DD 格式的有效起始日期。").into();
            return;
        };
        let Some(end) = LocalDate::parse(&self.end) else {
            self.error = tr("请输入 YYYY-MM-DD 格式的有效结束日期。").into();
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
                    .map(|calendar| calendar.into_result(&query))
            } else {
                browser.query(&query)
            };
            super::Message::History(Message::Result(
                generation,
                result.map_err(|error| error.to_string()),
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
                                .header(tr("起始日期"))
                                .text(&self.start)
                                .on_text_changed(context.callback(|value: std::rc::Rc<str>| {
                                    super::Message::History(Message::Start(value.to_string()))
                                })),
                            TextBox::new()
                                .header(tr("结束日期"))
                                .text(&self.end)
                                .grid_column(1)
                                .on_text_changed(context.callback(|value: std::rc::Rc<str>| {
                                    super::Message::History(Message::End(value.to_string()))
                                })),
                            Button::new()
                                .content(tr("应用范围"))
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Bottom)
                                .on_click(context.message(message(Message::Apply))),
                            Button::new()
                                .content(tr("全部日期"))
                                .grid_column(3)
                                .vertical_alignment(VerticalAlignment::Bottom)
                                .on_click(context.message(message(Message::All))),
                        )),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .children((
                            ComboBox::new()
                                .header(tr("分组"))
                                .items_source([tr("日"), tr("周"), tr("月"), tr("季度"), tr("年")])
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
                                .header(tr("单位"))
                                .items_source(["B", "KiB", "MiB", "GiB"])
                                .selected_index(
                                    [Unit::Bytes, Unit::KiB, Unit::MiB, Unit::GiB]
                                        .iter()
                                        .position(|value| *value == self.settings.unit),
                                )
                                .on_selection_changed(context.callback(|value| {
                                    super::Message::History(Message::Unit(value))
                                })),
                            CheckBox::new()
                                .content(tr("日历视图"))
                                .is_checked(self.settings.calendar)
                                .on_is_checked_changed(context.callback(|value| {
                                    super::Message::History(Message::Calendar(value))
                                })),
                            CheckBox::new()
                                .content(tr("周日为一周首日"))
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
                    .header(tr("选择日期"))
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
            rows.push(
                Grid::new()
                    .columns([GridLength::STAR; 4])
                    .children(
                        ["日期", "上传", "下载", "合计"]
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
            let keys = Arc::clone(&items);
            let source = VirtualSource::new(
                self.revision,
                items.len(),
                move |index| keys[index].label.clone(),
                move |index| {
                    let item = &items[index];
                    Grid::new()
                        .columns([GridLength::STAR; 4])
                        .column_spacing(8.0)
                        .margin(Thickness::xy(8.0, 10.0))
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
                    .content(tr("上一页"))
                    .is_enabled(self.page > 0)
                    .on_click(context.message(super::Message::History(Message::Page(false)))),
                TextBlock::new()
                    .text(format!("{} / {}", self.page + 1, pages))
                    .vertical_alignment(VerticalAlignment::Center),
                Button::new()
                    .content(tr("下一页"))
                    .is_enabled(self.page + 1 < pages)
                    .on_click(context.message(super::Message::History(Message::Page(true)))),
            ))
            .into()
    }
}
