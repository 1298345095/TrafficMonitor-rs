//! Read-only projections of retained activity; UI refresh never admits traffic again.
use super::{
    Border, Button, CheckBox, ComboBox, Command, DialogInput, DialogWindow, Duration, EncodedImage,
    Feature, FontIcon, FontWeight, Grid, GridLength, HorizontalAlignment, Image, ItemsRepeater,
    Orientation, ScrollBarVisibility, ScrollViewer, StackPanel, TextBlock, TextTrimming,
    TextWrapping, ThemeBrush, Thickness, VerticalAlignment, View, ViewContext, VirtualSource,
    forms, info, mpsc, request, tr,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};
use traffic_monitor_rs::{
    display_settings::NetworkUnit,
    geolocation::{GeoCache, GeoLanguage, GeoPaths, GeoResult, GeoSettings, classify},
    process_actions::{Action, ActionOutcome, ActionRequest, ActionTarget, ActionWorker},
    process_details::{
        ProcessDetailsModel, ProcessDetailsRow, ProcessDetailsSettings, ProcessSort,
        format_process_start,
    },
    process_history::{HistoryRange, ProcessHistoryView},
    process_icons::ProcessIconCache,
    process_monitor::{Direction, ProcessIdentity, ProcessMonitorView, Protocol},
    process_ranking::RankedProcess,
    process_signatures::{
        ProcessSignatureCache, SignatureResult, SignatureTarget, signature_group_text,
    },
};
mod projection;
use projection::{RankingProjection, RowsKey, RowsProjection};
#[derive(Clone)]
pub enum Message {
    Range(Option<usize>),
    Sort(Option<usize>),
    Descending(bool),
    Select(String),
    Expand,
    Connections(bool),
    Action(Action),
    Confirm(bool),
}
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent connection visibility, loaded draft, save and action states"
)]
pub struct Process {
    feature: Feature,
    monitor: Option<traffic_monitor_rs::process_monitor::ProcessMonitorHandle>,
    activity: Arc<ProcessDetailsModel>,
    activity_source: Option<Arc<ProcessDetailsModel>>,
    view: Option<Arc<ProcessMonitorView>>,
    rows: Arc<Vec<ProcessDetailsRow>>,
    rows_projection: RowsProjection,
    ranking: RankingProjection,
    settings: ProcessDetailsSettings,
    external_settings: Option<ProcessDetailsSettings>,
    loaded: bool,
    expanded: BTreeSet<String>,
    expanded_revision: u64,
    exit_revision: u64,
    selected: Option<String>,
    range: Option<HistoryRange>,
    connections: bool,
    revision: u64,
    unit: NetworkUnit,
    icons: Option<ProcessIconCache>,
    images: BTreeMap<ProcessIdentity, EncodedImage>,
    signatures: Option<ProcessSignatureCache>,
    geo: Option<GeoCache>,
    geo_database_revision: u64,
    geo_enabled: bool,
    actions: Option<ActionWorker>,
    confirmation: Option<ActionTarget>,
    action_pending: bool,
    status: String,
    error: String,
    save: bool,
    save_reply: Option<mpsc::Receiver<Result<String, String>>>,
    last_query: Instant,
}
impl Process {
    pub fn new(snapshot: &super::super::Snapshot, feature: Feature) -> Self {
        let mut error = String::new();
        let settings = if feature == Feature::Details {
            snapshot
                .root
                .as_deref()
                .map(ProcessDetailsSettings::load)
                .transpose()
                .unwrap_or_else(|e| {
                    error = e.to_string();
                    None
                })
                .unwrap_or_default()
        } else {
            ProcessDetailsSettings::default()
        };
        if feature == Feature::Details
            && let Some(root) = snapshot.root.as_deref()
            && let Err(failure) = GeoSettings::load(root)
        {
            error = failure.to_string();
        }
        let loaded = error.is_empty();
        Self {
            feature,
            external_settings: snapshot.process_settings.clone(),
            loaded,
            monitor: snapshot.monitor.clone(),
            activity: Arc::new(ProcessDetailsModel::default()),
            activity_source: None,
            view: None,
            rows: Arc::new(Vec::new()),
            rows_projection: RowsProjection::default(),
            ranking: RankingProjection::default(),
            settings,
            expanded: BTreeSet::new(),
            expanded_revision: 0,
            exit_revision: 0,
            selected: None,
            range: None,
            connections: true,
            revision: 0,
            unit: snapshot.display.network_unit(),
            icons: None,
            images: BTreeMap::new(),
            signatures: None,
            geo: None,
            geo_database_revision: snapshot.geo_database_revision,
            geo_enabled: snapshot.geo_enabled,
            actions: None,
            confirmation: None,
            action_pending: false,
            status: String::new(),
            error,
            save: false,
            save_reply: None,
            last_query: Instant::now(),
        }
    }
    fn sort(&self) -> (ProcessSort, bool) {
        if self.range.is_some() {
            (self.settings.history_sort, self.settings.history_descending)
        } else {
            (self.settings.sort, self.settings.descending)
        }
    }
    fn selected(&self) -> Option<&ProcessDetailsRow> {
        let key = self.selected.as_ref()?;
        self.rows.iter().find(|row| row_key(row) == *key)
    }
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Range(index) => {
                self.range = index
                    .and_then(|i| i.checked_sub(1))
                    .and_then(|i| HistoryRange::ALL.get(i).copied());
                self.selected = None;
                self.query();
            }
            Message::Sort(Some(index)) => {
                if let Some(sort) = ProcessSort::ALL.get(index) {
                    if self.range.is_some() {
                        self.settings.history_sort = *sort;
                    } else {
                        self.settings.sort = *sort;
                    }
                    self.save = true;
                    self.query();
                }
            }
            Message::Descending(value) => {
                if self.range.is_some() {
                    self.settings.history_descending = value;
                } else {
                    self.settings.descending = value;
                }
                self.save = true;
                self.query();
            }
            Message::Select(key) => {
                self.selected = Some(key);
                self.revision += 1;
            }
            Message::Expand => {
                if let Some(row) = self.selected().filter(|row| row.group) {
                    let key = row.name.to_lowercase();
                    if !self.expanded.remove(&key) {
                        self.expanded.insert(key);
                    }
                    self.expanded_revision = self.expanded_revision.wrapping_add(1);
                }
            }
            Message::Connections(value) => self.connections = value,
            Message::Action(action) => {
                let target = self
                    .selected()
                    .ok_or_else(|| tr("ui.select_a_process_first").to_string())
                    .and_then(|row| ActionTarget::from_row(&self.activity, row));
                match target {
                    Ok(target) => {
                        if matches!(action, Action::Terminate { .. }) {
                            self.confirmation = Some(target);
                        } else {
                            self.submit(action, target);
                        }
                    }
                    Err(error) => self.error = error,
                }
            }
            Message::Confirm(confirm) => {
                if let Some(target) = self.confirmation.take()
                    && confirm
                {
                    self.submit(Action::Terminate { confirmed: true }, target);
                }
            }
            Message::Sort(None) => {}
        }
    }
    fn submit(&mut self, action: Action, target: ActionTarget) {
        if self.feature != Feature::Details || self.range.is_some() {
            return;
        }
        if self.monitor.is_none() {
            self.error = tr("ui.collection_service_disconnected").into();
            return;
        }
        if self.actions.is_none() {
            match ActionWorker::start() {
                Ok(worker) => self.actions = Some(worker),
                Err(error) => {
                    self.error = error.to_string();
                    return;
                }
            }
        }
        if let Some(worker) = &mut self.actions {
            match worker.submit(ActionRequest { action, target }) {
                Ok(()) => {
                    self.action_pending = true;
                    self.error.clear();
                }
                Err(error) => self.error = error,
            }
        }
    }
    fn query(&mut self) {
        if let (Some(monitor), Some(range)) = (&self.monitor, self.range) {
            let (sort, descending) = self.sort();
            monitor.query_history(range, sort, descending);
            self.last_query = Instant::now();
        }
    }
    fn receive_view(&mut self, snapshot: &super::super::Snapshot) {
        let unit = snapshot.display.network_unit();
        if self.unit != unit {
            self.unit = unit;
            self.revision = self.revision.wrapping_add(1);
        }
        let Some(view) = &snapshot.process else {
            return;
        };
        self.view = Some(Arc::clone(view));
        if self.feature == Feature::Ranking {
            self.ranking.refresh(&view.ranking, || {
                [
                    view.ranking.top(Direction::Upload),
                    view.ranking.top(Direction::Download),
                ]
            });
        } else if !self
            .activity_source
            .as_ref()
            .is_some_and(|source| Arc::ptr_eq(source, &view.details))
        {
            // Keep confirmed exits local while replacing only authoritative traffic state.
            Arc::make_mut(&mut self.activity).replace_activity((*view.details).clone());
            self.activity_source = Some(Arc::clone(&view.details));
        }
    }
    /// Whether the published history already satisfies the selected query.
    fn project_rows(&mut self, history: Option<&Arc<ProcessHistoryView>>) -> bool {
        if self.feature != Feature::Details {
            return true;
        }
        let (sort, descending) = self.sort();
        let (rows, matches) = if let Some(range) = self.range {
            let matches = history.is_some_and(|view| {
                view.range == range && view.sort == sort && view.descending == descending
            });
            let key = RowsKey::History {
                source: history.cloned(),
                range,
                sort,
                descending,
            };
            let rows = self.rows_projection.project(key, || {
                history
                    .filter(|_| matches)
                    .map_or_else(Vec::new, |view| view.rows.clone())
            });
            if matches && let Some(error) = history.and_then(|view| view.error.as_ref()) {
                self.error.clone_from(error);
            }
            (rows, matches)
        } else if let Some(source) = &self.activity_source {
            let key = RowsKey::Live {
                source: Arc::clone(source),
                sort,
                descending,
                expanded: self.expanded_revision,
                exits: self.exit_revision,
            };
            (
                self.rows_projection
                    .project(key, || self.activity.rows(sort, descending, &self.expanded)),
                true,
            )
        } else {
            (None, true)
        };
        if let Some(rows) = rows
            && *self.rows != rows
        {
            self.rows = Arc::new(rows);
            self.revision = self.revision.wrapping_add(1);
        }
        matches
    }
    fn confirm_exit(&mut self, identity: &ProcessIdentity) {
        if self.activity.is_exited(identity) {
            return;
        }
        Arc::make_mut(&mut self.activity).mark_exited(identity);
        if self.activity.is_exited(identity) {
            self.exit_revision = self.exit_revision.wrapping_add(1);
        }
    }
    pub fn poll(&mut self, snapshot: &super::super::Snapshot, input: &DialogInput) {
        if self.feature == Feature::Details
            && self.external_settings != snapshot.process_settings
            && !self.save
            && self.save_reply.is_none()
        {
            self.external_settings
                .clone_from(&snapshot.process_settings);
            if let Some(settings) = &snapshot.process_settings {
                self.settings = settings.clone();
                self.loaded = true;
                self.query();
            }
        }
        self.receive_view(snapshot);
        if let Some(result) = self.actions.as_mut().and_then(ActionWorker::poll) {
            self.action_pending = false;
            self.status = result.text();
            if matches!(result.outcome, ActionOutcome::Terminated) {
                self.confirm_exit(&result.request.target.identity);
            }
        }
        let history = self.range.and_then(|_| {
            self.monitor.as_ref().and_then(
                traffic_monitor_rs::process_monitor::ProcessMonitorHandle::history_snapshot,
            )
        });
        if !self.project_rows(history.as_ref())
            && self.last_query.elapsed() >= Duration::from_secs(2)
        {
            // A full worker queue may reject a query; retry until its publication acknowledges it.
            // Matched queries keep refreshing on the worker's clock without another UI command.
            self.query();
        }
        self.refresh_metadata(snapshot);
        if let Some(result) = self.save_reply.as_ref().and_then(|r| r.try_recv().ok()) {
            self.save_reply = None;
            if let Err(error) = result {
                self.error = error;
            }
        }
        if self.loaded && self.save && self.save_reply.is_none() && snapshot.root.is_some() {
            self.save = false;
            self.save_reply = Some(request(
                input,
                Command::DetailsSettings(self.settings.clone()),
            ));
        }
    }
    fn refresh_metadata(&mut self, snapshot: &super::super::Snapshot) {
        self.refresh_icons();
        if self.feature != Feature::Details {
            return;
        }
        let selected = self.selected().cloned();
        let targets: Vec<_> = selected.as_ref().map_or_else(Vec::new, |row| {
            self.activity
                .members(row)
                .into_iter()
                .filter(|identity| identity.started_at_100ns.is_some())
                .filter_map(|identity| {
                    let path = self
                        .activity
                        .connection_details(&identity)?
                        .path
                        .as_ref()?
                        .into();
                    Some(SignatureTarget { identity, path })
                })
                .collect()
        });
        if self.signatures.is_none() && self.monitor.is_some() && !targets.is_empty() {
            match ProcessSignatureCache::start() {
                Ok(cache) => self.signatures = Some(cache),
                Err(error) => self.error = error.to_string(),
            }
        }
        if let Some(cache) = &mut self.signatures {
            cache.refresh(&targets, Instant::now());
        }

        let addresses: Vec<_> = if self.connections && self.range.is_none() {
            selected
                .as_ref()
                .and_then(|row| row.identity.as_ref())
                .and_then(|id| self.activity.connection_details(id))
                .map_or_else(Vec::new, |details| {
                    details
                        .rows
                        .iter()
                        .filter_map(|row| row.remote.map(|remote| remote.ip()))
                        .collect()
                })
        } else {
            Vec::new()
        };
        self.geo_enabled = snapshot.geo_enabled;
        if self.geo.is_none()
            && self.geo_enabled
            && addresses.iter().any(|address| classify(*address).is_none())
            && let Some(root) = snapshot.root.as_deref()
        {
            match GeoCache::start(GeoPaths::in_root(root), true) {
                Ok(cache) => {
                    self.geo = Some(cache);
                    self.geo_database_revision = snapshot.geo_database_revision;
                }
                Err(error) => self.error = error.to_string(),
            }
        }
        if let Some(cache) = &mut self.geo {
            if self.geo_database_revision != snapshot.geo_database_revision {
                if let Some(root) = snapshot.root.as_deref() {
                    cache.reload(GeoPaths::in_root(root));
                }
                self.geo_database_revision = snapshot.geo_database_revision;
            }
            cache.set_enabled(self.geo_enabled);
            cache.refresh(&addresses);
        }
    }
    fn refresh_icons(&mut self) {
        let targets: Vec<_> = if self.feature == Feature::Ranking {
            [Direction::Upload, Direction::Download]
                .into_iter()
                .flat_map(|direction| {
                    self.ranking
                        .rows(direction)
                        .iter()
                        .map(|p| p.identity.clone())
                })
                .collect()
        } else {
            self.rows
                .iter()
                .filter_map(|row| row.identity.clone())
                .take(512)
                .collect()
        };
        let current: BTreeSet<_> = targets.iter().cloned().collect();
        self.images.retain(|key, _| current.contains(key));
        if self.icons.is_none() && self.monitor.is_some() && !targets.is_empty() {
            match ProcessIconCache::start() {
                Ok(worker) => self.icons = Some(worker),
                Err(error) => self.error = error.to_string(),
            }
        }
        if let Some(worker) = &mut self.icons {
            worker.poll();
            for identity in targets {
                if self.images.contains_key(&identity) {
                    continue;
                }
                if let Some(icon) = worker.icon(&identity) {
                    match super::icons::encode(icon) {
                        Ok(image) => {
                            self.images.insert(identity.clone(), image);
                            self.revision += 1;
                        }
                        Err(error) => self.error = error.to_string(),
                    }
                } else if !worker.resolved(&identity) {
                    worker.request(&identity);
                }
            }
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "the virtual process table and selected-member pane share one projection"
    )]
    pub fn view(
        &self,
        feature: Feature,
        snapshot: &super::super::Snapshot,
        context: &ViewContext<DialogWindow>,
    ) -> View {
        if feature == Feature::Ranking {
            return ScrollViewer::new()
                .automation_id("feature-scroller")
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                .content(self.ranking(snapshot, context))
                .into();
        }
        let (sort, descending) = self.sort();
        let mut body = vec![
            info(&self.error, true),
            info(&self.status, false),
            info(
                self.view
                    .as_ref()
                    .map_or(tr("ui.collection_service_disconnected"), |v| {
                        v.text.as_str()
                    }),
                false,
            ),
        ];
        body.push(
            super::super::card(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        ComboBox::new()
                            .header(tr("ui.time_range"))
                            .items_source(
                                [
                                    "ui.live",
                                    "ui.today",
                                    "ui.yesterday",
                                    "ui.3_days",
                                    "ui.7_days",
                                    "ui.30_days",
                                ]
                                .map(tr),
                            )
                            .selected_index(
                                self.range
                                    .and_then(|r| HistoryRange::ALL.iter().position(|v| *v == r))
                                    .map_or(0, |i| i + 1),
                            )
                            .on_selection_changed(
                                context.callback(|v| super::Message::Process(Message::Range(v))),
                            ),
                        ComboBox::new()
                            .header(tr("ui.sort_by"))
                            .grid_column(1)
                            .items_source(
                                [
                                    "ui.process",
                                    "PID",
                                    "ui.start_time",
                                    "ui.upload_rate",
                                    "ui.download_rate",
                                    "ui.total_uploaded",
                                    "ui.total_downloaded",
                                ]
                                .map(tr),
                            )
                            .selected_index(ProcessSort::ALL.iter().position(|v| *v == sort))
                            .on_selection_changed(
                                context.callback(|v| super::Message::Process(Message::Sort(v))),
                            ),
                        CheckBox::new()
                            .grid_column(2)
                            .vertical_alignment(VerticalAlignment::Bottom)
                            .content(tr("ui.descending"))
                            .is_checked(descending)
                            .on_is_checked_changed(context.callback(|v| {
                                super::Message::Process(Message::Descending(v == Some(true)))
                            })),
                    )),
            )
            .into(),
        );
        let select = context.callback(|key| super::Message::Process(Message::Select(key)));
        let rows = Arc::clone(&self.rows);
        let keys = Arc::clone(&rows);
        let images = self.images.clone();
        let selected = self.selected.clone();
        let unit = self.unit;
        let source = VirtualSource::new(
            self.revision,
            rows.len(),
            move |i| row_key(&keys[i]),
            move |i| {
                let row = &rows[i];
                let key = row_key(row);
                let callback = select.clone();
                let chosen = selected.as_ref() == Some(&key);
                let title = if row.group {
                    format!("▸ {} ({})", row.name, row.count)
                } else {
                    row.name.clone()
                };
                let cells = Grid::new()
                    .columns([
                        GridLength::Star(2.4),
                        GridLength::STAR,
                        GridLength::STAR,
                        GridLength::STAR,
                        GridLength::STAR,
                    ])
                    .column_spacing(10.0)
                    .children((
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .margin(Thickness::new(
                                if row.child { 20.0 } else { 0.0 },
                                0.0,
                                0.0,
                                0.0,
                            ))
                            .children((
                                process_image(row.identity.as_ref().and_then(|id| images.get(id))),
                                TextBlock::new()
                                    .text(title)
                                    .text_trimming(TextTrimming::CharacterEllipsis)
                                    .max_width(230.0),
                            )),
                        TextBlock::new()
                            .grid_column(1)
                            .text(rate(row.upload_rate, unit)),
                        TextBlock::new()
                            .grid_column(2)
                            .text(rate(row.download_rate, unit)),
                        TextBlock::new()
                            .grid_column(3)
                            .text(bytes(row.upload_total)),
                        TextBlock::new()
                            .grid_column(4)
                            .text(bytes(row.download_total)),
                    ));
                Button::new()
                    .automation_id(format!("process-{key}"))
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .background(if chosen {
                        ThemeBrush::CardStroke
                    } else {
                        ThemeBrush::CardBackground
                    })
                    .content(cells)
                    .on_click(move || callback.call(key.clone()))
            },
        );
        let mut list = Vec::new();
        list.push(
            Grid::new()
                .columns([
                    GridLength::Star(2.4),
                    GridLength::STAR,
                    GridLength::STAR,
                    GridLength::STAR,
                    GridLength::STAR,
                ])
                .column_spacing(10.0)
                .children(
                    [
                        "ui.process",
                        "ui.upload_rate",
                        "ui.download_rate",
                        "ui.total_uploaded",
                        "ui.total_downloaded",
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| {
                        TextBlock::new()
                            .text(tr(s))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .text_wrapping(TextWrapping::Wrap)
                            .grid_column(i32::try_from(i).expect("fixed table columns"))
                            .into()
                    })
                    .collect::<Vec<_>>(),
                )
                .into(),
        );
        list.push(ItemsRepeater::new().virtual_source(source).into());
        if self.rows.is_empty() {
            list.push(info(tr("ui.no_process_data_in_this_range"), false));
        }
        let mut panel = vec![self.selected().map_or_else(
            || {
                info(
                    tr("ui.select_a_process_to_view_its_identity_connections_and_actions"),
                    false,
                )
            },
            |row| self.selection(row, context),
        )];
        if let Some(target) = &self.confirmation {
            panel.push(forms::section(
                "ui.confirm_ending_the_process",
                vec![
                    TextBlock::new()
                        .text(format!(
                            "{} · PID {} · {}\n{}",
                            target.identity.name,
                            target.identity.pid,
                            format_process_start(target.identity.started_at_100ns),
                            tr("ui.ending_the_process_may_lose_unsaved_data_continue")
                        ))
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children((
                            Button::new().content(tr("ui.end_process")).on_click(
                                context.message(super::Message::Process(Message::Confirm(true))),
                            ),
                            Button::new().content(tr("ui.cancel")).on_click(
                                context.message(super::Message::Process(Message::Confirm(false))),
                            ),
                        ))
                        .into(),
                ],
            ));
        }
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .row_spacing(16.0)
            .children((
                StackPanel::new().spacing(12.0).children(body),
                Grid::new()
                    .grid_row(1)
                    .columns([GridLength::STAR, GridLength::Pixel(300.0)])
                    .column_spacing(16.0)
                    .children((
                        ScrollViewer::new()
                            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .content(StackPanel::new().spacing(4.0).children(list)),
                        ScrollViewer::new()
                            .automation_id("selection-scroller")
                            .grid_column(1)
                            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .content(StackPanel::new().spacing(12.0).children(panel)),
                    )),
            ))
            .into()
    }
    #[allow(
        clippy::too_many_lines,
        reason = "selected identity, actions, signature and connections form one detail pane"
    )]
    fn selection(&self, row: &ProcessDetailsRow, context: &ViewContext<DialogWindow>) -> View {
        let mut body = vec![];
        if row.group {
            body.push(
                Button::new()
                    .content(tr("ui.expand_collapse_processes_with_the_same_name"))
                    .automation_id("process-expand")
                    .on_click(context.message(super::Message::Process(Message::Expand)))
                    .into(),
            );
        }
        if let Some(identity) = &row.identity {
            body.push(
                TextBlock::new()
                    .text(format!(
                        "PID {} · {}\n{}",
                        identity.pid,
                        format_process_start(identity.started_at_100ns),
                        if row.active {
                            tr("ui.running")
                        } else {
                            tr("ui.exited_or_currently_inactive")
                        }
                    ))
                    .is_text_selection_enabled(true)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
            let mut actions = vec![];
            for action in [
                Action::LocateFile,
                Action::Properties,
                Action::Terminate { confirmed: false },
            ] {
                actions.push(
                    Button::new()
                        .content(action.label())
                        .is_enabled(!self.action_pending && self.range.is_none())
                        .on_click(context.message(super::Message::Process(Message::Action(action))))
                        .into(),
                );
            }
            body.push(
                StackPanel::new()
                    .orientation(Orientation::Vertical)
                    .spacing(8.0)
                    .children(actions)
                    .into(),
            );
            if self.range.is_none() {
                body.push(
                    CheckBox::new()
                        .content(tr("ui.connections"))
                        .is_checked(self.connections)
                        .on_is_checked_changed(context.callback(|v| {
                            super::Message::Process(Message::Connections(v == Some(true)))
                        }))
                        .into(),
                );
                if self.connections {
                    body.push(
                        TextBlock::new()
                            .text(self.activity.connection_message(identity))
                            .text_wrapping(TextWrapping::Wrap)
                            .into(),
                    );
                    if let Some(details) = self.activity.connection_details(identity) {
                        if let Some(path) = &details.path {
                            body.push(
                                TextBlock::new()
                                    .text(path)
                                    .text_wrapping(TextWrapping::Wrap)
                                    .is_text_selection_enabled(true)
                                    .into(),
                            );
                        }
                        for connection in &details.rows {
                            let protocol = match connection.protocol {
                                Protocol::Tcp => "TCP",
                                Protocol::Udp => "UDP",
                            };
                            let family = if connection.local.is_ipv4() {
                                "IPv4"
                            } else {
                                "IPv6"
                            };
                            let geo = connection
                                .remote
                                .map_or_else(String::new, |remote| self.geo_text(remote.ip()));
                            body.push(
                                TextBlock::new()
                                    .text(format!(
                                        "{protocol}/{family}  {} → {}  {}  {geo}",
                                        connection.local_text(),
                                        connection.remote_text(),
                                        connection.state_text()
                                    ))
                                    .text_wrapping(TextWrapping::Wrap)
                                    .is_text_selection_enabled(true)
                                    .into(),
                            );
                        }
                    }
                }
            }
        }
        let results = self
            .activity
            .members(row)
            .into_iter()
            .map(|identity| {
                self.activity
                    .connection_details(&identity)
                    .and_then(|details| details.path.as_ref())
                    .map_or(
                        SignatureResult::Unavailable {
                            operation: tr("ui.path_unavailable").into(),
                            status: None,
                        },
                        |path| {
                            self.signatures
                                .as_ref()
                                .map_or(SignatureResult::Pending, |cache| {
                                    cache.result(&SignatureTarget {
                                        identity: identity.clone(),
                                        path: path.into(),
                                    })
                                })
                        },
                    )
            })
            .collect::<Vec<_>>();
        if !results.is_empty() {
            body.push(
                TextBlock::new()
                    .text(signature_group_text(&results))
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        forms::section("ui.selected_process", body)
    }
    fn geo_text(&self, address: std::net::IpAddr) -> String {
        if !self.geo_enabled {
            return String::new();
        }
        let result = self.geo.as_ref().map_or_else(
            || classify(address).map_or(GeoResult::Pending, GeoResult::Special),
            |cache| cache.result(address),
        );
        result.text(if traffic_monitor_rs::localization::is_chinese() {
            GeoLanguage::Chinese
        } else {
            GeoLanguage::English
        })
    }
    fn ranking(
        &self,
        snapshot: &super::super::Snapshot,
        context: &ViewContext<DialogWindow>,
    ) -> View {
        let mut columns = vec![];
        for (column, direction) in [Direction::Upload, Direction::Download]
            .into_iter()
            .enumerate()
        {
            let mut rows = vec![];
            if self.view.is_some() {
                for (i, item) in self.ranking.rows(direction).iter().enumerate() {
                    rows.push(ranking_row(
                        i + 1,
                        column,
                        item,
                        &snapshot.display.network_unit().format(item.rate(direction)),
                        self.images.get(&item.identity),
                    ));
                }
            }
            columns.push(
                StackPanel::new()
                    .grid_column(i32::try_from(column).expect("two directions"))
                    .spacing(8.0)
                    .children((
                        TextBlock::new()
                            .text(tr(if direction == Direction::Upload {
                                "ui.top_5_uploads"
                            } else {
                                "ui.top_5_downloads"
                            }))
                            .font_size(18.0)
                            .font_weight(FontWeight::SEMI_BOLD),
                        Border::new()
                            .background(ThemeBrush::CardBackground)
                            .border_brush(ThemeBrush::CardStroke)
                            .border_thickness(1.0)
                            .corner_radius(8.0)
                            .content(StackPanel::new().children(rows)),
                    ))
                    .into(),
            );
        }
        let mut body = vec![info(
            self.view
                .as_ref()
                .map_or(tr("ui.collection_service_disconnected"), |v| {
                    v.text.as_str()
                }),
            false,
        )];
        if !self.error.is_empty() {
            body.push(info(&self.error, true));
        }
        body.extend([
            Grid::new()
                .columns([GridLength::STAR; 2])
                .column_spacing(16.0)
                .children(columns)
                .into(),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    Button::new()
                        .content(tr("ui.live_process_details_2"))
                        .on_click(context.message(super::Message::Open(Feature::Details))),
                    Button::new()
                        .content(tr("ui.ranking_settings"))
                        .on_click(context.message(super::Message::Open(Feature::RankingOptions))),
                ))
                .into(),
        ]);
        StackPanel::new().spacing(12.0).children(body).into()
    }
}

