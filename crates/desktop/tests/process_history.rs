use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    history::LocalDate,
    process_details::ProcessSort,
    process_history::{HistoryRange, HistoryTime, ProcessHistory},
    process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
};

fn root() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "tm-process-history-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}
fn time(day: u16, elapsed_seconds: u64) -> HistoryTime {
    HistoryTime {
        date: LocalDate::new(2026, 10, day).unwrap(),
        elapsed_seconds,
        previous_day_seconds: [86_400; 29],
    }
}
fn sample(sequence: u64, born: u64, upload: u64, download: u64) -> ProcessSnapshot {
    ProcessSnapshot {
        session_id: 7,
        sequence,
        sampled_at_unix_ms: 1_792_800_000_000 + sequence * 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(born),
                name: "worker.exe".into(),
            },
            upload_bytes: upload,
            download_bytes: download,
        }],
        ..ProcessSnapshot::idle()
    }
}

#[test]
fn completed_intervals_are_saved_without_a_view_and_survive_restart() {
    let root = root();
    let mut history = ProcessHistory::open(&root).unwrap();
    let first = sample(1, 100, 120, 240);
    history.observe(&first, time(24, 60)).unwrap();
    history.observe(&first, time(24, 60)).unwrap();
    history
        .observe(&sample(2, 100, 60, 120), time(24, 120))
        .unwrap();
    drop(history);
    let history = ProcessHistory::open(&root).unwrap();
    let rows = history.rows(HistoryRange::Today, time(24, 120), ProcessSort::Name, false);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].upload_total, rows[0].download_total), (180, 360));
    assert_eq!(
        (rows[0].upload_rate, rows[0].download_rate),
        (Some(1.5), Some(3.0))
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn natural_day_ranges_keep_whole_intervals_and_use_full_calendar_duration() {
    let root = root();
    let mut history = ProcessHistory::open(&root).unwrap();
    history
        .observe(&sample(1, 100, 86_400, 172_800), time(23, 86_399))
        .unwrap();
    history
        .observe(&sample(2, 100, 60, 120), time(24, 60))
        .unwrap();
    // An interval ending after midnight belongs wholly to the new date.
    let today = history.rows(HistoryRange::Today, time(24, 60), ProcessSort::Name, false);
    let yesterday = history.rows(
        HistoryRange::Yesterday,
        time(24, 60),
        ProcessSort::Name,
        false,
    );
    assert_eq!(
        (today[0].upload_total, yesterday[0].upload_total),
        (60, 86_400)
    );
    assert_eq!(yesterday[0].upload_rate, Some(1.0));
    // A 23-hour preceding local day is not treated as 86,400 seconds in a multi-day range.
    let mut daylight = time(24, 60);
    daylight.previous_day_seconds[0] = 82_800;
    let three = history.rows(HistoryRange::Last3Days, daylight, ProcessSort::Upload, true);
    assert!((three[0].upload_rate.unwrap() - 86_460.0 / 169_260.0).abs() < 0.000_000_1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn interval_at_midnight_uses_the_reference_minimum_one_second_average() {
    let root = root();
    let mut history = ProcessHistory::open(&root).unwrap();
    history
        .observe(&sample(1, 100, 120, 360), time(24, 0))
        .unwrap();
    let rows = history.rows(HistoryRange::Today, time(24, 0), ProcessSort::Name, false);
    assert_eq!(
        (rows[0].upload_rate, rows[0].download_rate),
        (Some(120.0), Some(360.0))
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn write_failure_retains_pending_bytes_and_duplicate_retry_does_not_recount() {
    let root = root();
    let destination = root.join(traffic_monitor_rs::process_history::HISTORY_FILE);
    let mut history = ProcessHistory::open(&root).unwrap();
    fs::create_dir(&destination).unwrap();
    let first = sample(1, 100, 75, 125);
    let error = history.observe(&first, time(24, 100)).unwrap_err();
    assert!(error.to_string().contains("process-traffic.json"));
    assert!(traffic_monitor_rs::history::windows_error(&error).is_some());
    assert_eq!(
        history.rows(HistoryRange::Today, time(24, 100), ProcessSort::Name, false)[0]
            .download_total,
        125
    );
    fs::remove_dir(&destination).unwrap();
    history.observe(&first, time(24, 100)).unwrap();
    drop(history);
    let mut history = ProcessHistory::open(&root).unwrap();
    history.observe(&first, time(24, 200)).unwrap();
    let mut restarted = sample(1, 200, 25, 50);
    restarted.session_id = 8;
    restarted.processes[0].identity.name = "replacement.exe".into();
    history.observe(&restarted, time(24, 200)).unwrap();
    let rows = history.rows(
        HistoryRange::Today,
        time(24, 200),
        ProcessSort::UploadTotal,
        true,
    );
    assert_eq!(
        (
            rows[0].name.as_str(),
            rows[0].upload_total,
            rows[0].download_total
        ),
        ("worker.exe", 75, 125)
    );
    assert_eq!(
        (
            rows[1].name.as_str(),
            rows[1].upload_total,
            rows[1].download_total
        ),
        ("replacement.exe", 25, 50)
    );
    assert!(rows.iter().all(|row| row.identity.is_none()));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_saved_history_is_reported_without_overwriting_and_diagnostic_is_retained() {
    use traffic_monitor_rs::process_history::{HISTORY_FILE, ProcessHistoryHandle};
    let root = root();
    let path = root.join(HISTORY_FILE);
    fs::write(&path, b"invalid existing history").unwrap();
    let worker = ProcessHistoryHandle::start(root.clone()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while worker.snapshot().revision == 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        worker
            .snapshot()
            .error
            .as_ref()
            .unwrap()
            .contains("process-traffic.json")
    );
    let events = worker.diagnostics();
    assert!(events.iter().any(|event| event.operation == "open"
        && event.result == "failed"
        && event.message.contains("process-traffic.json")));
    assert_eq!(fs::read(&path).unwrap(), b"invalid existing history");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn all_five_ranges_include_calendar_dates_and_name_groups_without_filling_gaps() {
    let root = root();
    let mut history = ProcessHistory::open(&root).unwrap();
    for (index, (month, day, upload)) in [
        (9, 24, 1000),
        (9, 25, 500),
        (10, 17, 400),
        (10, 18, 40),
        (10, 22, 30),
        (10, 23, 20),
        (10, 24, 10),
    ]
    .into_iter()
    .enumerate()
    {
        let mut stamp = time(24, 3600);
        stamp.date = LocalDate::new(2026, month, day).unwrap();
        history
            .observe(
                &sample(index as u64 + 1, 100 + index as u64, upload, upload * 2),
                stamp,
            )
            .unwrap();
    }
    let totals: Vec<_> = HistoryRange::ALL
        .into_iter()
        .map(|range| {
            let rows = history.rows(range, time(24, 3600), ProcessSort::DownloadTotal, true);
            assert_eq!(rows.len(), 1);
            (rows[0].upload_total, rows[0].download_total)
        })
        .collect();
    assert_eq!(
        totals,
        [(10, 20), (20, 40), (60, 120), (100, 200), (1000, 2000)]
    );
    // Advancing the query clock through unsampled hours changes only the average divisor.
    let rows = history.rows(
        HistoryRange::Today,
        time(24, 7200),
        ProcessSort::Name,
        false,
    );
    assert_eq!(rows[0].upload_total, 10);
    assert!((rows[0].upload_rate.unwrap() - 1.0 / 720.0).abs() < 0.000_000_1);
    let mut interrupted = sample(99, 100, 9000, 9000);
    interrupted.state = CaptureState::Interrupted;
    history.observe(&interrupted, time(24, 7200)).unwrap();
    assert_eq!(
        history.rows(
            HistoryRange::Today,
            time(24, 7200),
            ProcessSort::Name,
            false
        )[0]
        .upload_total,
        10
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn exact_process_names_aggregate_members_without_claiming_a_live_lifetime() {
    let root = root();
    let mut history = ProcessHistory::open(&root).unwrap();
    let mut first = sample(1, 100, 100, 200);
    first.processes.push(ProcessTraffic {
        identity: ProcessIdentity {
            pid: 43,
            started_at_100ns: Some(200),
            name: "worker.exe".into(),
        },
        upload_bytes: 300,
        download_bytes: 600,
    });
    history.observe(&first, time(24, 100)).unwrap();
    let mut reused = sample(2, 300, 50, 100);
    reused.processes[0].identity.name = "Worker.exe".into();
    history.observe(&reused, time(24, 200)).unwrap();
    let rows = history.rows(
        HistoryRange::Today,
        time(24, 200),
        ProcessSort::DownloadTotal,
        true,
    );
    assert_eq!(
        (
            rows[0].name.as_str(),
            rows[0].upload_total,
            rows[0].download_total
        ),
        ("worker.exe", 400, 800)
    );
    assert_eq!(
        (
            rows[1].name.as_str(),
            rows[1].upload_total,
            rows[1].download_total
        ),
        ("Worker.exe", 50, 100)
    );
    assert!(
        rows.iter()
            .all(|row| row.identity.is_none() && !row.active && row.connection_count.is_none())
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn multi_day_average_uses_the_full_sum_even_when_displayed_total_saturates() {
    let root = root();
    let mut history = ProcessHistory::open(&root).unwrap();
    history
        .observe(&sample(1, 100, u64::MAX, 0), time(23, 1))
        .unwrap();
    history
        .observe(&sample(2, 100, u64::MAX, 0), time(24, 1))
        .unwrap();
    let rows = history.rows(
        HistoryRange::Last3Days,
        time(24, 1),
        ProcessSort::Upload,
        false,
    );
    assert_eq!(rows[0].upload_total, u64::MAX);
    #[allow(
        clippy::cast_precision_loss,
        reason = "matches the displayed approximate average"
    )]
    let expected = (u128::from(u64::MAX) * 2) as f64 / 172_801.0;
    assert_eq!(rows[0].upload_rate, Some(expected));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_and_historical_rows_keep_their_name_order_and_traffic_tie_breaks() {
    use traffic_monitor_rs::process_details::ProcessDetailsModel;

    let root = tempfile::tempdir().unwrap();
    let mut history = ProcessHistory::open(root.path()).unwrap();
    let mut live = ProcessDetailsModel::default();
    let mut snapshot = sample(1, 100, 10, 20);
    snapshot.processes[0].identity.name = "alpha.exe".into();
    let mut other = snapshot.processes[0].clone();
    other.identity.pid = 43;
    other.identity.name = "Zeta.exe".into();
    snapshot.processes.push(other);
    let stamp = time(24, 60);
    history.observe(&snapshot, stamp).unwrap();
    live.update(Some(&snapshot));

    let live_first = |sort, descending| {
        live.rows(sort, descending, &std::collections::BTreeSet::new())[0]
            .name
            .clone()
    };
    let history_first = |sort, descending| {
        history.rows(HistoryRange::Today, stamp, sort, descending)[0]
            .name
            .clone()
    };
    assert_eq!(live_first(ProcessSort::Name, false), "alpha.exe");
    for sort in [ProcessSort::Name, ProcessSort::Pid, ProcessSort::Started] {
        assert_eq!(history_first(sort, false), "Zeta.exe");
        assert_eq!(history_first(sort, true), "alpha.exe");
    }
    for sort in [
        ProcessSort::Upload,
        ProcessSort::Download,
        ProcessSort::UploadTotal,
        ProcessSort::DownloadTotal,
    ] {
        for (descending, expected) in [(false, "Zeta.exe"), (true, "alpha.exe")] {
            assert_eq!(live_first(sort, descending), expected);
            assert_eq!(history_first(sort, descending), expected);
        }
    }
}
