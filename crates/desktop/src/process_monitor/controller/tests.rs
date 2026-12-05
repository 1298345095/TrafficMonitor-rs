use super::projection::capture_text;
use super::*;
use crate::process_monitor::{CaptureState, ProcessSnapshot};
use crate::{
    process_monitor::{Direction, ProcessIdentity, TcpSampler, TcpTraffic},
    service::PipeServer,
};
use std::time::{Duration, Instant};
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one gated production history query verifies the five-second live contract, exact drain and fresh recovery"
)]
fn long_history_backpressure_invalidates_live_rates_until_fresh_capture_recovers() {
    use crate::process_history::{HistoryTime, ProcessHistory};
    let root = std::env::temp_dir().join(format!("tm-history-health-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let (entered, blocked_query) = mpsc::channel();
    let (release, resume_query) = mpsc::channel();
    let mut first_query = true;
    let history = ProcessHistoryHandle::start_with_query_hook(root.clone(), move || {
        if first_query {
            first_query = false;
            entered.send(()).unwrap();
            resume_query.recv().unwrap();
        }
    })
    .unwrap();
    let name = format!(r"\\.\pipe\tm-history-health-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn_with_history_handle(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("history waiting must not elevate or manage a healthy service"),
        |_| panic!("history waiting must not restart a healthy service"),
        Some(root.clone()),
        Some(history),
    );
    let handle = controller.handle();
    handle.set_refresh_ms(100).unwrap();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.refresh.effective_ms == Some(100)
    });
    handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
    blocked_query.recv_timeout(Duration::from_secs(2)).unwrap();
    let now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let mut sampler = TcpSampler::new(998);
    let identity = ProcessIdentity {
        pid: 89,
        started_at_100ns: Some(99),
        name: "history-health.exe".into(),
    };
    for sequence in 1..=32 {
        sampler.record(TcpTraffic {
            identity: identity.clone(),
            direction: Direction::Upload,
            bytes: 200,
        });
        server.publish_snapshot(
            sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
        );
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == sequence)
        });
        std::thread::sleep(Duration::from_millis(100));
    }
    for sequence in 33..=40 {
        sampler.record(TcpTraffic {
            identity: identity.clone(),
            direction: Direction::Upload,
            bytes: 200,
        });
        server.publish_snapshot(
            sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    // Longer than the controller's unchanged five-second freshness window.
    std::thread::sleep(Duration::from_millis(5200));
    let paused = handle.snapshot();
    let paused_rows =
        paused
            .details
            .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new());
    let ui_started = Instant::now();
    let _ = handle.history_snapshot();
    handle.query_history(HistoryRange::Today, ProcessSort::Name, false);
    let ui_elapsed = ui_started.elapsed();
    release.send(()).unwrap();
    wait(&mut server, &handle, |view| {
        view.details
            .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())
            .first()
            .is_some_and(|row| row.upload_total == 8000)
    });
    handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
    wait(&mut server, &handle, |_| {
        handle.history_snapshot().is_some_and(|view| {
            view.rows
                .first()
                .is_some_and(|row| row.upload_total == 8000)
        })
    });
    let deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    let drained = handle.snapshot();
    let drained_rows =
        drained
            .details
            .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new());
    let accepted_history = handle.history_snapshot().unwrap().rows[0].upload_total;
    sampler.record(TcpTraffic {
        identity,
        direction: Direction::Upload,
        bytes: 200,
    });
    let captured_now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    server.publish_snapshot(sampler.sample(Duration::from_millis(4100), captured_now));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 41)
    });
    let recovered = handle.snapshot();
    let unexpected_health_action = controller.events().any(|view| {
        matches!(
            view.operation,
            "snapshot_stalled" | "service_start" | "service_restarted" | "connect_failed"
        )
    });
    controller.finish_history().unwrap();
    let saved = ProcessHistory::open(&root).unwrap().rows(
        HistoryRange::Today,
        HistoryTime::now().unwrap(),
        ProcessSort::Name,
        false,
    )[0]
    .upload_total;
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
    println!(
        "controlled long history wait: paused_tcp={}; paused_operation={}; paused_total={}; drained_tcp={}; accepted_history={accepted_history}; fresh_sequence={}; final_bytes={saved}; ui={ui_elapsed:?}; unexpected_health_action={unexpected_health_action}",
        paused.tcp.is_some(),
        paused.operation,
        paused_rows[0].upload_total,
        drained.tcp.is_some(),
        recovered.tcp.as_ref().unwrap().sequence
    );
    assert!(
        paused.tcp.is_none(),
        "an indefinitely blocked local admission cannot expose old Available traffic"
    );
    assert_eq!(paused.operation, "history_admission_paused");
    assert!(paused.text.contains("历史") && paused.text.contains("实时速率"));
    assert_eq!(paused_rows[0].upload_total, 6400);
    assert_eq!(paused_rows[0].upload_rate, None);
    assert!(paused.ranking.top(Direction::Upload).is_empty());
    assert!(ui_elapsed < Duration::from_millis(250));
    assert_eq!(accepted_history, 8000);
    assert!(
        drained.tcp.is_none(),
        "old admitted data is not freshly captured when a long history wait ends"
    );
    assert_eq!(
        (drained_rows[0].upload_total, drained_rows[0].upload_rate),
        (8000, None)
    );
    assert!(drained.ranking.top(Direction::Upload).is_empty());
    assert_eq!(
        recovered.tcp.as_ref().unwrap().sampled_at_unix_ms,
        captured_now
    );
    assert_eq!(
        recovered
            .details
            .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
            .upload_total,
        8200
    );
    assert_eq!(saved, 8200);
    assert!(
        !unexpected_health_action,
        "a local history pause is not evidence of a crashed healthy service"
    );
}
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one real pipe and gated existing history query verify saturation, UI responsiveness and final drain"
)]
fn stalled_history_query_backpressures_ipc_admission_without_blocking_ui_or_losing_exit_bytes() {
    use crate::process_history::{HistoryTime, ProcessHistory};
    let root = std::env::temp_dir().join(format!("tm-history-backpressure-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let (entered, blocked_query) = mpsc::channel();
    let (release, resume_query) = mpsc::channel();
    let mut first_query = true;
    let history = ProcessHistoryHandle::start_with_query_hook(root.clone(), move || {
        if first_query {
            first_query = false;
            entered.send(()).unwrap();
            resume_query.recv().unwrap();
        }
    })
    .unwrap();
    let name = format!(r"\\.\pipe\tm-history-backpressure-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn_with_history_handle(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("fixture must not elevate"),
        |_| panic!("fixture must not manage SCM"),
        Some(root.clone()),
        Some(history),
    );
    let handle = controller.handle();
    handle.set_refresh_ms(100).unwrap();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.refresh.effective_ms == Some(100)
    });
    handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
    blocked_query.recv_timeout(Duration::from_secs(2)).unwrap();
    let now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let mut sampler = TcpSampler::new(997);
    let identity = ProcessIdentity {
        pid: 88,
        started_at_100ns: Some(99),
        name: "backpressure.exe".into(),
    };
    for sequence in 1..=32 {
        sampler.record(TcpTraffic {
            identity: identity.clone(),
            direction: Direction::Upload,
            bytes: 200,
        });
        server.publish_snapshot(
            sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
        );
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == sequence)
        });
        std::thread::sleep(Duration::from_millis(100));
    }
    // Keep the real pipe server paused so the next reply contains all eight
    // completed intervals. They become IPC-accepted together before shutdown.
    for sequence in 33..=40 {
        sampler.record(TcpTraffic {
            identity: identity.clone(),
            direction: Direction::Upload,
            bytes: 200,
        });
        server.publish_snapshot(
            sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    let stalled = handle.snapshot();
    let stalled_sequence = stalled.tcp.as_ref().map(|snapshot| snapshot.sequence);
    let stalled_total =
        stalled
            .details
            .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
            .upload_total;
    let (ui_done, ui_reply) = mpsc::channel();
    let ui = handle.clone();
    let ui_thread = std::thread::spawn(move || {
        let started = Instant::now();
        let _ = ui.snapshot();
        let _ = ui.history_snapshot();
        ui.query_history(HistoryRange::Today, ProcessSort::Name, false);
        ui.shutdown(CollectionStopReason::UserExit);
        ui_done.send(started.elapsed()).unwrap();
    });
    let ui_elapsed = ui_reply.recv_timeout(Duration::from_millis(500));
    // Always release and join before asserting, including on the red run.
    release.send(()).unwrap();
    ui_thread.join().unwrap();
    let finished = controller.finish_history();
    let saved = ProcessHistory::open(&root).unwrap().rows(
        HistoryRange::Today,
        HistoryTime::now().unwrap(),
        ProcessSort::Name,
        false,
    );
    let saved_total = saved[0].upload_total;
    let history_error = handle.history_snapshot().unwrap().error.clone();
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
    println!(
        "controlled history saturation: stalled_sequence={stalled_sequence:?}; stalled_total={stalled_total}; drained_total={saved_total}; ui_elapsed={ui_elapsed:?}; finish={finished:?}; history_error={history_error:?}"
    );
    assert_eq!(
        stalled_sequence, None,
        "live data is paused while the next history interval awaits admission"
    );
    assert_eq!(stalled.operation, "history_admission_paused");
    assert!(stalled.ranking.top(Direction::Upload).is_empty());
    assert_eq!(
        stalled
            .details
            .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
            .upload_rate,
        None
    );
    assert_eq!(
        stalled_total, 6400,
        "retained details cannot pass history admission"
    );
    assert!(
        ui_elapsed.is_ok(),
        "public UI operations must not wait for history queue capacity"
    );
    assert!(ui_elapsed.unwrap() < Duration::from_millis(250));
    assert_eq!(
        saved_total, 8000,
        "all 40 IPC-accepted intervals, including the blocked batch, drain exactly once at exit"
    );
    assert!(finished.is_ok(), "{finished:?}");
    assert!(history_error.is_none(), "{history_error:?}");
}
#[test]
fn native_choices_save_without_service_and_save_failures_do_not_claim_application() {
    let root = std::env::temp_dir().join(format!("tm-refresh-unavailable-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let controller = ProcessMonitorController::spawn_with_history(
        "unused-controlled-pipe".into(),
        || Ok(ServiceState::Missing),
        |_| panic!("settings must not elevate"),
        |_| panic!("settings must not install/start"),
        Some(root.clone()),
    )
    .unwrap();
    let handle = controller.handle();
    handle.request_collection(true);
    for period in crate::process_refresh::CHOICES {
        handle.set_refresh_ms(period).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while handle
            .snapshot()
            .refresh
            .settings
            .as_ref()
            .is_none_or(|settings| settings.refresh_ms != period)
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        let view = handle.snapshot();
        assert_eq!(view.refresh.settings.as_ref().unwrap().refresh_ms, period);
        assert_eq!(view.refresh.effective_ms, None);
        assert_eq!(
            ProcessRefreshSettings::load(&root).unwrap().refresh_ms,
            period
        );
    }
    assert!(handle.set_refresh_ms(50).is_err());
    assert!(
        handle
            .snapshot()
            .refresh
            .error
            .as_deref()
            .unwrap()
            .contains("save failed")
    );
    let temporary = root
        .join(crate::process_refresh::FILE)
        .with_extension(format!("{}.tmp", std::process::id()));
    std::fs::create_dir(&temporary).unwrap();
    let lock = crate::test_support::block_replace(&root.join(crate::process_refresh::FILE));
    assert!(handle.set_refresh_ms(250).is_err());
    assert_eq!(
        ProcessRefreshSettings::load(&root).unwrap().refresh_ms,
        1000
    );
    assert_eq!(handle.snapshot().refresh.effective_ms, None);
    drop(lock);
    std::fs::remove_dir(temporary).unwrap();
    controller.finish_history().unwrap();
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private pipe/owned history lifetime verifies slow consumers, source epochs and final drain"
)]
fn fastest_batches_feed_shared_history_details_and_ranking_before_slow_ui_reads() {
    use crate::process_details::ProcessSort;
    use crate::process_history::{HistoryRange, HistoryTime, ProcessHistory};
    let root = std::env::temp_dir().join(format!("tm-fastest-admission-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let name = format!(r"\\.\pipe\tm-fastest-admission-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn_with_history(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("fixture must not elevate"),
        |_| panic!("fixture must not manage SCM"),
        Some(root.clone()),
    )
    .unwrap();
    let first_window = controller.handle();
    let second_window = first_window.clone();
    first_window.set_refresh_ms(100).unwrap();
    first_window.request_collection(true);
    wait(&mut server, &first_window, |view| {
        view.refresh.effective_ms == Some(100)
    });
    // Ten completed 100ms intervals wait for a deliberately slow pipe consumer.
    // No UI reads or event draining occur between publications.
    let identity = ProcessIdentity {
        pid: 44,
        started_at_100ns: Some(100),
        name: "fastest.exe".into(),
    };
    let mut sampler = TcpSampler::new(991);
    let now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let mut last = ProcessSnapshot::idle();
    for sequence in 1..=10 {
        sampler.record(TcpTraffic {
            identity: identity.clone(),
            direction: Direction::Upload,
            bytes: 200,
        });
        last = sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100);
        server.publish_snapshot(last.clone());
    }
    // Duplicate publication and retired source epoch must not re-accumulate.
    server.publish_snapshot(last.clone());
    // Hold the owned pipe server beyond the old 200ms poll period. The faster
    // production IPC tick must not be the reason complete intervals survive.
    std::thread::sleep(Duration::from_millis(250));
    wait(&mut server, &first_window, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 10)
    });
    for window in [&first_window, &second_window] {
        for _ in 0..10 {
            let view = window.snapshot();
            assert_eq!(
                view.details
                    .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
                    .upload_total,
                2000
            );
            assert!(
                (view.ranking.top(Direction::Upload)[0].upload_bytes_per_second - 2000.0).abs()
                    < f64::EPSILON
            );
        }
    }
    let mut next = TcpSampler::new(992);
    next.record(TcpTraffic {
        identity,
        direction: Direction::Upload,
        bytes: 350,
    });
    // Scheduling delay is measured: 350 bytes / 175ms = 2000 B/s.
    server.publish_snapshot(next.sample(Duration::from_millis(175), now + 1175));
    server.publish_snapshot(last);
    wait(&mut server, &first_window, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.session_id == 992)
    });
    assert_eq!(
        first_window.snapshot().details.rows(
            ProcessSort::Name,
            false,
            &std::collections::BTreeSet::new()
        )[0]
        .upload_total,
        2350
    );
    assert_eq!(
        second_window.snapshot().tcp.as_ref().unwrap().processes[0]
            .upload_bytes_per_second(175_000_000),
        Some(2000.0)
    );
    first_window.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
    wait(&mut server, &first_window, |_| {
        first_window.history_snapshot().is_some_and(|view| {
            view.rows
                .first()
                .is_some_and(|row| row.upload_total == 2350)
        })
    });
    controller.finish_history().unwrap();
    assert_eq!(
        ProcessHistory::open(&root).unwrap().rows(
            HistoryRange::Today,
            HistoryTime::now().unwrap(),
            ProcessSort::Name,
            false
        )[0]
        .upload_total,
        2350
    );
    assert_eq!(ProcessRefreshSettings::load(&root).unwrap().refresh_ms, 100);
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn foreign_capture_status_explains_mode_unknown_owner_and_missing_health_without_zero_rates() {
    use crate::process_monitor::{AttachmentReason, CaptureMode, CaptureSource};
    let mut snapshot = ProcessSnapshot::idle();
    snapshot.session_id = 41;
    snapshot.sequence = 1;
    snapshot.state = CaptureState::Interrupted;
    snapshot.capture_source = Some(CaptureSource {
        mode: CaptureMode::AttachedReadOnly,
        session_name: Some("controlled foreign".into()),
        session_guid: Some("fixture-guid".into()),
        owner: None,
        configured_network: true,
        network_schemas: vec!["TCP IPv4".into()],
        heartbeat_verified: false,
        unavailable: Some(AttachmentReason::HeartbeatUnverified),
        tcp: None,
    });
    let text = capture_text(&snapshot);
    assert!(text.contains("只读附加"));
    assert!(text.contains("占用者未知"));
    assert!(text.contains("未验证同路径心跳"));
    assert!(text.contains("controlled foreign"));
    assert!(!text.contains("0 B/s"));
    let name = format!(
        r"\\.\pipe\TrafficMonitor-controller-foreign-capability-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("the fixture does not manage a real service"),
        |_| panic!("the fixture does not recover a real service"),
    );
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    server.publish_snapshot(snapshot);
    wait(&mut server, &handle, |view| {
        view.text.contains("未验证同路径心跳")
    });
    let view = handle.snapshot();
    assert!(
        view.tcp.is_none(),
        "unavailable traffic never becomes a raw live interval"
    );
    assert!(
        view.text.contains("只读附加") && view.text.contains("占用者未知"),
        "source information survives independently of the live traffic projection"
    );
}
fn wait(
    server: &mut PipeServer,
    handle: &ProcessMonitorHandle,
    condition: impl Fn(&ProcessMonitorView) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        server.poll().unwrap();
        if condition(&handle.snapshot()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!(
        "expected shared controller state, got {}",
        handle.snapshot().text
    );
}
#[test]
fn process_import_stays_available_after_injected_first_service_authorization_refusal() {
    let root = std::env::temp_dir().join(format!(
        "tm-import-refused-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let mut bytes = Vec::new();
    for number in [0x504e_4d48_u32, 4, 0] {
        bytes.extend(number.to_le_bytes());
    }
    std::fs::write(root.join("history.dat"), bytes).unwrap();
    std::fs::write(root.join("settings.json"), br#"{"popup_enabled":false}"#).unwrap();
    let controller = ProcessMonitorController::spawn_with_history(
        format!(r"\\.\pipe\tm-import-refused-{}", std::process::id()),
        || Ok(ServiceState::Missing),
        |_| Err(std::io::Error::from_raw_os_error(1223)),
        |_| panic!("fixture must never manage an actual service"),
        Some(root.clone()),
    )
    .unwrap();
    let handle = controller.handle();
    handle.manage(ServiceAction::Install);
    let deadline = Instant::now() + Duration::from_secs(3);
    while handle.snapshot().operation != "manage_failed" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(handle.snapshot().windows_error, Some(1223));
    let import = crate::process_import::ProcessImport::read(
        &root,
        crate::process_import::LegacyClock {
            wall_unix_ms: 1_792_800_000_000,
            uptime_ms: 90_000,
        },
    );
    import
        .settings
        .unwrap()
        .commit(&root, crate::process_import::SettingsPolicy::PreserveNative)
        .unwrap();
    handle.import_history(import.history.unwrap());
    let deadline = Instant::now() + Duration::from_secs(3);
    let result = loop {
        if let Some(result) = handle.take_history_import_result() {
            break result;
        }
        assert!(Instant::now() < deadline, "import worker result");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(result.is_ok(), "{result:?}");
    controller.finish_history().unwrap();
    assert!(
        !crate::process_ranking::ProcessRankingSettings::load(&root)
            .unwrap()
            .popup_enabled
    );
    assert!(root.join(crate::process_history::HISTORY_FILE).is_file());
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn desktop_lease_survives_view_close_refresh_and_cancelled_management() {
    let name = format!(r"\\.\pipe\TrafficMonitor-controller-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| Err(std::io::Error::from_raw_os_error(1223)),
        |_| panic!("running fixture must not start a real service"),
    );
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    let detail_view = handle.clone();
    drop(detail_view);
    handle.refresh();
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    assert_eq!(server.status().requests, 1);
    handle.manage(ServiceAction::Install);
    wait(&mut server, &handle, |view| {
        view.operation == "manage_failed" && view.windows_error == Some(1223)
    });
    handle.refresh();
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    handle.request_collection(false);
    wait(&mut server, &handle, |view| view.text.contains("空闲"));
    assert_eq!(server.status().requests, 0);
}
#[test]
fn shared_snapshot_and_desktop_shutdown_remain_responsive_with_pending_pipe() {
    let name = format!(
        r"\\.\pipe\TrafficMonitor-controller-tcp-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut sampler = TcpSampler::new(678);
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(12),
            name: "controlled.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 8192,
    });
    let mut expected = sampler.sample(Duration::from_secs(2), 5678);
    expected.selection = NetworkSelection::Automatic;
    let controller = ProcessMonitorController::spawn(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| Ok(()),
        |_| panic!("running fixture must not start a real service"),
    );
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    server.publish_snapshot(expected.clone());
    wait(&mut server, &handle, |view| {
        view.tcp.as_deref() == Some(&expected)
    });
    // No server polling now: reading the immutable view and closing consumers never waits for IPC.
    let started = Instant::now();
    for _ in 0..10_000 {
        let _ = handle.snapshot();
    }
    drop(controller);
    assert!(started.elapsed() < Duration::from_secs(1));
    let deadline = Instant::now() + Duration::from_secs(2);
    while server.status().requests != 0 && Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(server.status().requests, 0);
}

#[test]
fn disconnect_clears_rates_and_reconnection_never_replays_a_consumed_interval() {
    let name = format!(r"\\.\pipe\TrafficMonitor-reconnect-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn(
        name.clone(),
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("automatic recovery must not elevate"),
        |_| Ok(()),
    );
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    let mut sampler = TcpSampler::new(900);
    let first = sampler.sample(Duration::from_secs(1), 1000);
    server.publish_snapshot(first);
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 1)
    });
    drop(server);
    let deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < deadline && handle.snapshot().tcp.is_some() {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        handle.snapshot().tcp.is_none(),
        "disconnected rates must disappear"
    );
    let mut server = PipeServer::bind(&name).unwrap();
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    server.publish_snapshot(sampler.sample(Duration::from_secs(2), 2000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 2)
    });
    handle.refresh();
    let deadline = Instant::now() + Duration::from_secs(1);
    while Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        handle.snapshot().tcp.is_none(),
        "refresh cannot republish an already consumed interval"
    );
    server.publish_snapshot(sampler.sample(Duration::from_secs(3), 3000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 3)
    });
    assert_eq!(
        controller
            .events()
            .filter(|view| view
                .tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.session_id == 900 && snapshot.sequence == 1))
            .count(),
        1
    );
    handle.shutdown(CollectionStopReason::SessionEnding);
    handle.request_collection(true);
    handle.refresh();
    wait(&mut server, &handle, |view| {
        view.operation == "session_ending" && !view.requested
    });
    assert_eq!(handle.snapshot().ranking.state(), CaptureState::Idle);
    assert!(handle.snapshot().ranking.top(Direction::Upload).is_empty());
    let deadline = Instant::now() + Duration::from_secs(2);
    while server.status().requests != 0 && Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(server.status().requests, 0);
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private pipe verifies unseen intervals, persistence and save-failure/query recovery"
)]
fn desktop_history_continues_without_views_and_queries_saved_rows() {
    use crate::{
        process_details::ProcessSort,
        process_history::{HistoryRange, HistoryTime, ProcessHistory},
    };
    let root = std::env::temp_dir().join(format!("tm-controller-history-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let name = format!(r"\\.\pipe\TrafficMonitor-history-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn_with_history(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("fixture must not elevate"),
        |_| panic!("fixture must not start a service"),
        Some(root.clone()),
    )
    .unwrap();
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.requested && view.text.contains("应用请求数 1")
    });
    let mut sampler = TcpSampler::new(19001);
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "hidden.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 4096,
    });
    let now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    server.publish_snapshot(sampler.sample(Duration::from_secs(1), now));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 1)
    });
    server.publish_snapshot(sampler.sample(Duration::from_secs(2), now + 1000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 2)
    });
    handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
    wait(&mut server, &handle, |_| {
        handle
            .history_snapshot()
            .is_some_and(|history| history.sort == ProcessSort::UploadTotal)
    });
    let history = handle.history_snapshot().unwrap();
    assert_eq!(
        (history.rows[0].name.as_str(), history.rows[0].upload_total),
        ("hidden.exe", 4096)
    );
    assert!(history.error.is_none());
    let saved = ProcessHistory::open(&root).unwrap();
    assert_eq!(
        saved.rows(
            HistoryRange::Today,
            HistoryTime::now().unwrap(),
            ProcessSort::Name,
            false
        )[0]
        .upload_total,
        4096
    );
    let destination = root.join(crate::process_history::HISTORY_FILE);
    std::fs::remove_file(&destination).unwrap();
    std::fs::create_dir(&destination).unwrap();
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "hidden.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 100,
    });
    server.publish_snapshot(sampler.sample(Duration::from_secs(3), now + 2000));
    wait(&mut server, &handle, |_| {
        handle
            .history_snapshot()
            .is_some_and(|history| history.error.is_some())
    });
    handle.query_history(HistoryRange::Today, ProcessSort::Name, false);
    wait(&mut server, &handle, |_| {
        handle
            .history_snapshot()
            .is_some_and(|history| history.sort == ProcessSort::Name)
    });
    assert!(
        handle.history_snapshot().unwrap().error.is_some(),
        "querying pending history must not falsely report save recovery"
    );
    std::fs::remove_dir(&destination).unwrap();
    wait(&mut server, &handle, |_| {
        handle
            .history_snapshot()
            .is_some_and(|history| history.error.is_none())
    });
    let diagnostics = handle.history_diagnostics();
    assert!(
        diagnostics
            .iter()
            .any(|event| event.result == "failed" && event.windows_error.is_some())
    );
    assert!(diagnostics.iter().any(|event| event.result == "recovered"));
    assert_eq!(
        ProcessHistory::open(&root).unwrap().rows(
            HistoryRange::Today,
            HistoryTime::now().unwrap(),
            ProcessSort::Name,
            false
        )[0]
        .upload_total,
        4196
    );
    handle.shutdown(CollectionStopReason::UserExit);
    wait(&mut server, &handle, |view| view.operation == "user_exit");
    controller.finish_history().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "private pipe and blocking backend must share one lifetime, including panic-safe release"
)]
fn desktop_exit_drains_history_before_unrelated_management_is_released() {
    use crate::{
        process_details::ProcessSort,
        process_history::{HistoryRange, HistoryTime, ProcessHistory},
    };
    let root = std::env::temp_dir().join(format!("tm-history-management-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let pipe = format!(
        r"\\.\pipe\TrafficMonitor-history-management-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&pipe).unwrap();
    let (entered, management_entered) = mpsc::channel();
    let (release, management_release) = mpsc::channel();
    let controller = ProcessMonitorController::spawn_with_history(
        pipe,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        move |_| {
            entered.send(()).unwrap();
            management_release.recv().unwrap();
            Ok(())
        },
        |_| panic!("fixture must not start a real service"),
        Some(root.clone()),
    )
    .unwrap();
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    let mut sampler = TcpSampler::new(19002);
    let identity = ProcessIdentity {
        pid: 42,
        started_at_100ns: Some(100),
        name: "accepted.exe".into(),
    };
    sampler.record(TcpTraffic {
        identity: identity.clone(),
        direction: Direction::Upload,
        bytes: 4096,
    });
    let now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    server.publish_snapshot(sampler.sample(Duration::from_secs(1), now));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 1)
    });
    handle.manage(ServiceAction::Install);
    management_entered
        .recv_timeout(Duration::from_secs(2))
        .unwrap();
    handle.shutdown(CollectionStopReason::UserExit);
    let (finished, completion) = mpsc::channel();
    let closing = std::thread::spawn(move || {
        let _ = finished.send(controller.finish_history());
        controller
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        completion
            .recv_timeout(Duration::from_secs(2))
            .expect(
                "history shutdown must complete while unrelated service management remains blocked",
            )
            .unwrap();
        let saved = ProcessHistory::open(&root).unwrap();
        assert_eq!(
            saved.rows(
                HistoryRange::Today,
                HistoryTime::now().unwrap(),
                ProcessSort::Name,
                false
            )[0]
            .upload_total,
            4096
        );
        sampler.record(TcpTraffic {
            identity,
            direction: Direction::Upload,
            bytes: 8192,
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(2), now + 1000));
        handle.request_collection(true);
    }));
    // Always release and join the fixture, including the deliberately failing pre-fix run.
    release.send(()).unwrap();
    let controller = closing.join().unwrap();
    wait(&mut server, &handle, |view| view.operation == "user_exit");
    if outcome.is_ok() {
        let saved = ProcessHistory::open(&root).unwrap();
        assert_eq!(
            saved.rows(
                HistoryRange::Today,
                HistoryTime::now().unwrap(),
                ProcessSort::Name,
                false
            )[0]
            .upload_total,
            4096,
            "post-exit intervals must not enter durable history"
        );
    }
    drop(controller);
    std::fs::remove_dir_all(root).unwrap();
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one real pipe exercises retained lifetimes across idle, outage and retired sessions"
)]
fn unpolled_ui_retains_each_completed_process_interval_without_replay() {
    use crate::process_details::ProcessSort;
    let name = format!(
        r"\\.\pipe\TrafficMonitor-unpolled-details-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("fixture must not elevate"),
        |_| panic!("fixture must not start a service"),
    );
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    let mut sampler = TcpSampler::new(1101);
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "short-lived.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 4096,
    });
    server.publish_snapshot(sampler.sample(Duration::from_secs(1), 1000));
    // Fixture receipt observation does not feed a desktop display model.
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 1)
    });
    server.publish_snapshot(sampler.sample(Duration::from_secs(2), 2000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 2)
    });
    // The desktop resumes only now, after the sole latest transport view is already empty.
    let resumed = handle.snapshot().retained_activity();
    let rows = resumed.rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
    assert_eq!(
        rows.len(),
        1,
        "the short-lived interval must survive an unpolled UI"
    );
    assert_eq!(rows[0].name, "short-lived.exe");
    assert_eq!(rows[0].upload_total, 4096);
    assert_eq!(rows[0].upload_rate, Some(0.0));
    let ranked = handle.snapshot().ranking.top(Direction::Upload);
    assert_eq!(
        ranked.len(),
        1,
        "recent ranking must observe the interval even when UI processing was paused"
    );
    assert_eq!(ranked[0].identity.name, "short-lived.exe");
    assert!(ranked[0].rate(Direction::Upload).abs() < f64::EPSILON);

    // PID reuse is a different retained lifetime, and incomplete identities remain current only.
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(200),
            name: "replacement.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 2048,
    });
    sampler.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 77,
            started_at_100ns: None,
            name: "protected.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 8,
    });
    server.publish_snapshot(sampler.sample(Duration::from_secs(3), 3000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 3)
    });
    let held = handle.snapshot();
    assert_eq!(
        held.retained_activity()
            .rows(
                ProcessSort::Name,
                false,
                &std::collections::BTreeSet::default()
            )
            .len(),
        3
    );
    server.publish_snapshot(sampler.sample(Duration::from_secs(4), 4000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 4)
    });
    let rows = handle.snapshot().retained_activity().rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
    assert_eq!(
        rows.len(),
        2,
        "unverified observations must not accumulate into retained lifetimes"
    );
    assert!(rows.iter().all(|row| row.upload_rate == Some(0.0)));
    assert_eq!(rows[0].upload_total, 2048);
    assert_eq!(rows[1].upload_total, 4096);
    let ranked = handle.snapshot().ranking.top(Direction::Upload);
    assert_eq!(
        ranked.len(),
        1,
        "ranking must retire reused PID history and interval-only unverified identities"
    );
    assert_eq!(ranked[0].identity.name, "replacement.exe");
    assert!(ranked[0].rate(Direction::Upload).abs() < f64::EPSILON);
    assert!(
        (held.ranking.top(Direction::Upload)[0].rate(Direction::Upload) - 2048.0).abs()
            < f64::EPSILON,
        "published ranking must remain immutable"
    );
    assert_eq!(
        held.retained_activity()
            .rows(
                ProcessSort::Name,
                false,
                &std::collections::BTreeSet::default()
            )
            .len(),
        3,
        "published activity stays immutable"
    );

    let mut interrupted = sampler.sample(Duration::from_secs(5), 5000);
    interrupted.state = CaptureState::Interrupted;
    server.publish_snapshot(interrupted);
    wait(&mut server, &handle, |view| {
        view.tcp.is_none() && view.text.contains("采样中断")
    });
    let rows = handle.snapshot().retained_activity().rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
    assert_eq!(rows.iter().map(|row| row.upload_total).sum::<u64>(), 6144);
    assert!(rows.iter().all(|row| row.upload_rate.is_none()));
    assert_eq!(handle.snapshot().ranking.state(), CaptureState::Interrupted);
    assert!(handle.snapshot().ranking.top(Direction::Upload).is_empty());
    handle.refresh();
    let deadline = Instant::now() + Duration::from_millis(700);
    while Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        handle
            .snapshot()
            .retained_activity()
            .rows(
                ProcessSort::Name,
                false,
                &std::collections::BTreeSet::default()
            )
            .iter()
            .map(|row| row.upload_total)
            .sum::<u64>(),
        6144
    );

    // A new service session can add new intervals for a confirmed lifetime; retired sessions cannot replay.
    let mut newer = TcpSampler::new(1102);
    newer.record(TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(200),
            name: "replacement.exe".into(),
        },
        direction: Direction::Upload,
        bytes: 512,
    });
    server.publish_snapshot(newer.sample(Duration::from_secs(1), 6000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.session_id == 1102)
    });
    server.publish_snapshot(newer.sample(Duration::from_secs(2), 7000));
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.session_id == 1102 && snapshot.sequence == 2)
    });
    let mut retired = sampler.sample(Duration::from_secs(6), 8000);
    retired.sequence = 999;
    retired.processes.push(super::super::ProcessTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "short-lived.exe".into(),
        },
        upload_bytes: 999_999,
        download_bytes: 0,
    });
    server.publish_snapshot(retired);
    let deadline = Instant::now() + Duration::from_millis(700);
    while Instant::now() < deadline {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    let resumed = handle.snapshot();
    assert_eq!(resumed.tcp.as_ref().unwrap().session_id, 1102);
    let rows = resumed.retained_activity().rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].upload_total, 2560);
    assert_eq!(rows[1].upload_total, 4096);
    assert!(rows.iter().all(|row| row.upload_rate == Some(0.0)));
}

