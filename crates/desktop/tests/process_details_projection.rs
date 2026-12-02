//! Exercises the same prepared view data used by native owner-data callbacks without an HWND.
#[path = "../src/process_details_window/connection_projection.rs"]
mod connection_projection;
#[path = "../src/process_details_window/geometry.rs"]
mod geometry;
#[path = "../src/process_details_window/table.rs"]
mod table;

use connection_projection::{ConnectionProjection, connection_cells, retained_selection};
use std::collections::BTreeSet;
use table::{ProcessTable, RowActivation, TableProjection, TableQuery, select_rows};
use traffic_monitor_rs::{
    geolocation::{GeoLanguage, GeoResult},
    localization as l10n,
    process_details::{
        ProcessDetailsModel, ProcessDetailsRow, ProcessDetailsSettings, ProcessSort,
    },
    process_history::{HistoryRange, ProcessHistoryView},
    process_monitor::{
        CaptureState, ConnectionRow, ConnectionSnapshot, ProcessConnections, ProcessIdentity,
        ProcessSnapshot, ProcessTraffic, Protocol,
    },
};

fn identity(birth: u64) -> ProcessIdentity {
    ProcessIdentity {
        pid: 42,
        started_at_100ns: Some(birth),
        name: "Worker.EXE".into(),
    }
}

fn member(birth: u64) -> ProcessDetailsRow {
    ProcessDetailsRow {
        identity: Some(identity(birth)),
        name: "Worker.EXE".into(),
        group: false,
        child: false,
        count: 1,
        upload_rate: Some(10.1),
        download_rate: Some(20.1),
        upload_total: 200,
        download_total: 300,
        active: true,
        connection_count: Some(2),
    }
}

fn query(history: Option<HistoryRange>) -> TableQuery {
    TableQuery {
        history,
        sort: ProcessSort::Name,
        descending: false,
    }
}

fn projection(query: TableQuery, rows: Vec<ProcessDetailsRow>) -> TableProjection {
    TableProjection::new(
        query,
        rows,
        &ProcessDetailsModel::default(),
        &BTreeSet::new(),
        &["signed".into()],
    )
}

#[test]
fn history_reply_must_match_range_sort_and_direction_before_it_can_be_displayed() {
    let model = ProcessDetailsModel::default();
    let expanded = BTreeSet::new();
    let selected = query(Some(HistoryRange::Today));
    let mut answer = ProcessHistoryView {
        revision: 7,
        range: HistoryRange::Today,
        sort: ProcessSort::Name,
        descending: false,
        rows: vec![member(100)],
        error: None,
        windows_error: None,
    };
    let matching = select_rows(selected, &model, &expanded, Some(&answer));
    assert!(!matching.request_history);
    assert_eq!(matching.rows, answer.rows);
    for mismatch in [
        TableQuery {
            history: Some(HistoryRange::Yesterday),
            ..selected
        },
        TableQuery {
            sort: ProcessSort::Download,
            ..selected
        },
        TableQuery {
            descending: true,
            ..selected
        },
    ] {
        let result = select_rows(mismatch, &model, &expanded, Some(&answer));
        assert!(result.request_history);
        assert_eq!(
            result.rows,
            [] as [traffic_monitor_rs::process_details::ProcessDetailsRow; 0]
        );
    }
    answer.rows.clear();
    let empty = select_rows(selected, &model, &expanded, Some(&answer));
    assert!(
        !empty.request_history,
        "an empty matching result is a completed query"
    );
    assert!(select_rows(selected, &model, &expanded, None).request_history);
    assert!(!select_rows(query(None), &model, &expanded, None).request_history);
}

#[test]
fn visually_unchanged_frames_still_replace_exact_rates_and_process_birth_identity() {
    let table = ProcessTable::default();
    let first = member(132_000_000_000_000_000);
    let initial = table.replace(projection(query(None), vec![first.clone()]));
    assert!(initial.count_changed && initial.cells_changed && initial.headers_changed);
    assert_eq!(initial.count, 1);
    let mut second = first;
    second.identity = Some(identity(132_000_000_000_000_001));
    second.upload_rate = Some(10.2);
    second.download_rate = Some(20.2);
    let update = table.replace(projection(query(None), vec![second.clone()]));
    assert!(!update.count_changed && !update.cells_changed && !update.headers_changed);
    assert_eq!(table.row(0), Some(second.clone()));
    assert!(
        matches!(table.activate(0), Some(RowActivation::Process(Some(current))) if current == second.identity.unwrap())
    );
    assert_eq!(table.text(0, 3).as_deref(), Some("10"));
    assert_eq!(table.text(-1, 0), None);
    assert_eq!(table.text(0, 10), None);
    assert_eq!(update.query, query(None));
}

