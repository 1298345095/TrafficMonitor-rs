use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
    process_monitor::{CaptureState, Direction, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
    process_ranking::{ProcessRanking, ProcessRankingSettings},
};

fn sample(sequence: u64, entries: &[(u32, u64, &str, u64, u64)]) -> ProcessSnapshot {
    ProcessSnapshot {
        session_id: 1,
        sequence,
        sampled_at_unix_ms: sequence * 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        error: None,
        events_lost: 0,
        buffers_lost: 0,
        processes: entries
            .iter()
            .map(
                |&(pid, birth, name, upload_bytes, download_bytes)| ProcessTraffic {
                    identity: ProcessIdentity {
                        pid,
                        started_at_100ns: Some(birth),
                        name: name.into(),
                    },
                    upload_bytes,
                    download_bytes,
                },
            )
            .collect(),
        ..ProcessSnapshot::idle()
    }
}

fn assert_first_matches_top(ranking: &ProcessRanking) {
    for direction in [Direction::Upload, Direction::Download] {
        let top = ranking.top(direction);
        let expected = top
            .first()
            .map(|row| (&row.identity, row.rate(direction).to_bits()));
        let first = ranking
            .first(direction)
            .map(|row| (&row.identity, row.rate(direction).to_bits()));
        assert_eq!(first, expected);
    }
}

#[test]
fn borrowed_first_matches_top_across_sizes_directions_and_capture_states() {
    for count in [
        0,
        1,
        5,
        32,
        traffic_monitor_rs::process_monitor::MAX_PROCESSES,
    ] {
        let entries: Vec<_> = (1..=count)
            .map(|index| {
                (
                    u32::try_from(index).unwrap(),
                    1,
                    "worker.exe",
                    u64::try_from(index % 17).unwrap(),
                    u64::try_from(index % 11).unwrap(),
                )
            })
            .collect();
        let mut ranking = ProcessRanking::default();
        assert_first_matches_top(&ranking);
        ranking.observe(Some(&sample(1, &entries)));
        assert_first_matches_top(&ranking);
        let mut partial = sample(2, &entries);
        partial.state = CaptureState::Partial;
        partial
            .processes
            .retain(|row| row.identity.pid.is_multiple_of(2));
        ranking.observe(Some(&partial));
        assert_first_matches_top(&ranking);
        for state in [
            CaptureState::Idle,
            CaptureState::Starting,
            CaptureState::Interrupted,
            CaptureState::Failed,
        ] {
            let mut unavailable = sample(3, &[]);
            unavailable.state = state;
            ranking.observe(Some(&unavailable));
            assert_first_matches_top(&ranking);
            assert!(ranking.first(Direction::Upload).is_none());
        }
    }
}

#[test]
fn first_keeps_identity_ties_and_filters_retained_rows_only_for_partial_capture() {
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&sample(
        1,
        &[
            (30, 1, "last.exe", 1000, 1000),
            (10, 1, "first.exe", 1000, 1000),
            (20, 1, "middle.exe", 1000, 1000),
        ],
    )));
    for direction in [Direction::Upload, Direction::Download] {
        assert_eq!(ranking.first(direction).unwrap().identity.pid, 10);
    }
    ranking.observe(Some(&sample(2, &[])));
    assert_eq!(ranking.first(Direction::Upload).unwrap().identity.pid, 10);
    assert_eq!(
        ranking
            .first(Direction::Upload)
            .unwrap()
            .rate(Direction::Upload)
            .to_bits(),
        0.0_f64.to_bits()
    );

    let mut partial = sample(3, &[(20, 1, "middle.exe", 100, 100)]);
    partial.state = CaptureState::Partial;
    ranking.observe(Some(&partial));
    assert_eq!(ranking.first(Direction::Upload).unwrap().identity.pid, 20);
    partial.sequence = 4;
    partial.processes.clear();
    ranking.observe(Some(&partial));
    assert!(ranking.first(Direction::Upload).is_none());
    ranking.observe(None);
    assert!(ranking.first(Direction::Download).is_none());
}

