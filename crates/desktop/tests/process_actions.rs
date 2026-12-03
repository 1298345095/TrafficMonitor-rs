use std::{collections::BTreeSet, sync::Arc};
use traffic_monitor_rs::{
    process_actions::{Action, ActionOutcome, ActionRequest, ActionTarget, ActionWorker, perform},
    process_details::{ProcessDetailsModel, ProcessSort},
    process_monitor::{
        CaptureState, ConnectionSnapshot, ProcessConnections, ProcessIdentity, ProcessSnapshot,
        ProcessTraffic,
    },
};

fn snapshot() -> ProcessSnapshot {
    let identities: Vec<_> = [40, 41]
        .into_iter()
        .map(|pid| ProcessIdentity {
            pid,
            started_at_100ns: Some(u64::from(pid)),
            name: "same.exe".into(),
        })
        .collect();
    ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: identities
            .iter()
            .map(|identity| ProcessTraffic {
                identity: identity.clone(),
                upload_bytes: 13,
                download_bytes: 7,
            })
            .collect(),
        connections: Some(Arc::new(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            errors: vec![],
            truncated: false,
            processes: identities
                .into_iter()
                .map(|identity| ProcessConnections {
                    path: Some(format!("C:/fixture/{}/same.exe", identity.pid)),
                    identity,
                    path_error: None,
                    rows: vec![],
                    rows_complete: true,
                })
                .collect(),
        })),
        ..ProcessSnapshot::idle()
    }
}

#[test]
fn file_dispatch_is_background_and_reports_the_frozen_target_after_selection_changes() {
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot()));
    let rows = model.rows(
        ProcessSort::Pid,
        false,
        &BTreeSet::from(["same.exe".into()]),
    );
    let selected = ActionTarget::from_row(&model, &rows[1]).unwrap();
    let (release, releases) = mpsc::channel();
    let (started, starts) = mpsc::channel();
    let mut worker = ActionWorker::with_executor(move |_| {
        started.send(()).unwrap();
        releases.recv().unwrap();
        ActionOutcome::Dispatched
    })
    .unwrap();
    let now = Instant::now();
    worker
        .submit(ActionRequest {
            target: selected.clone(),
            action: Action::Properties,
        })
        .unwrap();
    assert!(now.elapsed() < Duration::from_millis(100));
    starts.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(worker.poll().is_none());
    assert!(
        worker
            .submit(ActionRequest {
                target: ActionTarget::from_row(&model, &rows[2]).unwrap(),
                action: Action::LocateFile
            })
            .is_err()
    );
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let result = loop {
        if let Some(result) = worker.poll() {
            break result;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(result.request.target, selected);
    assert_eq!(result.request.action, Action::Properties);
    assert_eq!(result.outcome, ActionOutcome::Dispatched);
    worker
        .submit(ActionRequest {
            target: selected.clone(),
            action: Action::LocateFile,
        })
        .unwrap();
    starts.recv_timeout(Duration::from_secs(5)).unwrap();
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let located = loop {
        if let Some(result) = worker.poll() {
            break result;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(located.request.target, selected);
    assert_eq!(located.request.action, Action::LocateFile);
    assert_eq!(located.outcome, ActionOutcome::Dispatched);
}

#[test]
fn missing_and_deleted_file_have_explicit_failure_without_shell_dispatch() {
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot()));
    let rows = model.rows(
        ProcessSort::Pid,
        false,
        &BTreeSet::from(["same.exe".into()]),
    );
    let mut target = ActionTarget::from_row(&model, &rows[1]).unwrap();
    target.path = None;
    assert!(
        perform(&ActionRequest {
            target: target.clone(),
            action: Action::LocateFile
        })
        .text()
        .contains("路径")
    );
    let deleted = std::env::temp_dir().join(format!(
        "ticket38 中文 deleted file {}.exe",
        std::process::id()
    ));
    std::fs::write(&deleted, b"fixture").unwrap();
    target.path = Some(deleted.clone());
    std::fs::remove_file(&deleted).unwrap();
    let result = perform(&ActionRequest {
        target,
        action: Action::Properties,
    });
    assert!(matches!(
        result,
        ActionOutcome::Failed {
            windows_error: Some(2 | 3),
            ..
        }
    ));
    assert!(result.text().contains("文件"));
}

#[test]
fn confirmed_exit_keeps_final_interval_once_and_does_not_mark_reused_pid_or_group_ended() {
    let mut snapshot = snapshot();
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot));
    let ended = snapshot.processes[0].identity.clone();
    model.mark_exited(&ended);
    snapshot.sequence = 2;
    snapshot.processes[0].upload_bytes = 5;
    snapshot.processes[0].download_bytes = 3;
    snapshot.processes[1].upload_bytes = 2;
    snapshot.processes[1].download_bytes = 1;
    model.update(Some(&snapshot));
    model.update(Some(&snapshot));
    let expanded = BTreeSet::from(["same.exe".into()]);
    let rows = model.rows(ProcessSort::Pid, false, &expanded);
    assert_eq!(rows[0].upload_total, 33);
    assert_eq!(rows[1].upload_total, 18);
    assert_eq!(rows[1].download_total, 10);
    assert_eq!(rows[1].upload_rate, Some(0.0));
    assert!(!rows[1].active);
    assert_eq!(rows[2].upload_rate, Some(2.0));
    assert!(model.is_exited(&ended));
    assert!(model.connection_details(&ended).is_none());
    snapshot.sequence = 3;
    snapshot.processes[0].identity.started_at_100ns = Some(400);
    snapshot.processes[0].upload_bytes = 11;
    let replacement = snapshot.processes[0].identity.clone();
    model.update(Some(&snapshot));
    assert!(!model.is_exited(&replacement));
    let rows = model.rows(ProcessSort::Pid, false, &expanded);
    assert_eq!(
        rows.iter()
            .find(|row| row.identity.as_ref() == Some(&replacement))
            .unwrap()
            .upload_total,
        11
    );
    assert_eq!(
        rows.iter()
            .find(|row| row.identity.as_ref() == Some(&ended))
            .unwrap()
            .upload_total,
        18
    );
}

