use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_monitor::ProcessIdentity,
    process_signatures::{ProcessSignatureCache, SignatureResult, SignatureTarget},
};

fn target(birth: u64) -> SignatureTarget {
    SignatureTarget {
        identity: ProcessIdentity {
            pid: 12,
            started_at_100ns: Some(birth),
            name: "fixture.exe".into(),
        },
        path: PathBuf::from("fixture.exe"),
    }
}

#[test]
fn signature_is_pending_without_waiting_and_late_pid_result_does_not_replace_new_lifetime() {
    let (started, starts) = mpsc::channel();
    let (release, releases) = mpsc::channel();
    let mut cache = ProcessSignatureCache::with_verifier(move |_| {
        started.send(()).unwrap();
        releases.recv().unwrap();
        SignatureResult::Unsigned
    })
    .unwrap();
    let now = Instant::now();
    let old = target(10);
    cache.refresh(std::slice::from_ref(&old), now);
    assert_eq!(cache.result(&old), SignatureResult::Pending);
    starts.recv_timeout(Duration::from_secs(5)).unwrap();
    let new = target(20);
    cache.refresh(std::slice::from_ref(&new), now);
    release.send(()).unwrap();
    starts.recv_timeout(Duration::from_secs(5)).unwrap();
    cache.poll();
    assert_eq!(cache.result(&new), SignatureResult::Pending);
    assert_eq!(
        cache.result(&old),
        SignatureResult::Unavailable {
            operation: "process/path no longer current".into(),
            status: None
        }
    );
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while cache.result(&new) == SignatureResult::Pending && Instant::now() < deadline {
        cache.poll();
        std::thread::yield_now();
    }
    assert_eq!(cache.result(&new), SignatureResult::Unsigned);
}

fn wait(cache: &mut ProcessSignatureCache, target: &SignatureTarget) -> SignatureResult {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        cache.poll();
        let result = cache.result(target);
        if result != SignatureResult::Pending || Instant::now() >= deadline {
            return result;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn offline_unsigned_executable_and_missing_file_have_distinct_results() {
    let mut cache = ProcessSignatureCache::start().unwrap();
    let mut unsigned = target(30);
    unsigned.path = std::env::current_exe().unwrap();
    let mut missing = target(40);
    missing.path = unsigned
        .path
        .with_file_name("ticket37-intentionally-missing.exe");
    cache.refresh(&[unsigned.clone(), missing.clone()], Instant::now());
    assert_eq!(wait(&mut cache, &unsigned), SignatureResult::Unsigned);
    assert!(
        matches!(wait(&mut cache, &missing), SignatureResult::Unavailable { operation, status: Some(_) } if operation == "open file")
    );
}

#[test]
fn collapsed_group_requires_all_member_signatures_and_keeps_mixed_publishers_distinct() {
    use traffic_monitor_rs::process_signatures::signature_group_text;
    let microsoft = SignatureResult::Verified {
        publisher: "Microsoft Corporation".into(),
        microsoft: true,
        catalog: false,
    };
    assert!(
        signature_group_text(&[microsoft.clone(), SignatureResult::Pending]).contains("未全确认")
    );
    assert!(signature_group_text(&[microsoft.clone(), SignatureResult::Unsigned]).contains("混合"));
    assert_eq!(
        signature_group_text(&[SignatureResult::Unsigned, SignatureResult::Unsigned]),
        "未签名"
    );
    assert_eq!(
        signature_group_text(&[microsoft.clone(), microsoft.clone()]),
        microsoft.text()
    );
}

#[test]
fn bounded_background_queue_eventually_observes_every_member_before_rechecking_earlier_rows() {
    let (release, releases) = mpsc::channel();
    let mut cache = ProcessSignatureCache::with_verifier(move |_| {
        releases.recv().unwrap();
        SignatureResult::Unsigned
    })
    .unwrap();
    let targets: Vec<_> = (1..=40).map(target).collect();
    let now = Instant::now();
    for round in 0..4 {
        cache.refresh(&targets, now + Duration::from_secs(round * 4));
        let pending = targets
            .iter()
            .filter(|target| cache.is_checking(target))
            .count();
        for _ in 0..pending {
            release.send(()).unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while targets.iter().any(|target| cache.is_checking(target)) && Instant::now() < deadline {
            cache.poll();
            std::thread::yield_now();
        }
    }
    assert!(
        targets
            .iter()
            .all(|target| cache.result(target) == SignatureResult::Unsigned)
    );
}

#[test]
fn collapsed_signature_members_follow_unicode_grouping_and_exclude_unresolved_observations() {
    use traffic_monitor_rs::{
        process_details::{ProcessDetailsModel, ProcessSort},
        process_monitor::{CaptureState, ProcessSnapshot, ProcessTraffic},
    };
    let identities = [
        (1, Some(10), "Ä.exe"),
        (2, Some(20), "ä.exe"),
        (3, None, "ä.exe"),
    ];
    let snapshot = ProcessSnapshot {
        session_id: 1,
        sequence: 1,
        state: CaptureState::Available,
        interval_ns: 1_000_000_000,
        processes: identities
            .into_iter()
            .map(|(pid, started_at_100ns, name)| ProcessTraffic {
                identity: ProcessIdentity {
                    pid,
                    started_at_100ns,
                    name: name.into(),
                },
                upload_bytes: 1,
                download_bytes: 0,
            })
            .collect(),
        ..ProcessSnapshot::idle()
    };
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot));
    let rows = model.rows(
        ProcessSort::Name,
        false,
        &std::collections::BTreeSet::default(),
    );
    let group = rows.iter().find(|row| row.group).unwrap();
    assert_eq!(group.count, 2);
    assert_eq!(
        model
            .members(group)
            .iter()
            .map(|identity| identity.pid)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
}