#[test]
fn unexpected_service_exit_leaves_restart_to_scm_with_two_active_clients() {
    assert_failure_waits_for_scm(1, true);
    assert_failure_waits_for_scm(2, true);
}

#[test]
fn new_controller_during_failure_delay_waits_for_scm() {
    assert_failure_waits_for_scm(1, false);
}

fn assert_failure_waits_for_scm(client_count: usize, initially_running: bool) {
    use std::sync::atomic::AtomicUsize;

    let expected_leases = u32::try_from(client_count).unwrap();
    let name = format!(
        r"\\.\pipe\TrafficMonitor-scm-recovery-{}-{client_count}-{initially_running}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let running = Arc::new(AtomicBool::new(initially_running));
    let stopped_queries = Arc::new(AtomicUsize::new(0));
    let starts = Arc::new(AtomicUsize::new(0));
    let controllers: Vec<_> = (0..client_count)
        .map(|_| {
            let running = Arc::clone(&running);
            let stopped_queries = Arc::clone(&stopped_queries);
            let starts = Arc::clone(&starts);
            ProcessMonitorController::spawn(
                name.clone(),
                move || {
                    Ok(if running.load(Ordering::Acquire) {
                        ServiceState::Running {
                            pid: std::process::id(),
                        }
                    } else {
                        stopped_queries.fetch_add(1, Ordering::AcqRel);
                        ServiceState::StoppedAfterFailure {
                            windows_error: 1067,
                            service_error: 0,
                        }
                    })
                },
                |_| panic!("unexpected exit must not invoke elevation"),
                move |action| {
                    assert_eq!(action, ServiceAction::Start);
                    starts.fetch_add(1, Ordering::AcqRel);
                    Ok(())
                },
            )
        })
        .collect();
    for controller in &controllers {
        controller.handle().request_collection(true);
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while initially_running && server.status().requests != expected_leases {
        assert!(Instant::now() < deadline, "real-pipe leases must be active");
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    running.store(false, Ordering::Release);
    let deadline = Instant::now() + Duration::from_secs(2);
    while stopped_queries.load(Ordering::Acquire) < client_count * 2 {
        assert!(
            Instant::now() < deadline,
            "workers must observe stopped repeatedly"
        );
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        starts.load(Ordering::Acquire),
        0,
        "ordinary clients must not bypass SCM failure-action delay after an observed running service exits"
    );
    for controller in &controllers {
        assert!(controller.handle().snapshot().requested);
        assert!(controller.handle().snapshot().tcp.is_none());
    }
    running.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_secs(3);
    while server.status().requests != expected_leases {
        assert!(
            Instant::now() < deadline,
            "SCM restart must reconnect requested leases"
        );
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(starts.load(Ordering::Acquire), 0);
}

#[test]
fn enabling_collection_after_observing_running_idle_can_start_a_clean_stopped_service() {
    use std::sync::atomic::AtomicUsize;

    let name = format!(
        r"\\.\pipe\TrafficMonitor-clean-activation-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let running = Arc::new(AtomicBool::new(true));
    let observed = Arc::clone(&running);
    let started = Arc::clone(&running);
    let starts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&starts);
    let controller = ProcessMonitorController::spawn(
        name,
        move || {
            Ok(if observed.load(Ordering::Acquire) {
                ServiceState::Running {
                    pid: std::process::id(),
                }
            } else {
                ServiceState::Stopped
            })
        },
        |_| panic!("ordinary activation must not invoke elevation"),
        move |action| {
            assert_eq!(action, ServiceAction::Start);
            counted.fetch_add(1, Ordering::AcqRel);
            started.store(true, Ordering::Release);
            Ok(())
        },
    );
    let handle = controller.handle();
    handle.request_collection(false);
    wait(&mut server, &handle, |view| view.text.contains("空闲"));
    running.store(false, Ordering::Release);
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    assert_eq!(starts.load(Ordering::Acquire), 1);
}

#[test]
fn stopped_service_recovery_uses_the_noninteractive_start_boundary() {
    let name = format!(
        r"\\.\pipe\TrafficMonitor-recovery-start-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let running = Arc::new(AtomicBool::new(false));
    let observed = Arc::clone(&running);
    let started = Arc::clone(&running);
    let controller = ProcessMonitorController::spawn(
        name,
        move || {
            Ok(if observed.load(Ordering::Acquire) {
                ServiceState::Running {
                    pid: std::process::id(),
                }
            } else {
                ServiceState::Stopped
            })
        },
        |_| panic!("automatic recovery must not invoke elevation"),
        move |action| {
            assert_eq!(action, ServiceAction::Start);
            started.store(true, Ordering::Release);
            Ok(())
        },
    );
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    assert!(running.load(Ordering::Acquire));
    assert!(
        controller
            .events()
            .any(|view| view.operation == "service_start")
    );
}

fn network_interval(sequence: u64) -> (ProcessSnapshot, super::super::NetworkTopology) {
    use super::super::{NetworkEventBytes, NetworkInterface, NetworkTopology, Protocol};
    let mut sampler = TcpSampler::new(901);
    for (source, bytes) in [("192.0.2.1:5001", 1024), ("198.51.100.1:5002", 2048)] {
        sampler.record_network(
            ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "network.exe".into(),
            },
            NetworkEventBytes {
                pid: 42,
                bytes,
                direction: Direction::Upload,
                protocol: Protocol::Tcp,
                source: source.parse().unwrap(),
                destination: "203.0.113.1:443".parse().unwrap(),
            },
        );
    }
    let mut snapshot = sampler.sample(Duration::from_secs(1), 1000);
    snapshot.sequence = sequence;
    let topology = NetworkTopology {
        automatic_interface: Some(1),
        interfaces: vec![
            NetworkInterface {
                id: 1,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
            },
            NetworkInterface {
                id: 2,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: vec![("198.51.100.1".parse().unwrap(), 24)],
            },
        ],
    };
    (snapshot, topology)
}

fn publish_network_interval(server: &mut PipeServer, sequence: u64) {
    let (snapshot, topology) = network_interval(sequence);
    server.publish_network_snapshot(snapshot, Ok(topology));
}

#[test]
fn partial_multicast_ranking_crosses_pipe_and_expires_without_progress() {
    let name = format!(r"\\.\pipe\tm-partial-multicast-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let controller = ProcessMonitorController::spawn(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("fixture must not manage services"),
        |_| panic!("fixture must not restart services"),
    );
    let handle = controller.handle();
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 1")
    });
    let (mut input, topology) = network_interval(1);
    let mut multicast = input.flows[0].clone();
    multicast.protocol = super::super::Protocol::Udp;
    multicast.source = "192.0.2.207:5353".parse().unwrap();
    multicast.destination = "224.0.0.251:5353".parse().unwrap();
    multicast.upload_bytes = 0;
    multicast.download_bytes = 77;
    input.flows.push(multicast);
    server.publish_network_snapshot(input, Ok(topology));
    wait(&mut server, &handle, |view| {
        view.ranking.state() == CaptureState::Partial
    });
    let view = handle.snapshot();
    assert!(
        view.text
            .contains(crate::localization::text("ui.partial_network_attribution"))
    );
    assert_eq!(
        view.ranking.top(Direction::Upload)[0].rate(Direction::Upload),
        1024.0
    );
    assert!(
        view.tcp.is_none(),
        "partial must not enter complete-rate views"
    );

    let deadline = Instant::now() + FRESHNESS_LIMIT + Duration::from_secs(2);
    while !handle.snapshot().ranking.top(Direction::Upload).is_empty() && Instant::now() < deadline
    {
        server.poll().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        handle.snapshot().ranking.top(Direction::Upload).is_empty(),
        "duplicate partial intervals must expire"
    );
    assert!(
        controller
            .events()
            .any(|view| view.operation == "snapshot_stalled")
    );
}

fn wait_observing_requests(
    server: &mut PipeServer,
    handle: &ProcessMonitorHandle,
    condition: impl Fn(&ProcessMonitorView) -> bool,
) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut minimum = server.status().requests;
    while Instant::now() < deadline {
        server.poll().unwrap();
        minimum = minimum.min(server.status().requests);
        if condition(&handle.snapshot()) {
            return minimum;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!(
        "expected network transition, got {}",
        handle.snapshot().text
    );
}

fn select_while_server_is_paused(handle: &ProcessMonitorHandle, selection: NetworkSelection) {
    let previous = handle.snapshot().revision;
    handle.select_network(selection);
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        let view = handle.snapshot();
        if view.revision > previous && view.tcp.is_none() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("selection must clear old rates before waiting for any pipe reply");
}

#[test]
fn returning_to_automatic_preserves_the_lease_and_discards_the_crossing_interval() {
    use crate::service::PipeClient;
    for (case, selection) in [
        ("specific", NetworkSelection::Interface(2)),
        ("all", NetworkSelection::All),
    ] {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-controller-return-auto-{case}-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let mut keeper = PipeClient::connect(&name, std::process::id()).unwrap();
        keeper.request_collection(true).unwrap();
        server.poll().unwrap();
        keeper.receive().unwrap().unwrap();
        publish_network_interval(&mut server, 10);
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("network selection must not elevate"),
            |_| panic!("running fixture must not change SCM"),
        );
        let handle = controller.handle();
        handle.select_network(selection);
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 2")
        });
        publish_network_interval(&mut server, 12);
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 12 && snapshot.selection == selection)
        });
        publish_network_interval(&mut server, 13);
        // Leave an old status/snapshot request in flight while the server is not polled.
        std::thread::sleep(Duration::from_millis(450));
        select_while_server_is_paused(&handle, NetworkSelection::Automatic);
        let minimum = wait_observing_requests(&mut server, &handle, |view| {
            view.text.contains("快照 13") && view.text.contains("采样准备中")
        });
        publish_network_interval(&mut server, 14);
        wait(&mut server, &handle, |view| view.text.contains("快照 14"));
        assert!(
            handle.snapshot().tcp.is_none(),
            "crossing interval cannot be published for {case}"
        );
        assert_eq!(
            minimum, 2,
            "changing {case} must preserve the existing controller lease"
        );
        publish_network_interval(&mut server, 15);
        wait(&mut server, &handle, |view| {
            view.tcp.as_ref().is_some_and(|snapshot| {
                snapshot.sequence == 15 && snapshot.selection == NetworkSelection::Automatic
            })
        });
        assert_eq!(
            handle.snapshot().tcp.as_ref().unwrap().processes[0].upload_bytes,
            1024
        );
        assert!(
            !controller.events().any(|view| view
                .tcp
                .as_ref()
                .is_some_and(|snapshot| matches!(snapshot.sequence, 13 | 14))),
            "old/crossing intervals cannot reach Publisher"
        );
        handle.shutdown(CollectionStopReason::UserExit);
        wait_observing_requests(&mut server, &handle, |view| view.operation == "user_exit");
    }
}