#[test]
fn ranking_retains_recent_identity_but_displays_current_zero_in_idle_intervals() {
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&sample(
        1,
        &[
            (10, 1, "same.exe", 4096, 1024),
            (11, 2, "same.exe", 1024, 8192),
        ],
    )));
    assert_eq!(ranking.top(Direction::Upload)[0].identity.pid, 10);
    assert_eq!(ranking.top(Direction::Download)[0].identity.pid, 11);
    ranking.observe(Some(&sample(2, &[])));
    let upload = ranking.top(Direction::Upload);
    assert_eq!(upload.len(), 2);
    assert_eq!(upload[0].identity.pid, 10);
    assert!(upload[0].upload_bytes_per_second.abs() < f64::EPSILON);
    assert!(upload[1].upload_bytes_per_second.abs() < f64::EPSILON);
}

#[test]
fn recent_activity_score_decays_without_turning_the_score_into_a_displayed_rate() {
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&sample(1, &[(1, 1, "previous.exe", 10_000, 0)])));
    ranking.observe(Some(&sample(2, &[(2, 1, "current.exe", 1_000, 0)])));
    // Pinned reference score: 10000 * 0.7 idle decay * 0.5 fallback = 3500.
    assert_eq!(ranking.first(Direction::Upload).unwrap().identity.pid, 1);
    let top = ranking.top(Direction::Upload);
    assert_eq!(top[0].identity.pid, 1);
    assert!(top[0].upload_bytes_per_second.abs() < f64::EPSILON);
    assert!((top[1].upload_bytes_per_second - 1000.0).abs() < f64::EPSILON);
    ranking.observe(Some(&sample(3, &[(2, 1, "current.exe", 5_000, 0)])));
    assert_eq!(ranking.top(Direction::Upload)[0].identity.pid, 2);
    assert_eq!(ranking.first(Direction::Upload).unwrap().identity.pid, 2);
}

#[test]
fn published_ranking_remains_an_immutable_interval_while_worker_accepts_the_next_one() {
    let mut worker = ProcessRanking::default();
    worker.observe(Some(&sample(1, &[(1, 1, "process.exe", 4096, 0)])));
    let published = worker.clone();
    worker.observe(Some(&sample(2, &[])));
    assert!(
        (published.top(Direction::Upload)[0].rate(Direction::Upload) - 4096.0).abs() < f64::EPSILON
    );
    assert!(
        worker.top(Direction::Upload)[0]
            .rate(Direction::Upload)
            .abs()
            < f64::EPSILON
    );
}

#[test]
fn unverified_pid_observations_do_not_carry_recent_names_or_scores_into_another_interval() {
    let mut ranking = ProcessRanking::default();
    let mut first = sample(
        1,
        &[
            (1, 1, "verified.exe", 1024, 0),
            (2, 2, "unverified.exe", 10_000, 0),
        ],
    );
    first.processes[1].identity.started_at_100ns = None;
    ranking.observe(Some(&first));
    assert_eq!(ranking.top(Direction::Upload)[0].identity.pid, 2);
    ranking.observe(Some(&sample(2, &[])));
    let retained = ranking.top(Direction::Upload);
    assert_eq!(retained.len(), 1);
    assert_eq!(retained[0].identity.pid, 1);
    let mut reused = sample(
        3,
        &[
            (2, 2, "new-unverified.exe", 0, 0),
            (3, 3, "active.exe", 1000, 0),
        ],
    );
    reused.processes[0].identity.started_at_100ns = None;
    ranking.observe(Some(&reused));
    assert_eq!(ranking.top(Direction::Upload)[0].identity.pid, 3);
}

