//! Localized desktop text for shared capture metadata.
use super::{
    AttachmentReason, CaptureError, CaptureMode, CaptureSource, CaptureState, FallbackReason,
    TcpCoverage, UdpCoverage,
};

pub trait CaptureDescription {
    fn description(&self) -> String;
}

impl CaptureDescription for CaptureSource {
    fn description(&self) -> String {
        use crate::localization as l10n;
        let mode = l10n::text(match self.mode {
            CaptureMode::Owned => "ui.owned_etw_session",
            CaptureMode::AttachedReadOnly => "ui.read_only_attached_etw_session",
            CaptureMode::TcpEStats => {
                return self.tcp.as_ref().map_or_else(
                    || {
                        l10n::text("ui.traditional_tcp_estats_counter_state_is_not_verified_yet")
                            .into()
                    },
                    TcpCoverage::description,
                );
            }
        });
        let owner = self
            .owner
            .as_deref()
            .unwrap_or_else(|| l10n::text("ui.owner_unknown"));
        let capability = l10n::text(if self.configured_network {
            "ui.configuration_supports_tcp_udp_ipv4_ipv6_and_process_events"
        } else {
            "ui.required_real_time_network_configuration_unavailable"
        });
        let health = l10n::text(match self.unavailable {
            Some(AttachmentReason::NotRealTime) => "ui.the_external_session_is_not_real_time",
            Some(AttachmentReason::MissingSystemNetworkOrProcessEvents) => {
                "ui.the_external_session_lacks_required_network_or_process_event_configuration"
            }
            Some(AttachmentReason::HeartbeatUnverified) => {
                "ui.same_consumer_heartbeat_unverified_process_traffic_unavailable"
            }
            Some(AttachmentReason::EstablishingBaseline) => {
                "ui.establishing_a_new_real_time_sampling_baseline"
            }
            Some(AttachmentReason::SessionChanged) => {
                "ui.the_external_session_changed_checking_again"
            }
            Some(AttachmentReason::SessionUnavailable) => {
                "ui.external_session_or_consumer_unavailable_capabilities_unknown"
            }
            Some(AttachmentReason::ConsumerProgressUnconfirmed) => {
                "ui.attached_consumer_progress_unconfirmed_reopening_this_consumer"
            }
            None if self.heartbeat_verified => "ui.same_consumer_heartbeat_verified",
            None => "ui.verifying_same_consumer_heartbeat",
        });
        if self.mode == CaptureMode::Owned {
            return l10n::format(
                "ui.message",
                &[
                    mode,
                    self.session_name.as_deref().unwrap_or("-"),
                    owner,
                    capability,
                    health,
                ],
            );
        }
        let observed = if self.network_schemas.is_empty() {
            l10n::text("ui.no_network_records_observed_yet").to_owned()
        } else {
            self.network_schemas.join(", ")
        };
        l10n::format(
            "ui.observed",
            &[
                mode,
                self.session_name.as_deref().unwrap_or("-"),
                owner,
                capability,
                health,
                &observed,
            ],
        )
    }
}

impl CaptureDescription for TcpCoverage {
    fn description(&self) -> String {
        use crate::localization as l10n;
        let state = l10n::text(match self.counter_state {
            CaptureState::Available => "ui.adjacent_tcp_counter_deltas_verified",
            CaptureState::Partial => "ui.partial_network_attribution",
            CaptureState::Starting => "ui.establishing_tcp_connection_baselines",
            CaptureState::Interrupted => "ui.tcp_counter_interval_incomplete_rates_unavailable",
            CaptureState::Failed => "ui.tcp_counter_read_failed_rates_unavailable",
            CaptureState::Idle => "ui.tcp_polling_is_disabled",
        });
        let mut text = l10n::format(
            "ui.traditional_tcp_estats_ipv4_ipv6_polls_databytesin_out_only_for_established_non_loopback",
            &[
                state,
                &self.readable_connections.to_string(),
                &self.baseline_connections.to_string(),
                &self.unreadable_connections.to_string(),
                &self.discarded_baselines.to_string(),
            ],
        );
        if let Some(error) = &self.counter_error {
            text.push_str(&l10n::format("ui.counters", &[&error_text(error)]));
        }
        if let Some(error) = &self.etw_error {
            text.push_str(&l10n::format("ui.last_etw_state", &[&error_text(error)]));
        }
        if let Some(udp) = &self.udp {
            text.push_str(&udp.description());
        } else {
            text.push_str(l10n::text("ui.udp_is_not_supported"));
        }
        if let Some(reason) = self.fallback_reason {
            text.push_str(l10n::text(match reason {
                FallbackReason::NetworkIdle => {
                    "ui.etw_has_retained_no_network_event_for_15_seconds_automatic_fallback_independent_of_consu"
                }
                FallbackReason::EtwUnavailable => "ui.etw_unavailable_automatic_fallback",
            }));
        }
        text
    }
}

impl CaptureDescription for UdpCoverage {
    fn description(&self) -> String {
        use crate::localization as l10n;
        let state = l10n::text(match self.state {
            CaptureState::Available if self.interfaces.is_empty() => {
                "ui.no_eligible_ipv4_capture_interface_is_currently_present"
            }
            CaptureState::Available => "ui.udp_ipv4_observations_available",
            CaptureState::Partial => "ui.partial_network_attribution",
            CaptureState::Starting => "ui.establishing_udp_endpoint_baselines",
            CaptureState::Interrupted => "ui.udp_observation_gap_rates_unavailable",
            CaptureState::Failed => "ui.udp_capture_failed_rates_unavailable",
            CaptureState::Idle => "ui.udp_capture_is_disabled",
        });
        let mut text = l10n::format(
            "ui.traditional_udp_ipv4_raw_sio_rcvall_on_ipv6_is_unsupported_inbound_broadcast_including_s",
            &[state, &self.interfaces.len().to_string()],
        );
        if let Some(error) = &self.error {
            text.push_str(&l10n::format("ui.udp", &[&error_text(error)]));
        }
        text
    }
}

fn error_text(error: &CaptureError) -> String {
    format!(
        "{}: {}{}",
        error.operation,
        error.message,
        error
            .windows_error
            .map_or_else(String::new, |code| format!(" (Windows {code})"))
    )
}