#[test]
fn empty_and_equivalent_history_frames_do_not_schedule_unnecessary_native_repaints() {
    let table = ProcessTable::default();
    let empty = table.replace(projection(query(None), Vec::new()));
    assert_eq!(empty.count, 0);
    assert!(!empty.count_changed && !empty.cells_changed);
    assert!(empty.headers_changed);
    let unchanged = table.replace(projection(query(None), Vec::new()));
    assert!(!unchanged.headers_changed && !unchanged.cells_changed);
    let history = table.replace(projection(
        query(Some(HistoryRange::Today)),
        vec![member(100)],
    ));
    assert!(history.headers_changed);
    let different_range = table.replace(projection(
        query(Some(HistoryRange::Yesterday)),
        vec![member(100)],
    ));
    assert!(!different_range.headers_changed && !different_range.cells_changed);
}

#[test]
fn historical_cells_keep_average_rates_and_hide_live_identity_connections_and_signatures() {
    let table = ProcessTable::default();
    table.replace(projection(
        query(Some(HistoryRange::Today)),
        vec![member(100)],
    ));
    for column in [2, 8, 9] {
        assert_eq!(table.text(0, column).as_deref(), Some("—"));
    }
    assert_eq!(table.text(0, 7).as_deref(), Some(l10n::text("ui.history")));
    assert_eq!(table.text(0, 3).as_deref(), Some("10"));
    assert_eq!(table.text(0, 5).as_deref(), Some("200"));
}

#[test]
fn live_and_history_sort_preferences_are_independent_and_repeat_click_reverses_direction() {
    let mut settings = ProcessDetailsSettings::default();
    let live = (settings.sort, settings.descending);
    TableQuery::new(&settings, Some(HistoryRange::Today))
        .select_sort(&mut settings, ProcessSort::Name);
    assert_eq!((settings.sort, settings.descending), live);
    assert_eq!(
        (settings.history_sort, settings.history_descending),
        (ProcessSort::Name, false)
    );
    TableQuery::new(&settings, Some(HistoryRange::Yesterday))
        .select_sort(&mut settings, ProcessSort::Name);
    assert_eq!(
        (settings.history_sort, settings.history_descending),
        (ProcessSort::Name, true)
    );
    TableQuery::new(&settings, None).select_sort(&mut settings, ProcessSort::Pid);
    assert_eq!(
        (settings.sort, settings.descending),
        (ProcessSort::Pid, false)
    );
    assert_eq!(
        (settings.history_sort, settings.history_descending),
        (ProcessSort::Name, true)
    );
}

#[test]
fn group_activation_is_case_insensitive_and_history_prevents_live_process_activation() {
    let table = ProcessTable::default();
    let mut group = member(100);
    group.identity = None;
    group.group = true;
    group.count = 2;
    table.replace(projection(query(None), vec![group.clone()]));
    assert!(matches!(table.activate(0), Some(RowActivation::Group)));
    assert!(table.expanded.borrow().contains("worker.exe"));
    let expanded = TableProjection::new(
        query(None),
        vec![group],
        &ProcessDetailsModel::default(),
        &table.expanded.borrow(),
        &[],
    );
    table.replace(expanded);
    assert!(table.text(0, 0).unwrap().starts_with('▼'));
    assert!(matches!(table.activate(0), Some(RowActivation::Group)));
    assert!(table.expanded.borrow().is_empty());
    table.history_range.set(Some(HistoryRange::Today));
    assert!(table.activate(0).is_none());
    assert!(table.expanded.borrow().is_empty());
}

fn endpoint(port: u16, state: u32) -> ConnectionRow {
    ConnectionRow {
        protocol: Protocol::Tcp,
        local: ([127, 0, 0, 1], port).into(),
        remote: Some(([192, 0, 2, 1], 443).into()),
        tcp_state: Some(state),
    }
}

#[test]
fn connection_selection_tracks_endpoint_through_reordering_and_state_change_but_not_pid_reuse() {
    let owner = identity(100);
    let old = endpoint(5000, 5);
    let rows = [endpoint(5001, 5), endpoint(5000, 8)];
    let previous = (owner.clone(), old);
    let (_, retained, index) = retained_selection(Some(&previous), Some(&owner), &rows).unwrap();
    assert_eq!(index, 1);
    assert_eq!(retained.tcp_state, Some(8));
    let next_owner = identity(200);
    let (actual_owner, _, index) =
        retained_selection(Some(&previous), Some(&next_owner), &rows).unwrap();
    assert_eq!(actual_owner, next_owner);
    assert_eq!(
        index, 0,
        "a reused PID starts with the first connection of its new lifetime"
    );
    assert!(retained_selection(Some(&previous), None, &rows).is_none());
    assert!(retained_selection(Some(&previous), Some(&owner), &[]).is_none());
}

