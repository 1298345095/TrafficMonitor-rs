//! Serial service communication: SCM recovery, handshake, interval admission and freshness.
use super::{
    CollectionStopReason, Command, FRESHNESS_LIMIT,
    pending::{PendingRequest, reply_deadline},
    projection::{Publisher, Update, capture_text},
};
use crate::{
    monitor::NetworkSelection,
    process_monitor::{CaptureState, ProcessSnapshot},
    service::{CollectionState, PipeClient, ServiceAction, ServiceState},
};
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};
use traffic_monitor_core::capture_retry::CaptureRetry;

#[allow(
    clippy::too_many_lines,
    reason = "single service connection state loop"
)]
pub(super) fn worker_with_service(
    requests: &Receiver<Command>,
    updates: &Publisher,
    pipe_name: &str,
    query: impl Fn() -> std::io::Result<ServiceState>,
    manage: impl Fn(ServiceAction) -> std::io::Result<()>,
    recover: impl Fn(ServiceAction) -> std::io::Result<()>,
) {
    let mut client = None;
    let mut requested = false;
    let mut pending = PendingRequest::Idle;
    let mut previous = String::new();
    let mut failed_operation = false;
    let mut refresh_dirty = false;
    let mut refresh_ms = updates.refresh_ms();
    let mut latest_sequence = None;
    let mut latest_capture_state = None;
    let mut active_requests = 0;
    let origin = Instant::now();
    let mut retry = CaptureRetry::default();
    let mut network_selection = NetworkSelection::Automatic;
    let mut selection_epoch = 0_u64;
    let mut sent_selection_epoch = 0_u64;
    let mut acknowledged_selection_epoch = 0_u64;
    let mut completed_selection_epoch = 0_u64;
    let mut connected_pid = None;
    let mut progress_at = Instant::now();
    // Local history I/O can suspend observation, never native capture freshness.
    // Resume the existing progress-check window without marking delayed rates live.
    let mut resumed_observation_at = Instant::now();
    let mut retired_sessions = std::collections::VecDeque::new();
    let mut service_state: Option<Result<ServiceState, Arc<std::io::Error>>> = None;
    let mut checked_at = Instant::now();
    let mut status_at = Instant::now();
    loop {
        let poll_ms = if requested && client.is_some() {
            40
        } else {
            200
        };
        match requests.recv_timeout(Duration::from_millis(poll_ms)) {
            Ok(Command::Quit(reason)) => {
                updates.requested(false);
                updates.send(Update {
                    text: crate::localization::text(match reason {
                        CollectionStopReason::UserExit => {
                            "ui.application_exited_collection_request_released"
                        }
                        CollectionStopReason::SessionEnding => {
                            "ui.user_session_ended_collection_request_released"
                        }
                    })
                    .into(),
                    operation: match reason {
                        CollectionStopReason::UserExit => "user_exit",
                        CollectionStopReason::SessionEnding => "session_ending",
                    },
                    error: None,
                    tcp: None,
                });
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Command::Request(value)) => {
                service_state = None;
                failed_operation = false;
                previous.clear();
                requested = value;
                updates.requested(value);
                pending = PendingRequest::Idle;
                client = None;
                latest_sequence = None;
                latest_capture_state = None;
                retry = CaptureRetry::default();
                progress_at = Instant::now();
            }
            Ok(Command::SelectNetwork(selection)) => {
                if selection != network_selection {
                    network_selection = selection;
                    selection_epoch = selection_epoch.wrapping_add(1);
                    latest_capture_state = None;
                    // Clear visible rates before draining the outstanding old reply.
                    updates.requested(requested);
                    previous.clear();
                    progress_at = Instant::now();
                }
            }
            Ok(Command::DataRefresh(settings)) => {
                if let Ok(settings) = &settings {
                    refresh_ms = settings.refresh_ms;
                    refresh_dirty = true;
                }
                updates.refresh_settings(settings);
            }
            Ok(Command::Refresh) => {
                service_state = None;
                failed_operation = false;
                previous.clear();
                latest_capture_state = None;
            }
            Ok(Command::Manage(action)) => {
                service_state = None;
                failed_operation = false;
                previous.clear();
                client = None;
                pending = PendingRequest::Idle;
                latest_sequence = None;
                latest_capture_state = None;
                if matches!(action, ServiceAction::Stop | ServiceAction::Uninstall) {
                    requested = false;
                    updates.requested(false);
                }
                updates.send(Update {
                    text: crate::localization::text(
                        "ui.processing_the_service_operation_basic_monitoring_continues",
                    )
                    .into(),
                    operation: "manage",
                    error: None,
                    tcp: None,
                });
                let result = manage(action);
                match result {
                    Ok(()) => {
                        updates.send(Update {
                            text: crate::localization::text(
                                "ui.operation_completed_reading_the_actual_service_state",
                            )
                            .into(),
                            operation: "manage_ok",
                            error: None,
                            tcp: None,
                        });
                    }
                    Err(error) => {
                        let text = if error.raw_os_error() == Some(1223) {
                            crate::localization::text("ui.administrator_authorization_cancelled_basic_monitoring_continues")
                                .to_owned()
                        } else {
                            crate::localization::format(
                                "ui.service_operation_failed_actual_service_state_basic_monitoring_continues",
                                &[&error.to_string(), &format!("{:?}", query())],
                            )
                        };
                        updates.send(Update {
                            text,
                            operation: "manage_failed",
                            error: error.raw_os_error(),
                            tcp: None,
                        });
                        failed_operation = true;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if failed_operation {
            continue;
        }
        if client.is_none() {
            pending = PendingRequest::Idle;
            updates.cadence(None, 0);
            latest_capture_state = None;
        }
        // Fast pipe admission must not multiply SCM reads or the base-monitor cadence.
        let state = match &service_state {
            Some(state) if checked_at.elapsed() < Duration::from_millis(200) => state.clone(),
            _ => {
                let state = query().map_err(Arc::new);
                service_state = Some(state.clone());
                checked_at = Instant::now();
                state
            }
        };
        if updates.stopped() {
            continue;
        }
        let text = match state {
            Ok(ServiceState::Missing) => {
                client = None;
                crate::localization::text("ui.not_installed_basic_monitoring_remains_available_installation_requires_administrator_aut").into()
            }
            Ok(ServiceState::Stopped) => {
                client = None;
                if requested && retry.due(origin.elapsed()) {
                    let attempt = retry.attempt();
                    let result = recover(ServiceAction::Start);
                    let delay = retry.failed(origin.elapsed());
                    updates.send(Update {
                        text: crate::localization::format("ui.service_not_running_automatic_start_attempt_next_check_in_seconds_basic_monitoring_conti", &[&attempt.to_string(), &format!("{result:?}"), &delay.as_secs().to_string()]),
                        operation: "service_start", error: result.err().and_then(|error| error.raw_os_error()), tcp: None,
                    });
                    previous.clear();
                }
                crate::localization::text("ui.service_stopped_process_data_is_unavailable").into()
            }
            Ok(ServiceState::StoppedAfterFailure {
                windows_error,
                service_error,
            }) => {
                client = None;
                let text = crate::localization::format(
                    "ui.service_stopped_unexpectedly_windows_service_error_waiting_for_windows_service_recovery",
                    &[&windows_error.to_string(), &service_error.to_string()],
                );
                if previous != text {
                    updates.send(Update {
                        text: text.clone(),
                        operation: "service_recovery_pending",
                        error: i32::try_from(windows_error).ok(),
                        tcp: None,
                    });
                    previous.clone_from(&text);
                }
                continue;
            }
            Ok(ServiceState::Starting) => crate::localization::text("ui.service_starting").into(),
            Ok(ServiceState::Stopping) => crate::localization::text("ui.service_stopping").into(),
            Ok(ServiceState::Other(value)) => {
                crate::localization::format("ui.service_state", &[&value.to_string()])
            }
            Ok(ServiceState::Running { pid }) => {
                if connected_pid.is_some_and(|previous_pid| previous_pid != pid) {
                    client = None;
                    pending = PendingRequest::Idle;
                    latest_capture_state = None;
                    updates.send(Update {
                        text: crate::localization::text(
                            "ui.service_process_changed_establishing_a_new_collection_session",
                        )
                        .into(),
                        operation: "service_restarted",
                        error: None,
                        tcp: None,
                    });
                }
                connected_pid = Some(pid);
                if client.is_none() {
                    if !retry.due(origin.elapsed()) {
                        continue;
                    }
                    match PipeClient::connect(pipe_name, pid) {
                        Ok(mut value) => {
                            let selection = if selection_epoch == completed_selection_epoch {
                                value.select_network(network_selection)
                            } else {
                                value.select_network_at_boundary(network_selection)
                            };
                            if selection.is_ok() {
                                sent_selection_epoch = selection_epoch;
                                client = Some(value);
                                pending = PendingRequest::Selection(reply_deadline());
                                progress_at = Instant::now();
                            } else {
                                retry.failed(origin.elapsed());
                            }
                        }
                        Err(error) => {
                            let delay = retry.failed(origin.elapsed());
                            let text = crate::localization::format(
                                "ui.service_running_communication_disconnected_retrying_in_seconds",
                                &[&error.to_string(), &delay.as_secs().to_string()],
                            );
                            if text != previous {
                                updates.send(Update {
                                    text: text.clone(),
                                    operation: "connect_failed",
                                    error: error.raw_os_error(),
                                    tcp: None,
                                });
                                previous = text;
                            }
                            continue;
                        }
                    }
                }
                if let Some(value) = client.as_mut() {
                    if pending.is_idle() && refresh_dirty {
                        if value.set_refresh_ms(refresh_ms).is_err() {
                            client = None;
                            retry.failed(origin.elapsed());
                            continue;
                        }
                        refresh_dirty = false;
                        pending = PendingRequest::Refresh(reply_deadline());
                    }
                    if pending.is_idle() && selection_epoch != acknowledged_selection_epoch {
                        if value.select_network_at_boundary(network_selection).is_err() {
                            client = None;
                            retry.failed(origin.elapsed());
                            continue;
                        }
                        sent_selection_epoch = selection_epoch;
                        pending = PendingRequest::Selection(reply_deadline());
                    }
                    if matches!(pending, PendingRequest::Intervals(_)) {
                        // The token is scoped to this nonblocking read/batch, never a later
                        // Manage callback. It clones under a short lock; any queue wait is
                        // exclusively on this background worker, outside UI/view locks.
                        let Some(admission) = updates.begin_history_admission() else {
                            continue;
                        };
                        let received_at = Instant::now();
                        match value.receive_intervals() {
                            Ok(Some(batch)) => {
                                pending = PendingRequest::Idle;
                                if selection_epoch != acknowledged_selection_epoch {
                                    // The reply belongs to the choice in effect before the command.
                                    // Drain its frame, but never publish or retain its interval.
                                    continue;
                                }
                                updates.cadence(
                                    (!refresh_dirty).then_some(batch.refresh_ms),
                                    batch.lost_intervals,
                                );
                                if batch.lost_intervals > 0 {
                                    retry.interrupted();
                                    let mut gap = ProcessSnapshot::idle();
                                    gap.state = CaptureState::Interrupted;
                                    gap.error = Some(super::super::CaptureError {
                                        operation: "interval delivery".into(),
                                        windows_error: None,
                                        message: format!(
                                            "{} completed intervals lost; retained totals are partial",
                                            batch.lost_intervals
                                        ),
                                    });
                                    updates.send(Update {
                                        text: gap.error.as_ref().unwrap().message.clone(),
                                        operation: "interval_loss",
                                        error: None,
                                        tcp: Some(gap),
                                    });
                                }
                                if batch.snapshots.is_empty()
                                    && requested
                                    && progress_at.max(resumed_observation_at).elapsed()
                                        >= FRESHNESS_LIMIT
                                {
                                    updates.send(Update {
                                        text: crate::localization::text(
                                            "ui.snapshot_progress_stalled_process_data_is_unavailable_reconnecting",
                                        )
                                        .into(),
                                        operation: "snapshot_stalled",
                                        error: None,
                                        tcp: None,
                                    });
                                    updates.cadence(None, 0);
                                    client = None;
                                    retry.failed(origin.elapsed());
                                    continue;
                                }
                                let mut stalled = false;
                                for snapshot in batch.snapshots {
                                    let sequence =
                                        (snapshot.session_id, snapshot.sequence, snapshot.state);
                                    let state = (
                                        snapshot.session_id,
                                        snapshot.state,
                                        snapshot.error.clone(),
                                    );
                                    let old_session =
                                        latest_sequence.as_ref().map(|(session, _, _)| *session);
                                    let valid = (snapshot.session_id != 0 || !requested)
                                        && !retired_sessions.contains(&snapshot.session_id)
                                        && latest_sequence.as_ref().is_none_or(
                                            |(session, seq, capture)| {
                                                *session != snapshot.session_id
                                                    || snapshot.sequence > *seq
                                                    || (snapshot.sequence == *seq
                                                        && snapshot.state != *capture)
                                            },
                                        );
                                    if valid {
                                        let available = snapshot.state.has_ranking_rates();
                                        let text = crate::localization::format(
                                            "ui.service_available_application_requests",
                                            &[
                                                &active_requests.to_string(),
                                                &capture_text(&snapshot),
                                            ],
                                        );
                                        let admission_result = updates.send_admitted(
                                            Update {
                                                text,
                                                operation: if latest_capture_state.as_ref()
                                                    == Some(&state)
                                                {
                                                    "tcp_sample"
                                                } else {
                                                    "capture_state"
                                                },
                                                error: snapshot
                                                    .error
                                                    .as_ref()
                                                    .and_then(|error| error.windows_error),
                                                // Preserve typed capture state for the worker summaries;
                                                // Publisher exposes raw rates only for Available snapshots.
                                                tcp: Some(snapshot),
                                            },
                                            &admission,
                                            received_at,
                                        );
                                        let admitted = match admission_result {
                                            Ok(admitted) => admitted,
                                            Err(error) => {
                                                updates.send(Update {
                                                    text: format!(
                                                        "history interval admission failed: {error}"
                                                    ),
                                                    operation: "history_admission_failed",
                                                    error: error.raw_os_error(),
                                                    tcp: None,
                                                });
                                                stalled = true;
                                                break;
                                            }
                                        };
                                        stalled = false;
                                        if let Some(old) =
                                            old_session.filter(|old| *old != sequence.0)
                                        {
                                            retired_sessions.push_back(old);
                                            if retired_sessions.len() > 16 {
                                                retired_sessions.pop_front();
                                            }
                                        }
                                        progress_at = received_at;
                                        if admitted.waited {
                                            resumed_observation_at = Instant::now();
                                        }
                                        if available && admitted.live {
                                            completed_selection_epoch = selection_epoch;
                                            retry.healthy(origin.elapsed());
                                        } else {
                                            retry.interrupted();
                                        }
                                        previous = admitted.text;
                                        latest_sequence = Some(sequence);
                                        latest_capture_state = Some(state);
                                    } else if requested
                                        && progress_at.max(resumed_observation_at).elapsed()
                                            >= FRESHNESS_LIMIT
                                        && snapshot.state.has_ranking_rates()
                                    {
                                        updates.send(Update {
                                            text: crate::localization::text(
                                                "ui.snapshot_progress_stalled_process_data_is_unavailable_reconnecting",
                                            )
                                            .into(),
                                            operation: "snapshot_stalled",
                                            error: None,
                                            tcp: None,
                                        });
                                        stalled = true;
                                        latest_capture_state = None;
                                        retry.failed(origin.elapsed());
                                    }
                                }
                                if stalled {
                                    client = None;
                                } else if !refresh_dirty
                                    && !updates.stopped()
                                    && selection_epoch == acknowledged_selection_epoch
                                    && status_at.elapsed() < Duration::from_secs(1)
                                {
                                    // Drain bounded frames promptly; UI readers still only see the
                                    // latest view after every included interval has been admitted.
                                    match value.request_intervals() {
                                        Ok(()) => {
                                            pending = PendingRequest::Intervals(reply_deadline());
                                        }
                                        Err(error) => {
                                            updates.send(Update {
                                                text: crate::localization::format(
                                                    "ui.process_snapshot_connection_failed",
                                                    &[&error.to_string()],
                                                ),
                                                operation: "snapshot_failed",
                                                error: error.raw_os_error(),
                                                tcp: None,
                                            });
                                            client = None;
                                            previous.clear();
                                            retry.failed(origin.elapsed());
                                        }
                                    }
                                }
                                continue;
                            }
                            Ok(None) if !pending.expired() => {
                                continue;
                            }
                            result => {
                                let (text, error) = match result {
                                    Err(error) => (
                                        crate::localization::format(
                                            "ui.process_snapshot_connection_failed",
                                            &[&error.to_string()],
                                        ),
                                        error.raw_os_error(),
                                    ),
                                    _ => (
                                        crate::localization::text(
                                            "ui.process_snapshot_response_timed_out",
                                        )
                                        .into(),
                                        Some(1460),
                                    ),
                                };
                                updates.send(Update {
                                    text,
                                    operation: "snapshot_failed",
                                    error,
                                    tcp: None,
                                });
                                client = None;
                                retry.failed(origin.elapsed());
                                previous.clear();
                                latest_capture_state = None;
                                continue;
                            }
                        }
                    }
                    match value.receive() {
                        Ok(Some(status)) => {
                            if matches!(pending, PendingRequest::Selection(_)) {
                                acknowledged_selection_epoch = sent_selection_epoch;
                                pending = PendingRequest::Idle;
                                if selection_epoch != acknowledged_selection_epoch {
                                    continue;
                                }
                                if value.set_refresh_ms(refresh_ms).is_err() {
                                    client = None;
                                    retry.failed(origin.elapsed());
                                }
                                refresh_dirty = false;
                                pending = PendingRequest::Refresh(reply_deadline());
                                continue;
                            }
                            if matches!(pending, PendingRequest::Refresh(_)) {
                                if value.request_collection(requested).is_err() {
                                    client = None;
                                    retry.failed(origin.elapsed());
                                }
                                pending = PendingRequest::Collection(reply_deadline());
                                continue;
                            }
                            active_requests = status.requests;
                            status_at = Instant::now();
                            updates.cadence(
                                (requested && !refresh_dirty && status.refresh_ms != 0)
                                    .then_some(status.refresh_ms),
                                0,
                            );
                            pending = PendingRequest::Idle;
                            if selection_epoch != acknowledged_selection_epoch {
                                continue;
                            }
                            if requested && value.request_intervals().is_ok() {
                                pending = PendingRequest::Intervals(reply_deadline());
                            }
                            if requested && latest_capture_state.is_some() {
                                previous.clone()
                            } else {
                                crate::localization::format(
                                    "ui.service_available_application_requests_preparing_process_network_collection",
                                    &[
                                        crate::localization::text(
                                            if status.state == CollectionState::Idle {
                                                "ui.idle"
                                            } else {
                                                "ui.collection_request_received"
                                            },
                                        ),
                                        &status.requests.to_string(),
                                    ],
                                )
                            }
                        }
                        Ok(None) => {
                            if pending.expired() {
                                client = None;
                                retry.failed(origin.elapsed());
                                crate::localization::text(
                                    "ui.service_response_timed_out_reconnecting",
                                )
                                .into()
                            } else {
                                if pending.is_idle() {
                                    if value.request_status().is_err() {
                                        client = None;
                                    }
                                    pending = PendingRequest::Status(reply_deadline());
                                }
                                if previous.is_empty() {
                                    crate::localization::text("ui.connecting").into()
                                } else {
                                    previous.clone()
                                }
                            }
                        }
                        Err(error) => {
                            client = None;
                            retry.failed(origin.elapsed());
                            latest_capture_state = None;
                            crate::localization::format(
                                "ui.service_disconnected_basic_monitoring_continues",
                                &[&error.to_string()],
                            )
                        }
                    }
                } else {
                    crate::localization::text("ui.connecting").into()
                }
            }
            Err(error) => {
                client = None;
                crate::localization::format(
                    "ui.could_not_read_the_service_state",
                    &[&error.to_string()],
                )
            }
        };
        if text != previous {
            if client.is_none() {
                updates.cadence(None, 0);
            }
            updates.send(Update {
                text: text.clone(),
                operation: "state",
                error: None,
                tcp: None,
            });
            previous = text;
        }
    }
    // Only desktop-owner shutdown releases this application's request.
    drop(client);
}