#[test]
fn changed_automatic_choice_survives_pipe_failure_before_its_first_fresh_interval() {
    use crate::service::PipeClient;
    let name = format!(
        r"\\.\pipe\TrafficMonitor-controller-auto-reconnect-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut keeper = PipeClient::connect(&name, std::process::id()).unwrap();
    keeper.request_collection(true).unwrap();
    server.poll().unwrap();
    keeper.receive().unwrap().unwrap();
    publish_network_interval(&mut server, 10);
    let controller = ProcessMonitorController::spawn(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("network reconnect must not elevate"),
        |_| panic!("running fixture must not change SCM"),
    );
    let handle = controller.handle();
    handle.select_network(NetworkSelection::Interface(2));
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 2")
    });
    publish_network_interval(&mut server, 12);
    wait(&mut server, &handle, |view| {
        view.tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.sequence == 12)
    });
    publish_network_interval(&mut server, 13);
    select_while_server_is_paused(&handle, NetworkSelection::Automatic);
    wait(&mut server, &handle, |view| {
        view.text.contains("快照 13") && view.text.contains("采样准备中")
    });

    // The public server boundary rejects an oversized reply by disconnecting only its requester.
    let (mut oversized, topology) = network_interval(15);
    oversized.flows = vec![oversized.flows[0].clone(); 8192];
    assert!(serde_json::to_vec(&oversized).unwrap().len() > 1024 * 1024);
    server.publish_network_snapshot(oversized, Ok(topology));
    wait(&mut server, &handle, |view| {
        view.operation == "snapshot_failed"
    });
    let native_error = handle.snapshot().windows_error;
    keeper.request_status().unwrap();
    server.poll().unwrap();
    assert_eq!(keeper.receive().unwrap().unwrap().requests, 1);

    publish_network_interval(&mut server, 15);
    let minimum = wait_observing_requests(&mut server, &handle, |view| {
        view.text.contains("快照 15") && view.text.contains("采样准备中")
    });
    assert!(
        minimum >= 1,
        "the keeper lease must survive the controller pipe failure"
    );
    publish_network_interval(&mut server, 16);
    wait(&mut server, &handle, |view| view.text.contains("快照 16"));
    assert!(
        handle.snapshot().tcp.is_none(),
        "a fresh connection must retain the pending Automatic boundary"
    );
    publish_network_interval(&mut server, 17);
    wait(&mut server, &handle, |view| {
        view.tcp.as_ref().is_some_and(|snapshot| {
            snapshot.sequence == 17 && snapshot.selection == NetworkSelection::Automatic
        })
    });
    assert_eq!(
        handle.snapshot().tcp.as_ref().unwrap().processes[0].upload_bytes,
        1024
    );
    assert!(
        matches!(native_error, Some(109 | 232 | 233)),
        "preserve the actual Windows pipe error, got {native_error:?}"
    );
    handle.shutdown(CollectionStopReason::UserExit);
}

