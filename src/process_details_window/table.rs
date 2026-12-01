//! Process-table selection and prepared cells, independent of native controls.
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
};
use traffic_monitor_rs::{
    localization as l10n,
    process_details::{
        ProcessDetailsModel, ProcessDetailsRow, ProcessDetailsSettings, ProcessSort,
        format_process_start,
    },
    process_history::{HistoryRange, ProcessHistoryView},
    process_monitor::ProcessIdentity,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TableQuery {
    pub history: Option<HistoryRange>,
    pub sort: ProcessSort,
    pub descending: bool,
}

impl TableQuery {
    pub fn new(settings: &ProcessDetailsSettings, history: Option<HistoryRange>) -> Self {
        let (sort, descending) = if history.is_some() {
            (settings.history_sort, settings.history_descending)
        } else {
            (settings.sort, settings.descending)
        };
        Self {
            history,
            sort,
            descending,
        }
    }

    pub fn select_sort(self, settings: &mut ProcessDetailsSettings, sort: ProcessSort) {
        let descending = self.sort == sort && !self.descending;
        if self.history.is_some() {
            settings.history_sort = sort;
            settings.history_descending = descending;
        } else {
            settings.sort = sort;
            settings.descending = descending;
        }
    }
}

pub(super) struct SelectedRows {
    pub rows: Vec<ProcessDetailsRow>,
    pub request_history: bool,
}

/// A stale history reply never becomes the rows for a newly selected range or sort.
pub(super) fn select_rows(
    query: TableQuery,
    model: &ProcessDetailsModel,
    expanded: &BTreeSet<String>,
    history: Option<&ProcessHistoryView>,
) -> SelectedRows {
    if let Some(range) = query.history {
        let matching = history.filter(|view| {
            view.range == range && view.sort == query.sort && view.descending == query.descending
        });
        SelectedRows {
            rows: matching.map_or_else(Vec::new, |view| view.rows.clone()),
            request_history: matching.is_none(),
        }
    } else {
        SelectedRows {
            rows: model.rows(query.sort, query.descending, expanded),
            request_history: false,
        }
    }
}

pub(super) struct TableProjection {
    query: TableQuery,
    rows: Vec<ProcessDetailsRow>,
    cells: Vec<[String; 10]>,
}

impl TableProjection {
    pub fn new(
        query: TableQuery,
        rows: Vec<ProcessDetailsRow>,
        model: &ProcessDetailsModel,
        expanded: &BTreeSet<String>,
        signatures: &[String],
    ) -> Self {
        let cells = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                std::array::from_fn(|column| {
                    if query.history.is_some() && matches!(column, 2 | 7 | 8 | 9) {
                        return if column == 7 {
                            l10n::text("ui.history").into()
                        } else {
                            "—".into()
                        };
                    }
                    if column == 9 {
                        return signatures
                            .get(index)
                            .cloned()
                            .unwrap_or_else(|| l10n::text("ui.pending").into());
                    }
                    if column == 7
                        && row
                            .identity
                            .as_ref()
                            .is_some_and(|identity| model.is_exited(identity))
                    {
                        return l10n::text("ui.exited_cumulative_traffic_retained").into();
                    }
                    cell(row, column, expanded.contains(&row.name.to_lowercase()))
                })
            })
            .collect();
        Self { query, rows, cells }
    }
}

pub(super) struct TableUpdate {
    pub count: usize,
    pub count_changed: bool,
    pub cells_changed: bool,
    pub headers_changed: bool,
    pub query: TableQuery,
}

pub(super) enum RowActivation {
    Group,
    Process(Option<ProcessIdentity>),
}

#[derive(Default)]
pub(super) struct ProcessTable {
    pub history_range: Cell<Option<HistoryRange>>,
    pub expanded: RefCell<BTreeSet<String>>,
    current: RefCell<Option<TableProjection>>,
}

impl ProcessTable {
    /// Update identities and precise rates even when their rounded display stays unchanged.
    pub fn replace(&self, projection: TableProjection) -> TableUpdate {
        let mut current = self.current.borrow_mut();
        let update = TableUpdate {
            count: projection.rows.len(),
            count_changed: current.as_ref().map_or(0, |old| old.rows.len())
                != projection.rows.len(),
            cells_changed: current
                .as_ref()
                .map_or(!projection.cells.is_empty(), |old| {
                    old.cells != projection.cells
                }),
            headers_changed: current.as_ref().is_none_or(|old| {
                old.query.history.is_some() != projection.query.history.is_some()
                    || old.query.sort != projection.query.sort
                    || old.query.descending != projection.query.descending
            }),
            query: projection.query,
        };
        *current = Some(projection);
        update
    }

    pub fn row(&self, index: i32) -> Option<ProcessDetailsRow> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.current.borrow().as_ref()?.rows.get(index).cloned())
    }

    pub fn text(&self, row: i32, column: i32) -> Option<String> {
        let (row, column) = usize::try_from(row)
            .ok()
            .zip(usize::try_from(column).ok())?;
        self.current
            .borrow()
            .as_ref()?
            .cells
            .get(row)?
            .get(column)
            .cloned()
    }

    pub fn activate(&self, index: i32) -> Option<RowActivation> {
        if self.history_range.get().is_some() {
            return None;
        }
        let row = self.row(index)?;
        if row.group {
            let key = row.name.to_lowercase();
            let mut expanded = self.expanded.borrow_mut();
            if !expanded.remove(&key) {
                expanded.insert(key);
            }
            Some(RowActivation::Group)
        } else {
            Some(RowActivation::Process(row.identity))
        }
    }
}

fn cell(row: &ProcessDetailsRow, column: usize, expanded: bool) -> String {
    match column {
        0 => {
            if row.group {
                format!(
                    "{} {} ({})",
                    if expanded { "▼" } else { "▶" },
                    row.name,
                    row.count
                )
            } else if row.child {
                format!("    {}", row.name)
            } else {
                row.name.clone()
            }
        }
        1 => row
            .identity
            .as_ref()
            .map_or_else(|| "—".into(), |identity| identity.pid.to_string()),
        2 => row.identity.as_ref().map_or_else(
            || l10n::text("ui.multiple_processes").into(),
            |identity| format_process_start(identity.started_at_100ns),
        ),
        3 => row.upload_rate.map_or_else(
            || l10n::text("ui.unavailable").into(),
            |rate| format!("{rate:.0}"),
        ),
        4 => row.download_rate.map_or_else(
            || l10n::text("ui.unavailable").into(),
            |rate| format!("{rate:.0}"),
        ),
        5 => row.upload_total.to_string(),
        6 => row.download_total.to_string(),
        8 => row.connection_count.map_or_else(
            || l10n::text("ui.unavailable").into(),
            |count| count.to_string(),
        ),
        _ => l10n::text(
            if row
                .identity
                .as_ref()
                .is_some_and(|identity| identity.started_at_100ns.is_none())
            {
                "ui.incomplete_identity_current_interval_only"
            } else if row.upload_rate.is_none() {
                "ui.sampling_unavailable_record_retained"
            } else if row.active {
                "ui.traffic_in_this_interval"
            } else {
                "ui.no_traffic_this_interval_record_retained"
            },
        )
        .into(),
    }
}