fn ranking_row(
    rank: usize,
    column: usize,
    item: &RankedProcess,
    rate: &str,
    image: Option<&EncodedImage>,
) -> View {
    let id = format!("ranking-{column}-{}", item.identity.pid);
    Border::new()
        .padding(Thickness::xy(10.0, 6.0))
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::new(
            0.0,
            if rank == 1 { 0.0 } else { 1.0 },
            0.0,
            0.0,
        ))
        .content(
            Grid::new()
                .columns([
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::STAR,
                    GridLength::Auto,
                ])
                .column_spacing(8.0)
                .children((
                    TextBlock::new()
                        .text(rank.to_string())
                        .width(16.0)
                        .opacity(0.65)
                        .vertical_alignment(VerticalAlignment::Center),
                    Border::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(process_image(image)),
                    StackPanel::new().grid_column(2).children((
                        TextBlock::new()
                            .automation_id(format!("{id}-name"))
                            .text(&item.identity.name)
                            .font_size(14.0)
                            .text_trimming(TextTrimming::CharacterEllipsis),
                        TextBlock::new()
                            .automation_id(format!("{id}-pid"))
                            .text(format!("PID {}", item.identity.pid))
                            .font_size(12.0)
                            .opacity(0.65),
                    )),
                    TextBlock::new()
                        .grid_column(3)
                        .automation_id(format!("{id}-rate"))
                        .text(rate)
                        .font_size(16.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .vertical_alignment(VerticalAlignment::Center),
                )),
        )
        .into()
}
fn row_key(row: &ProcessDetailsRow) -> String {
    row.identity.as_ref().map_or_else(
        || format!("group:{}", row.name.to_lowercase()),
        |id| format!("{}:{:?}:{}", id.pid, id.started_at_100ns, id.name),
    )
}
fn rate(value: Option<f64>, unit: traffic_monitor_rs::display_settings::NetworkUnit) -> String {
    value.map_or_else(|| tr("ui.unavailable").into(), |v| unit.format(v))
}
fn bytes(value: u64) -> String {
    traffic_monitor_rs::history_browser::Unit::MiB.format(Some(u128::from(value)))
}
fn process_image(source: Option<&EncodedImage>) -> View {
    if let Some(source) = source {
        Image::new()
            .source_data(source.clone())
            .width(20.0)
            .height(20.0)
            .into()
    } else {
        FontIcon::new()
            .glyph("\u{E8A5}")
            .font_size(18.0)
            .width(20.0)
            .height(20.0)
            .into()
    }
}