#[test]
fn confirmed_exit_hides_live_connections_but_retains_traffic_and_historical_presentation() {
    let owner = identity(100);
    let snapshot = ProcessSnapshot {
        session_id: 1,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: owner.clone(),
            upload_bytes: 200,
            download_bytes: 300,
        }],
        connections: Some(ConnectionSnapshot {
            session_id: 1,
            sequence: 1,
            sampled_at_unix_ms: 0,
            processes: vec![ProcessConnections {
                identity: owner.clone(),
                path: Some("C:\\worker.exe".into()),
                path_error: None,
                rows: vec![endpoint(5000, 5)],
                rows_complete: true,
            }],
            errors: Vec::new(),
            truncated: false,
        }),
        ..ProcessSnapshot::idle()
    };
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot));
    let connected = ConnectionProjection::new(&model, Some(&owner));
    assert_eq!(connected.rows.len(), 1);
    assert!(connected.info.contains("C:\\worker.exe"));
    model.mark_exited(&owner);
    let closed = ConnectionProjection::new(&model, Some(&owner));
    assert_eq!(
        closed.rows,
        [] as [traffic_monitor_rs::process_monitor::ConnectionRow; 0]
    );
    assert!(closed.info.contains(&model.connection_message(&owner)));
    let rows = model.rows(ProcessSort::Name, false, &BTreeSet::new());
    let table = ProcessTable::default();
    table.replace(TableProjection::new(
        query(None),
        rows.clone(),
        &model,
        &BTreeSet::new(),
        &[],
    ));
    assert_eq!(
        table.text(0, 7).as_deref(),
        Some(l10n::text("ui.exited_cumulative_traffic_retained"))
    );
    assert_eq!(table.text(0, 5).as_deref(), Some("200"));
    table.replace(TableProjection::new(
        query(Some(HistoryRange::Today)),
        rows,
        &model,
        &BTreeSet::new(),
        &[],
    ));
    assert_eq!(table.text(0, 7).as_deref(), Some(l10n::text("ui.history")));
}

#[test]
fn connection_cells_freeze_matching_endpoint_and_location_text_before_native_callbacks() {
    let mut udp = endpoint(5001, 5);
    udp.protocol = Protocol::Udp;
    udp.remote = None;
    udp.tcp_state = None;
    let rows = [endpoint(5000, 5), udp];
    let locations = [GeoResult::Pending, GeoResult::Disabled];
    let cells = connection_cells(&rows, &locations, GeoLanguage::English);
    assert_eq!(cells[0][0], "TCP");
    assert_eq!(cells[0][1], "127.0.0.1:5000");
    assert_eq!(cells[0][4], GeoResult::Pending.text(GeoLanguage::English));
    assert_eq!(cells[1][0], "UDP");
    assert_eq!(cells[1][2], "*:*");
    assert_eq!(cells[1][4], GeoResult::Disabled.text(GeoLanguage::English));
    let unavailable = ConnectionProjection::new(&ProcessDetailsModel::default(), None);
    assert_eq!(
        unavailable.rows,
        [] as [traffic_monitor_rs::process_monitor::ConnectionRow; 0]
    );
    assert_ne!(unavailable.info, "");
}

#[test]
fn minimum_connection_budget_preserves_two_readable_lists_at_fractional_dpi_and_after_status_growth()
 {
    for dpi in [96, 110, 120, 144, 168, 192] {
        let scale = |value| value * dpi / 96;
        for status_height in [scale(52), scale(91), scale(173)] {
            let metrics = geometry::VerticalMetrics::new(dpi, status_height);
            let minimum = metrics.minimum_connection_height();
            let panes = metrics.panes(minimum, true);
            assert_eq!(
                panes.process_height,
                scale(60),
                "dpi={dpi}, status={status_height}"
            );
            assert_eq!(
                panes.connections_height,
                scale(60),
                "dpi={dpi}, status={status_height}"
            );
            assert!(metrics.margin + metrics.status_height < metrics.buttons_top);
            assert!(metrics.buttons_top + scale(28) < metrics.actions_top);
            assert!(metrics.actions_top + scale(48) < metrics.table_top);
            assert!(metrics.table_top + panes.process_height < panes.information_top);
            assert!(panes.information_top + metrics.information_height < panes.connections_top);
            assert_eq!(
                panes.connections_top + panes.connections_height + metrics.margin,
                minimum
            );
        }
    }
}

#[test]
fn closed_connection_view_keeps_the_full_remaining_process_list_height() {
    let metrics = geometry::VerticalMetrics::new(96, 52);
    let panes = metrics.panes(321, false);
    assert_eq!(panes.process_height, 153);
    assert_eq!(
        metrics.table_top + panes.process_height + metrics.margin,
        321
    );
}
