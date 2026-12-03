//! Cache UI projections by immutable publication and the local choices that shape their rows.
use std::sync::Arc;
use traffic_monitor_rs::{
    process_details::{ProcessDetailsModel, ProcessDetailsRow, ProcessSort},
    process_history::{HistoryRange, ProcessHistoryView},
    process_monitor::Direction,
    process_ranking::{ProcessRanking, RankedProcess},
};

#[derive(Clone)]
pub(super) enum RowsKey {
    Live {
        source: Arc<ProcessDetailsModel>,
        sort: ProcessSort,
        descending: bool,
        expanded: u64,
        exits: u64,
    },
    History {
        source: Option<Arc<ProcessHistoryView>>,
        range: HistoryRange,
        sort: ProcessSort,
        descending: bool,
    },
}
impl RowsKey {
    fn matches(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Live {
                    source,
                    sort,
                    descending,
                    expanded,
                    exits,
                },
                Self::Live {
                    source: next_source,
                    sort: next_sort,
                    descending: next_descending,
                    expanded: next_expanded,
                    exits: next_exits,
                },
            ) => {
                Arc::ptr_eq(source, next_source)
                    && (sort, descending, expanded, exits)
                        == (next_sort, next_descending, next_expanded, next_exits)
            }
            (
                Self::History {
                    source,
                    range,
                    sort,
                    descending,
                },
                Self::History {
                    source: next_source,
                    range: next_range,
                    sort: next_sort,
                    descending: next_descending,
                },
            ) => {
                let same_source = match (source, next_source) {
                    (Some(source), Some(next)) => Arc::ptr_eq(source, next),
                    (None, None) => true,
                    _ => false,
                };
                same_source
                    && (range, sort, descending) == (next_range, next_sort, next_descending)
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub(super) struct RowsProjection {
    key: Option<RowsKey>,
}
impl RowsProjection {
    pub(super) fn project(
        &mut self,
        key: RowsKey,
        project: impl FnOnce() -> Vec<ProcessDetailsRow>,
    ) -> Option<Vec<ProcessDetailsRow>> {
        if self
            .key
            .as_ref()
            .is_some_and(|previous| previous.matches(&key))
        {
            return None;
        }
        let rows = project();
        self.key = Some(key);
        Some(rows)
    }
}

#[derive(Default)]
pub(super) struct RankingProjection {
    source: Option<Arc<ProcessRanking>>,
    rows: [Vec<RankedProcess>; 2],
}
impl RankingProjection {
    pub(super) fn refresh(
        &mut self,
        source: &Arc<ProcessRanking>,
        project: impl FnOnce() -> [Vec<RankedProcess>; 2],
    ) {
        if self
            .source
            .as_ref()
            .is_some_and(|previous| Arc::ptr_eq(previous, source))
        {
            return;
        }
        self.rows = project();
        self.source = Some(Arc::clone(source));
    }

    pub(super) fn rows(&self, direction: Direction) -> &[RankedProcess] {
        &self.rows[match direction {
            Direction::Upload => 0,
            Direction::Download => 1,
        }]
    }
}

#[cfg(test)]
mod tests;
