use traffic_monitor_rs::process_details::{ProcessDetailsModel, ProcessSort};
use traffic_monitor_rs::process_monitor::{
    CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic,
};

#[test]
#[allow(
    unsafe_code,
    reason = "native UTC conversion is the compatibility oracle"
)]
fn utc_process_start_keeps_native_range_and_second_precision() {
    use traffic_monitor_rs::process_details::format_process_start;
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::FileTimeToSystemTime,
    };
    use windows_time::DateTime;

    fn native_format(ticks: u64) -> String {
        let file = FILETIME {
            dwLowDateTime: u32::try_from(ticks & u64::from(u32::MAX)).unwrap(),
            dwHighDateTime: u32::try_from(ticks >> u32::BITS).unwrap(),
        };
        let mut date = SYSTEMTIME::default();
        // SAFETY: the initialized, distinct FILETIME and SYSTEMTIME live through the call.
        if unsafe { FileTimeToSystemTime(&raw const file, &raw mut date) }.is_err() {
            return "时间不可用".into();
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
            date.wYear, date.wMonth, date.wDay, date.wHour, date.wMinute, date.wSecond
        )
    }

    assert_eq!(format_process_start(None), "身份不可用");
    assert_eq!(format_process_start(Some(0)), "1601-01-01 00:00:00 UTC");
    let epoch = u64::try_from(DateTime::UNIX_EPOCH.ticks()).unwrap();
    assert_eq!(format_process_start(Some(epoch)), "1970-01-01 00:00:00 UTC");
    for ticks in [
        0,
        1,
        9_999_999,
        10_000_000,
        epoch - 1,
        epoch,
        epoch + 9_999_999,
        epoch + 10_000_000,
        i64::MAX.unsigned_abs(),
        i64::MAX.unsigned_abs() + 1,
        u64::MAX,
    ] {
        assert_eq!(
            format_process_start(Some(ticks)),
            native_format(ticks),
            "{ticks}"
        );
    }
    // Century/leap-day boundaries and dates beyond the 32-bit Unix timestamp range.
    for seconds in [
        -2_208_988_800,
        951_782_400,
        1_709_164_800,
        2_147_483_648,
        253_402_300_799,
    ] {
        let ticks = u64::try_from(DateTime::from_unix_secs(seconds).ticks()).unwrap();
        assert_eq!(
            format_process_start(Some(ticks)),
            native_format(ticks),
            "{seconds}"
        );
    }
}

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
    let rows = details.rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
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
            .rows(
                ProcessSort::Name,
                false,
                &std::collections::BTreeSet::default()
            )
            .iter()
            .all(|row| row.upload_rate.is_none())
    );
}

#[test]
fn incomplete_identity_never_transfers_bytes_to_a_later_lifetime_or_grows_per_interval() {
    let mut details = ProcessDetailsModel::default();
    for sequence in 1..1000 {
        let mut unresolved = sample(sequence, 42, 100, "protected.exe", 17);
        unresolved.processes[0].identity.started_at_100ns = None;
        details.update(Some(&unresolved));
        let rows = details.rows(
            ProcessSort::Name,
            false,
            &std::collections::BTreeSet::default(),
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].upload_total, 17);
    }
    details.update(Some(&sample(1000, 42, 200, "protected.exe", 23)));
    let rows = details.rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].upload_total, 23);
}

#[test]
fn same_name_group_is_a_single_sum_and_retains_the_name_after_short_lived_lookup_fails() {
    let mut details = ProcessDetailsModel::default();
    let mut both = sample(1, 10, 100, "worker.exe", 100);
    both.processes.push(ProcessTraffic {
        identity: ProcessIdentity {
            pid: 20,
            started_at_100ns: Some(200),
            name: "worker.exe".into(),
        },
        upload_bytes: 300,
        download_bytes: 200,
    });
    details.update(Some(&both));
    let closed = details.rows(
        ProcessSort::Upload,
        true,
        &std::collections::BTreeSet::default(),
    );
    assert_eq!(closed.len(), 1);
    assert!(closed[0].group);
    assert_eq!(
        (closed[0].upload_total, closed[0].download_total),
        (400, 200)
    );
    let opened = details.rows(
        ProcessSort::Upload,
        true,
        &["worker.exe".into()].into_iter().collect(),
    );
    assert_eq!(opened.len(), 3);
    assert_eq!(opened[1].identity.as_ref().unwrap().pid, 20);
    details.update(Some(&sample(2, 10, 100, "PID 10 (身份不可用)", 50)));
    let closed = details.rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
    assert_eq!(closed[0].name, "worker.exe");
    assert_eq!(closed[0].upload_total, 450);
    assert_eq!(closed[0].upload_rate, Some(50.0));
    let mut empty = sample(3, 0, 1, "unused", 0);
    empty.processes.clear();
    details.update(Some(&empty));
    assert_eq!(
        details.rows(
            ProcessSort::Name,
            false,
            &std::collections::BTreeSet::default()
        )[0]
        .upload_rate,
        Some(0.0)
    );
}
