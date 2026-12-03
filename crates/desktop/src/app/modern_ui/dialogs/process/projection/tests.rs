use super::*;
use std::cell::Cell;

fn live(
    source: &Arc<ProcessDetailsModel>,
    sort: ProcessSort,
    descending: bool,
    expanded: u64,
    exits: u64,
) -> RowsKey {
    RowsKey::Live {
        source: Arc::clone(source),
        sort,
        descending,
        expanded,
        exits,
    }
}

#[test]
fn live_projection_skips_work_until_source_or_local_ordering_changes() {
    let source = Arc::new(ProcessDetailsModel::default());
    let replacement = Arc::new((*source).clone());
    let mut projection = RowsProjection::default();
    let calls = Cell::new(0);
    for key in [
        live(&source, ProcessSort::Upload, true, 0, 0),
        live(&source, ProcessSort::Name, true, 0, 0),
        live(&source, ProcessSort::Name, false, 0, 0),
        live(&source, ProcessSort::Name, false, 1, 0),
        live(&source, ProcessSort::Name, false, 1, 1),
        live(&replacement, ProcessSort::Name, false, 1, 1),
    ] {
        assert!(
            projection
                .project(key.clone(), || {
                    calls.set(calls.get() + 1);
                    Vec::new()
                })
                .is_some()
        );
        assert!(
            projection
                .project(key, || panic!(
                    "unchanged activity was regrouped and sorted"
                ))
                .is_none()
        );
    }
    assert_eq!(calls.get(), 6);
}

fn history(
    source: Option<&Arc<ProcessHistoryView>>,
    range: HistoryRange,
    sort: ProcessSort,
    descending: bool,
) -> RowsKey {
    RowsKey::History {
        source: source.cloned(),
        range,
        sort,
        descending,
    }
}

#[test]
fn history_projection_observes_query_and_independent_publications() {
    let source = Arc::new(ProcessHistoryView {
        revision: 1,
        range: HistoryRange::Today,
        sort: ProcessSort::Upload,
        descending: true,
        rows: Vec::new(),
        error: None,
        windows_error: None,
    });
    let mut replacement = (*source).clone();
    replacement.revision += 1;
    let replacement = Arc::new(replacement);
    let mut projection = RowsProjection::default();
    let calls = Cell::new(0);
    for key in [
        history(None, HistoryRange::Today, ProcessSort::Upload, true),
        history(
            Some(&source),
            HistoryRange::Today,
            ProcessSort::Upload,
            true,
        ),
        history(
            Some(&source),
            HistoryRange::Yesterday,
            ProcessSort::Upload,
            true,
        ),
        history(
            Some(&source),
            HistoryRange::Yesterday,
            ProcessSort::Name,
            true,
        ),
        history(
            Some(&source),
            HistoryRange::Yesterday,
            ProcessSort::Name,
            false,
        ),
        history(
            Some(&replacement),
            HistoryRange::Yesterday,
            ProcessSort::Name,
            false,
        ),
    ] {
        assert!(
            projection
                .project(key.clone(), || {
                    calls.set(calls.get() + 1);
                    Vec::new()
                })
                .is_some()
        );
        assert!(
            projection
                .project(key, || panic!("unchanged history rows were cloned"))
                .is_none()
        );
    }
    assert_eq!(calls.get(), 6);
}

#[test]
fn ranking_sorts_once_per_publication_for_both_icons_and_view() {
    let source = Arc::new(ProcessRanking::default());
    let mut projection = RankingProjection::default();
    let calls = Cell::new(0);
    projection.refresh(&source, || {
        calls.set(calls.get() + 1);
        [
            source.top(Direction::Upload),
            source.top(Direction::Download),
        ]
    });
    for direction in [Direction::Upload, Direction::Download] {
        let _ = projection.rows(direction);
        let _ = projection.rows(direction);
    }
    projection.refresh(&source, || panic!("unchanged ranking was sorted again"));
    assert_eq!(calls.get(), 1);
    let replacement = Arc::new((*source).clone());
    projection.refresh(&replacement, || {
        calls.set(calls.get() + 1);
        [
            replacement.top(Direction::Upload),
            replacement.top(Direction::Download),
        ]
    });
    assert_eq!(calls.get(), 2);
}
