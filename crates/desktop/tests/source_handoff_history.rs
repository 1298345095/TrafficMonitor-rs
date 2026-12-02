use std::time::Duration;
use traffic_monitor_rs::{
    history::LocalDate,
    process_details::ProcessSort,
    process_history::{HISTORY_FILE, HistoryRange, HistoryTime, ProcessHistory},
    process_monitor::{
        CaptureState, Direction, ProcessIdentity, ProcessSnapshot, TcpSampler, TcpTraffic,
    },
};

fn interval(epoch: u64, bytes: u32) -> ProcessSnapshot {
    let mut sampler = TcpSampler::new(epoch);
    let _ = sampler.sample(Duration::ZERO, 0);
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "fixture.exe".into(),
        },
        direction: Direction::Upload,
        bytes,
    });
    sampler.sample(Duration::from_secs(1), 1000)
}

#[test]
fn history_counts_completed_source_epochs_once_and_excludes_handoff_gaps() {
    let root = std::env::temp_dir().join(format!(
        "TrafficMonitor-workspace-handoff-{}",
        std::process::id()
    ));
    std::fs::create_dir(&root).unwrap();
    let mut history = ProcessHistory::open(&root).unwrap();
    let time = HistoryTime {
        date: LocalDate::new(2026, 10, 24).unwrap(),
        elapsed_seconds: 100,
        previous_day_seconds: [86400; 29],
    };
    let etw = interval(101, 100);
    let tcp = interval(102, 100);
    let recovered = interval(103, 20);
    let mut unknown = tcp.clone();
    unknown.sequence += 1;
    unknown.state = CaptureState::Interrupted;
    unknown.interval_ns = 0;
    let mut boundary = ProcessSnapshot::idle();
    boundary.session_id = 103;
    boundary.sequence = 1;
    boundary.state = CaptureState::Available;
    for frame in [
        &etw, &etw, &tcp, &tcp, &unknown, &boundary, &recovered, &recovered,
    ] {
        history.observe(frame, time).unwrap();
    }
    let rows = history.rows(HistoryRange::Today, time, ProcessSort::Name, false);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].upload_total, 220,
        "duplicate intervals, gaps and overlap boundaries cannot enter history"
    );
    drop(history);
    std::fs::remove_file(root.join(HISTORY_FILE)).unwrap();
    std::fs::remove_dir(root).unwrap();
}