#[test]
fn interruptions_never_replay_rates_and_valid_intervals_expire_after_thirty_idle_rounds() {
    let mut ranking = ProcessRanking::default();
    let first = sample(1, &[(10, 1, "download.exe", 0, 8192)]);
    ranking.observe(Some(&first));
    let mut interrupted = sample(2, &[]);
    interrupted.state = CaptureState::Interrupted;
    ranking.observe(Some(&interrupted));
    assert_eq!(ranking.state(), CaptureState::Interrupted);
    assert!(ranking.top(Direction::Download).is_empty());
    ranking.observe(None);
    assert!(ranking.top(Direction::Download).is_empty());
    ranking.observe(Some(&first));
    assert!(
        ranking.top(Direction::Download).is_empty(),
        "replaying an old snapshot after a gap cannot restore its rate"
    );
    for sequence in 3..=32 {
        let idle = sample(sequence, &[]);
        ranking.observe(Some(&idle));
        ranking.observe(Some(&idle)); // UI refreshes must not age history twice.
    }
    assert_eq!(ranking.top(Direction::Download).len(), 1);
    ranking.observe(Some(&sample(33, &[])));
    assert!(ranking.top(Direction::Download).is_empty());
    ranking.observe(Some(&sample(34, &[(10, 2, "reused.exe", 1024, 0)])));
    assert_eq!(
        ranking.top(Direction::Upload)[0].identity.started_at_100ns,
        Some(2)
    );
    let mut restarted = sample(1, &[]);
    restarted.session_id = 2;
    ranking.observe(Some(&restarted));
    assert!(ranking.top(Direction::Upload).is_empty());
}

#[test]
fn process_items_save_in_order_and_taskbar_formats_same_valid_ranking() {
    let root = std::env::temp_dir().join(format!(
        "traffic-monitor-ranking-settings-{}",
        std::process::id()
    ));
    let data = traffic_monitor_rs::user_data::UserData::open_at(&root).unwrap();
    let store = SettingsStore::new(&data);
    let settings = DisplaySettings::new(
        vec![MonitorItem::ProcessDownload, MonitorItem::ProcessUpload],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        750,
    )
    .unwrap();
    store.save(&settings).unwrap();
    assert_eq!(store.load().unwrap().settings, settings);
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&sample(
        1,
        &[(10, 1, "a-very-long-process-name.exe", 4096, 8192)],
    )));
    let content = settings.content_with_processes(None, &ranking, true);
    assert_eq!(content.process_parts(0).unwrap().1, "8.0 KiB/s");
    assert_eq!(content.process_parts(1).unwrap().1, "4.0 KiB/s");
    assert_eq!(content.item(0), Some(MonitorItem::ProcessDownload));
    assert_eq!(content.items()[0].item, MonitorItem::ProcessDownload);
    assert_eq!(
        content.items()[0].label,
        "进程下载 a-very-long-process-name.exe "
    );
    assert_eq!(content.items()[0].value, "8.0 KiB/s");
    assert_eq!(content.items()[1].value, "4.0 KiB/s");
    ranking.observe(Some(&sample(2, &[])));
    assert!(
        settings
            .content_with_processes(None, &ranking, false)
            .lines()[0]
            .ends_with("0.0 KiB/s")
    );
    ranking.observe(None);
    assert!(
        settings
            .content_with_processes(None, &ranking, true)
            .lines()[0]
            .ends_with("不可用")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn ranking_name_preference_survives_restart_and_invalid_version_is_reported() {
    let root = std::env::temp_dir().join(format!(
        "traffic-monitor-ranking-preferences-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let mut settings = ProcessRankingSettings::load(&root).unwrap();
    assert!(settings.show_process_name);
    settings.show_process_name = false;
    settings.save(&root).unwrap();
    assert!(
        !ProcessRankingSettings::load(&root)
            .unwrap()
            .show_process_name
    );
    std::fs::write(
        root.join("process-ranking-settings.json"),
        r#"{"version":99,"show_process_name":true}"#,
    )
    .unwrap();
    assert_eq!(
        ProcessRankingSettings::load(&root).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    std::fs::remove_dir_all(root).unwrap();
}
