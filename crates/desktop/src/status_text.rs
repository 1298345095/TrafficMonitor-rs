//! Localized service and database status projections shared by `WinUI` views.
use crate::{
    geolocation::update::{FamilyUpdate, GeoUpdateStatus, UpdatePhase},
    localization as l10n,
    localization::{format as localized, text as tr},
    process_details::format_process_start,
    process_monitor::{CaptureDescription, CaptureState, ProcessSnapshot},
};
pub fn traffic_text(snapshot: Option<&ProcessSnapshot>, status: &str) -> String {
    snapshot.map_or_else(|| status.to_owned(), interval_traffic_text)
}
#[must_use]
pub fn refresh_text(view: &crate::process_monitor::ProcessMonitorView) -> String {
    let settings = &view.refresh;
    let desired = settings.settings.as_ref().map_or_else(
        || "?".to_owned(),
        |settings| {
            use crate::process_refresh::RefreshOrigin;
            let origin = l10n::text(match settings.origin {
                RefreshOrigin::Default => "ui.no_choice_default",
                RefreshOrigin::Native => "ui.explicit_native_choice",
                RefreshOrigin::Imported => "ui.original_imported_value",
                RefreshOrigin::Existing => "ui.existing_value",
            });
            format!("{} ms ({origin})", settings.refresh_ms)
        },
    );
    let effective = settings.effective_ms.map_or_else(
        || {
            l10n::text(
                "ui.pending_collection_request_and_service_confirmation_base_monitoring_continues",
            )
            .to_owned()
        },
        |ms| format!("{ms} ms"),
    );
    let mut text = l10n::format(
        "ui.process_data_refresh_configured_effective_multiple_requests_use_the_fastest_period",
        &[&desired, &effective],
    );
    if let Some(error) = &settings.error {
        text.push_str("\r\n");
        text.push_str(error);
    }
    if settings.lost_intervals > 0 {
        text.push_str(&l10n::format(
            "ui.delivery_lost_intervals_totals_include_only_admitted_data",
            &[&settings.lost_intervals.to_string()],
        ));
    }
    text
}
fn interval_traffic_text(snapshot: &ProcessSnapshot) -> String {
    let tcp = snapshot
        .capture_source
        .as_ref()
        .is_some_and(|source| source.mode == crate::process_monitor::CaptureMode::TcpEStats);
    let source = snapshot
        .capture_source
        .as_ref()
        .map_or_else(String::new, |source| {
            format!("{}\r\n", source.description())
        });
    if snapshot.state != CaptureState::Available {
        let state = l10n::text(match snapshot.state {
            CaptureState::Idle => "ui.collection_idle",
            CaptureState::Starting => "ui.preparing_to_sample",
            CaptureState::Available => "ui.available",
            CaptureState::Partial => "ui.partial_network_attribution",
            CaptureState::Interrupted => "ui.sampling_interrupted_rates_unavailable",
            CaptureState::Failed => "ui.collection_failed_rates_unavailable",
        });
        return format!("{source}{state}");
    }
    let mut text = source;
    text.push_str(&l10n::format(
        "ui.sample_time_unix_ms_actual_interval_s_process_pid_creation_time_upload_b_s_download_b_s",
        &[
            &snapshot.sampled_at_unix_ms.to_string(),
            &format!(
                "{:.3}",
                std::time::Duration::from_nanos(snapshot.interval_ns).as_secs_f64()
            ),
        ],
    ));
    for row in &snapshot.processes {
        use std::fmt::Write as _;
        let _ = write!(
            text,
            "{} / {} / {}     {:.0}     {:.0}\r\n",
            row.identity.name,
            row.identity.pid,
            format_process_start(row.identity.started_at_100ns),
            row.upload_bytes_per_second(snapshot.interval_ns)
                .unwrap_or_default(),
            row.download_bytes_per_second(snapshot.interval_ns)
                .unwrap_or_default()
        );
    }
    if snapshot.processes.is_empty() {
        text.push_str(l10n::text(if tcp {
            "ui.no_traditional_tcp_udp_counter_increments_were_observed_in_this_interval"
        } else {
            "ui.no_tcp_udp_data_was_observed_in_this_interval"
        }));
    }
    if !tcp {
        text.push_str(l10n::text("ui.counts_etw_tcp_udp_send_recv_size_ipv4_ipv6_without_adding_retransmission_copy_events_th"));
    }
    text
}
#[must_use]
pub fn geo_status(status: &GeoUpdateStatus) -> String {
    let mut text = String::new();
    for family in [&status.ipv4, &status.ipv6] {
        let availability = if family.available {
            tr("ui.current_database_is_available")
        } else if family.database_error.is_none()
            && matches!(
                family.phase,
                UpdatePhase::Idle | UpdatePhase::Checking | UpdatePhase::Disabled
            )
        {
            tr("ui.database_has_not_been_checked")
        } else {
            tr("ui.no_usable_database")
        };
        let phase = match family.phase {
            UpdatePhase::Idle => tr("ui.waiting_to_check"),
            UpdatePhase::Checking => tr("ui.checking"),
            UpdatePhase::Downloading => tr("ui.downloading_2"),
            UpdatePhase::Current => tr("ui.not_due_for_an_update"),
            UpdatePhase::Updated => tr("ui.update_succeeded"),
            UpdatePhase::Failed => tr("ui.update_failed"),
            UpdatePhase::Disabled => tr("ui.disabled_3"),
        };
        text.push_str(&localized(
            "ui.message_5",
            &[family.family.name(), tr(availability), tr(phase)],
        ));
        if let Some(source) = &family.source {
            text.push_str(&localized("ui.source", &[source]));
        }
        append_failure(&mut text, family);
    }
    text
}
fn append_failure(text: &mut String, family: &FamilyUpdate) {
    if let Some(error) = &family.update_error {
        text.push_str(&localized("ui.update_detail", &[&error.to_string()]));
    }
    if let Some(error) = &family.database_error {
        text.push_str(&localized("ui.local_database", &[&error.to_string()]));
    }
}