#[test]
fn initially_unchanged_automatic_does_not_add_a_crossing_interval_delay() {
    use crate::service::PipeClient;
    let name = format!(
        r"\\.\pipe\TrafficMonitor-controller-initial-auto-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut keeper = PipeClient::connect(&name, std::process::id()).unwrap();
    keeper.request_collection(true).unwrap();
    server.poll().unwrap();
    keeper.receive().unwrap().unwrap();
    publish_network_interval(&mut server, 10);
    let controller = ProcessMonitorController::spawn(
        name,
        || {
            Ok(ServiceState::Running {
                pid: std::process::id(),
            })
        },
        |_| panic!("initial selection must not elevate"),
        |_| panic!("running fixture must not change SCM"),
    );
    let handle = controller.handle();
    handle.select_network(NetworkSelection::Automatic);
    handle.request_collection(true);
    wait(&mut server, &handle, |view| {
        view.text.contains("应用请求数 2")
    });
    publish_network_interval(&mut server, 11);
    wait(&mut server, &handle, |view| {
        view.tcp.as_ref().is_some_and(|snapshot| {
            snapshot.sequence == 11 && snapshot.selection == NetworkSelection::Automatic
        })
    });
    assert_eq!(
        handle.snapshot().tcp.as_ref().unwrap().processes[0].upload_bytes,
        1024
    );
    handle.shutdown(CollectionStopReason::UserExit);
}