#[cfg(test)]
mod projection_tests;

#[cfg(test)]
mod tests {
    use super::{Action, Arc, BTreeSet, Feature, Message, Process, ProcessSort, row_key};

    #[test]
    fn opening_ranking_or_unselected_details_leaves_metadata_workers_unstarted() {
        let root = std::env::temp_dir().join(format!(
            "tm-process-lazy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut snapshot = super::super::super::native_tests::snapshot();
        snapshot.root = Some(root.clone());
        snapshot.geo_enabled = true;
        // A retired real handle preserves the constructor's Some(monitor) boundary
        // without requesting collection or attaching a view to live service data.
        let controller = traffic_monitor_rs::process_monitor::ProcessMonitorController::start();
        let monitor = controller.handle();
        monitor.shutdown(traffic_monitor_rs::process_monitor::CollectionStopReason::UserExit);
        snapshot.monitor = Some(monitor);
        for feature in [Feature::Ranking, Feature::Details] {
            let mut model = Process::new(&snapshot, feature);
            model.refresh_metadata(&snapshot);
            assert!(model.icons.is_none());
            assert!(model.signatures.is_none());
            assert!(model.geo.is_none());
            assert!(model.actions.is_none());
        }
        let mut model = Process::new(&snapshot, Feature::Details);
        model.geo_enabled = true;
        assert_eq!(model.geo_text("127.0.0.1".parse().unwrap()), "-");
        assert!(
            model.geo.is_none(),
            "local addresses do not require a database owner"
        );
        drop(model);
        drop(snapshot);
        drop(controller);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn geolocation_progress_keeps_loaded_database_until_its_revision_changes() {
        use std::{
            sync::atomic::{AtomicUsize, Ordering},
            time::{Duration, Instant, SystemTime, UNIX_EPOCH},
        };
        use traffic_monitor_rs::geolocation::{
            GeoCache, GeoDatabase, GeoPaths, GeoResult,
            update::{GeoUpdateStatus, UpdatePhase},
        };
        let root = std::env::temp_dir().join(format!(
            "tm-process-geolocation-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut snapshot = super::super::super::native_tests::snapshot();
        snapshot.root = Some(root.clone());
        snapshot.geo_enabled = true;
        let mut model = Process::new(&snapshot, Feature::Details);
        let loads = Arc::new(AtomicUsize::new(0));
        let loaded = Arc::clone(&loads);
        model.geo = Some(
            GeoCache::with_loader(GeoPaths::in_root(&root), true, move |paths| {
                loaded.fetch_add(1, Ordering::Relaxed);
                GeoDatabase::load(paths)
            })
            .unwrap(),
        );
        let finish_query = |model: &mut Process| {
            let address = "8.8.8.8".parse().unwrap();
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                let cache = model.geo.as_mut().unwrap();
                cache.refresh(&[address]);
                if cache.result(address) != GeoResult::Pending {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "local database query did not finish"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        model.refresh_metadata(&snapshot);
        finish_query(&mut model);
        assert_eq!(loads.load(Ordering::Relaxed), 1);
        for phase in [
            UpdatePhase::Checking,
            UpdatePhase::Downloading,
            UpdatePhase::Failed,
        ] {
            let status = snapshot.geo.get_or_insert_with(GeoUpdateStatus::default);
            status.ipv4.phase = phase;
            model.refresh_metadata(&snapshot);
            finish_query(&mut model);
            assert_eq!(loads.load(Ordering::Relaxed), 1);
        }
        snapshot.geo_database_revision += 1;
        model.refresh_metadata(&snapshot);
        finish_query(&mut model);
        assert_eq!(loads.load(Ordering::Relaxed), 2);
        snapshot.geo_enabled = false;
        model.refresh_metadata(&snapshot);
        assert_eq!(model.geo_text("8.8.8.8".parse().unwrap()), "");
        drop(model);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn termination_confirmation_retains_the_explicit_member_when_selection_changes() {
        let snapshot = super::super::super::native_tests::snapshot();
        let mut model = Process::new(&snapshot, Feature::Details);
        model.activity = Arc::clone(&snapshot.process.unwrap().details);
        model.rows = Arc::new(model.activity.rows(
            ProcessSort::Pid,
            false,
            &BTreeSet::from(["worker.exe".into()]),
        ));
        let first = model
            .rows
            .iter()
            .find(|row| row.identity.as_ref().is_some_and(|id| id.pid == 900_001))
            .unwrap();
        let identity = first.identity.clone().unwrap();
        let first = row_key(first);
        let second = row_key(
            model
                .rows
                .iter()
                .find(|row| row.identity.as_ref().is_some_and(|id| id.pid == 900_002))
                .unwrap(),
        );
        model.update(Message::Select(first));
        model.update(Message::Action(Action::Terminate { confirmed: false }));
        assert!(
            model.actions.is_none(),
            "confirmation does not start an action worker"
        );
        model.update(Message::Select(second));
        assert_eq!(model.confirmation.as_ref().unwrap().identity, identity);
        model.update(Message::Confirm(false));
        assert!(model.confirmation.is_none());
        assert!(!model.action_pending);
        assert!(model.actions.is_none());
    }
}