#[cfg(test)]
mod capture_status_tests {
    use super::*;
    #[test]
    fn tcp_fallback_text_does_not_claim_etw_udp_or_retransmission_exclusion() {
        use traffic_monitor_rs::process_monitor::{
            CaptureMode, CaptureSource, TcpCoverage, TcpFamily,
        };
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.state = CaptureState::Available;
        snapshot.interval_ns = 1_000_000_000;
        snapshot.capture_source = Some(CaptureSource {
            mode: CaptureMode::TcpEStats,
            session_name: None,
            session_guid: None,
            owner: None,
            configured_network: false,
            network_schemas: Vec::new(),
            heartbeat_verified: false,
            unavailable: None,
            tcp: Some(TcpCoverage {
                families: vec![TcpFamily::Ipv4, TcpFamily::Ipv6],
                counter_state: CaptureState::Available,
                readable_connections: 1,
                baseline_connections: 0,
                unreadable_connections: 0,
                discarded_baselines: 0,
                counter_error: None,
                etw_error: None,
                udp: None,
                fallback_reason: None,
            }),
        });
        let text = traffic_text(Some(&snapshot), "status");
        assert!(text.contains("UDP 不支持") && text.contains("含重传"));
        assert!(!text.contains("统计 ETW TCP/UDP"));
        assert!(!text.contains("不叠加重传"));
    }
    #[test]
    fn scrollable_traffic_text_keeps_foreign_capability_reason_readable_without_rates() {
        use traffic_monitor_rs::process_monitor::{AttachmentReason, CaptureMode, CaptureSource};
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.state = CaptureState::Interrupted;
        snapshot.capture_source = Some(CaptureSource {
            mode: CaptureMode::AttachedReadOnly,
            session_name: Some("controlled foreign".into()),
            session_guid: Some("fixture".into()),
            owner: None,
            configured_network: true,
            network_schemas: Vec::new(),
            heartbeat_verified: false,
            unavailable: Some(AttachmentReason::HeartbeatUnverified),
            tcp: None,
        });
        let text = traffic_text(Some(&snapshot), "status");
        assert!(text.contains("只读附加"));
        assert!(text.contains("未验证同路径心跳"));
        assert!(text.contains("占用者未知"));
        assert!(!text.contains("0 B/s"));
        let status = snapshot.capture_source.as_ref().unwrap().description();
        let unavailable = traffic_text(None, &status);
        assert_eq!(
            unavailable, status,
            "unavailable source information survives when the controller withholds raw rates"
        );
    }
}