#[test]
fn desktop_activity_replacement_keeps_confirmed_exit_without_changing_collector_history() {
    use std::{cell::RefCell, rc::Rc};
    let mut snapshot = snapshot();
    let mut authoritative = ProcessDetailsModel::default();
    authoritative.update(Some(&snapshot));
    let displayed = Rc::new(RefCell::new(authoritative.clone()));
    let ended = snapshot.processes[0].identity.clone();
    displayed.borrow_mut().mark_exited(&ended);
    snapshot.sequence = 2;
    snapshot.processes[0].upload_bytes = 5;
    snapshot.processes[0].download_bytes = 3;
    authoritative.update(Some(&snapshot));
    authoritative.update(Some(&snapshot));
    // Same public replacement seam used by desktop::State::refresh_process_details.
    displayed
        .borrow_mut()
        .replace_activity(authoritative.clone());
    assert!(displayed.borrow().is_exited(&ended));
    assert!(
        !authoritative.is_exited(&ended),
        "native UI outcome must not rewrite collector state"
    );
    let expanded = BTreeSet::from(["same.exe".into()]);
    let rows = displayed.borrow().rows(ProcessSort::Pid, false, &expanded);
    let ended_row = rows
        .iter()
        .find(|row| row.identity.as_ref() == Some(&ended))
        .unwrap();
    assert_eq!(
        (
            ended_row.upload_total,
            ended_row.download_total,
            ended_row.upload_rate
        ),
        (18, 10, Some(0.0))
    );
    assert!(displayed.borrow().connection_details(&ended).is_none());
    snapshot.sequence = 3;
    snapshot.processes[0].identity.started_at_100ns = Some(400);
    let replacement = snapshot.processes[0].identity.clone();
    authoritative.update(Some(&snapshot));
    displayed
        .borrow_mut()
        .replace_activity(authoritative.clone());
    assert!(displayed.borrow().is_exited(&ended));
    assert!(!displayed.borrow().is_exited(&replacement));
    displayed
        .borrow_mut()
        .replace_activity(ProcessDetailsModel::default());
    assert!(
        !displayed.borrow().is_exited(&ended),
        "overlay cannot retain an identity absent from authoritative activity"
    );
}

#[test]
fn group_requires_explicit_member_and_frozen_member_keeps_its_instance_and_file() {
    let mut snapshot = snapshot();
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot));
    let group = model
        .rows(ProcessSort::Pid, false, &BTreeSet::new())
        .remove(0);
    assert!(
        ActionTarget::from_row(&model, &group)
            .unwrap_err()
            .contains("成员")
    );
    let expanded = BTreeSet::from(["same.exe".into()]);
    let rows = model.rows(ProcessSort::Pid, false, &expanded);
    let selected = ActionTarget::from_row(&model, &rows[1]).unwrap();
    snapshot.sequence = 2;
    snapshot.processes[0].identity.started_at_100ns = Some(400);
    Arc::make_mut(snapshot.connections.as_mut().unwrap()).processes[0].path =
        Some("C:/replacement.exe".into());
    model.update(Some(&snapshot));
    assert_eq!(selected.identity.pid, 40);
    assert_eq!(selected.identity.started_at_100ns, Some(40));
    assert_eq!(
        selected.path.unwrap().to_string_lossy(),
        "C:/fixture/40/same.exe"
    );
}
