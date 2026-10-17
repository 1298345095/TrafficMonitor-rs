use traffic_monitor_rs::process_details::{ProcessDetailsModel, ProcessSort};
use traffic_monitor_rs::process_monitor::{
    CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic,
};

fn sample(sequence: u64, pid: u32, born: u64, name: &str, upload: u64) -> ProcessSnapshot {
    ProcessSnapshot {
        session_id: 7,
        sequence,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: ProcessIdentity {
                pid,
                started_at_100ns: Some(born),
                name: name.into(),
            },
            upload_bytes: upload,
            download_bytes: 0,
        }],
        ..ProcessSnapshot::idle()
    }
}

#[test]
fn retained_activity_distinguishes_pid_reuse_and_never_double_counts_a_snapshot() {
    let mut details = ProcessDetailsModel::default();
    let first = sample(1, 42, 100, "short.exe", 1024);
    details.update(Some(&first));
    details.update(Some(&first));
    details.update(Some(&sample(2, 42, 200, "replacement.exe", 2048)));
    let rows = details.rows(ProcessSort::Name, false, &Default::default());
    assert_eq!(rows.len(), 2);
    let old = rows.iter().find(|row| row.name == "short.exe").unwrap();
    assert_eq!(old.upload_total, 1024);
    assert_eq!(old.upload_rate, Some(0.0));
    let new = rows
        .iter()
        .find(|row| row.name == "replacement.exe")
        .unwrap();
    assert_eq!(new.upload_total, 2048);
    assert_eq!(new.upload_rate, Some(2048.0));
    details.update(None);
    assert!(
        details
            .rows(ProcessSort::Name, false, &Default::default())
            .iter()
            .all(|row| row.upload_rate.is_none())
    );
}
