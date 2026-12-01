//! Traditional UDP capture has an explicit IPv4 input contract and inferred endpoint ownership.
mod native;
mod ownership;
mod packet;
mod worker;

use super::{CaptureError, CaptureState, FlowTraffic, NetworkTopology};
use ownership::ObserverDomain;
use serde::{Deserialize, Serialize};
use worker::RawWorker;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FallbackReason {
    EtwUnavailable,
    NetworkIdle,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UdpCoverage {
    pub state: CaptureState,
    pub interfaces: Vec<u64>,
    pub error: Option<CaptureError>,
}
impl UdpCoverage {
    pub(crate) fn description(&self) -> String {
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
            text.push_str(&l10n::format(
                "ui.udp",
                &[&super::tcp_fallback::error_text(error)],
            ));
        }
        text
    }
}
pub(crate) struct UdpFrame {
    pub flows: Vec<FlowTraffic>,
    pub coverage: UdpCoverage,
}
impl UdpFrame {
    fn from_drain(domains: &[ObserverDomain], drain: worker::Drain) -> Self {
        let mut frame = Self::state(domains, drain.state, drain.error);
        for observation in drain.observations {
            let attributed = observation.inferred.unwrap_or_else(|| {
                Err(CaptureError {
                    operation: "UDP raw ownership evidence".into(),
                    windows_error: None,
                    message: "native batch did not provide bracketed endpoint ownership".into(),
                })
            });
            match attributed {
                Ok(Some(flow)) => frame.flows.push(flow),
                Ok(None) => {}
                Err(error) => {
                    frame.coverage.error.get_or_insert(error);
                    if frame.coverage.state != CaptureState::Failed {
                        frame.coverage.state = CaptureState::Interrupted;
                    }
                }
            }
        }
        if frame.coverage.state != CaptureState::Available {
            frame.flows.clear();
        }
        frame
    }
    fn state(domains: &[ObserverDomain], state: CaptureState, error: Option<CaptureError>) -> Self {
        Self {
            flows: Vec::new(),
            coverage: UdpCoverage {
                state,
                interfaces: domains.iter().map(|domain| domain.id).collect(),
                error,
            },
        }
    }
}

pub(crate) struct UdpFallbackCollector {
    worker: Option<RawWorker>,
    domains: Vec<ObserverDomain>,
    retry: crate::service::recovery::CaptureRetry,
    origin: std::time::Instant,
    last_error: Option<CaptureError>,
}
impl Default for UdpFallbackCollector {
    fn default() -> Self {
        Self {
            worker: None,
            domains: Vec::new(),
            retry: crate::service::recovery::CaptureRetry::default(),
            origin: std::time::Instant::now(),
            last_error: None,
        }
    }
}
impl UdpFallbackCollector {
    pub(crate) fn snapshot(
        &mut self,
        topology: &Result<NetworkTopology, CaptureError>,
    ) -> UdpFrame {
        let now = self.origin.elapsed();
        if self.worker.is_none() && !self.retry.due(now) {
            return UdpFrame::state(&self.domains, CaptureState::Failed, self.last_error.clone());
        }
        match self.poll(topology) {
            Ok(frame) => {
                if frame.coverage.state == CaptureState::Available {
                    self.retry.healthy(now);
                    self.last_error = None;
                } else if frame.coverage.state == CaptureState::Failed {
                    self.last_error.clone_from(&frame.coverage.error);
                    self.retry.failed(now);
                }
                frame
            }
            Err(error) => {
                self.worker = None;
                self.retry.failed(now);
                self.last_error = Some(error.clone());
                UdpFrame::state(&self.domains, CaptureState::Failed, Some(error))
            }
        }
    }
    fn poll(
        &mut self,
        topology: &Result<NetworkTopology, CaptureError>,
    ) -> Result<UdpFrame, CaptureError> {
        let domains = observer_domains(topology.as_ref().map_err(Clone::clone)?);
        if domains.is_empty() {
            self.worker = None;
            self.domains.clear();
            return Ok(UdpFrame::state(&[], CaptureState::Available, None));
        }
        if self.worker.is_none() || domains != self.domains {
            // Joining closes this collector's raw sockets and discards its pending queue before reopening.
            self.worker = None;
            self.domains = domains;
            let input = native::NativeInput::start(&self.domains)?;
            self.worker = Some(RawWorker::start(input).map_err(|error| CaptureError {
                operation: "UDP raw worker start".into(),
                windows_error: error.raw_os_error(),
                message: error.to_string(),
            })?);
            return Ok(UdpFrame::state(&self.domains, CaptureState::Starting, None));
        }
        let drain = self
            .worker
            .as_mut()
            .expect("worker initialized above")
            .drain();
        if drain.state == CaptureState::Failed {
            self.worker = None;
        }
        Ok(UdpFrame::from_drain(&self.domains, drain))
    }
}
fn observer_domains(topology: &NetworkTopology) -> Vec<ObserverDomain> {
    topology
        .interfaces
        .iter()
        .filter(|interface| interface.connected && !interface.loopback)
        .filter_map(|interface| {
            let mut addresses: Vec<_> = interface
                .addresses
                .iter()
                .filter_map(|(ip, _)| match ip {
                    std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => {
                        Some(*ip)
                    }
                    _ => None,
                })
                .collect();
            addresses.sort_unstable();
            addresses.dedup();
            (!addresses.is_empty()).then_some(ObserverDomain {
                id: interface.id,
                addresses,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ownership::Observation;
    use worker::Drain;
    #[test]
    fn inbound_group_and_broadcast_are_declared_unsupported_without_guessing_wildcard_receiver() {
        let domains = vec![ObserverDomain {
            id: 7,
            addresses: vec!["192.0.2.1".parse().unwrap()],
        }];
        let wildcard = vec![ownership::BoundEndpoint {
            pid: 42,
            local: "0.0.0.0:5000".parse().unwrap(),
            bound_at_100ns: 200,
        }];
        for destination in ["255.255.255.255:5000", "192.0.2.255:5000", "239.1.2.3:5000"] {
            let observation = Observation {
                packet: packet::Datagram {
                    source: "203.0.113.2:443".parse().unwrap(),
                    destination: destination.parse().unwrap(),
                    ipv4_bytes: 44,
                },
                interface_id: 7,
                received_filetime_100ns: 300,
                inferred: None,
            };
            let result = ownership::attribute(
                &observation,
                &wildcard,
                &wildcard,
                &domains,
                |_, _| {
                    panic!(
                        "a wildcard binding cannot prove which group/broadcast receiver Windows delivered to"
                    )
                },
            );
            assert!(result.unwrap().is_none());
        }
        let coverage = UdpFrame::state(&domains, CaptureState::Available, None).coverage;
        assert_eq!(
            coverage.state,
            CaptureState::Available,
            "known unsupported receive classes must not permanently interrupt supported unicast intervals"
        );
        let description = coverage.description();
        assert!(description.contains("广播（含子网定向广播）和组播接收不支持"));
    }
    #[test]
    fn empty_ipv4_scope_does_not_make_unsupported_udp6_an_interruption_and_topology_error_is_unavailable()
     {
        let mut collector = UdpFallbackCollector::default();
        let empty = collector.snapshot(&Ok(NetworkTopology::default()));
        assert_eq!(empty.coverage.state, CaptureState::Available);
        assert!(empty.coverage.interfaces.is_empty() && empty.flows.is_empty());
        let failed = collector.snapshot(&Err(CaptureError {
            operation: "fixture topology".into(),
            windows_error: Some(5),
            message: "controlled denied".into(),
        }));
        assert_eq!(failed.coverage.state, CaptureState::Failed);
        assert_eq!(failed.coverage.error.unwrap().windows_error, Some(5));
        let waiting = collector.snapshot(&Err(CaptureError {
            operation: "second fixture query".into(),
            windows_error: Some(6),
            message: "retry not due".into(),
        }));
        assert_eq!(
            waiting.coverage.error.unwrap().windows_error,
            Some(5),
            "failed raw initialization must retain failure and back off independently of ETW"
        );
        assert!(collector.worker.is_none());
    }
    #[test]
    fn queued_ownership_result_is_retained_and_unknown_evidence_is_an_explicit_gap() {
        let domains = vec![ObserverDomain {
            id: 7,
            addresses: vec!["192.0.2.1".parse().unwrap()],
        }];
        let flow = FlowTraffic {
            identity: super::super::ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "fixture.exe".into(),
            },
            protocol: super::super::Protocol::Udp,
            source: "192.0.2.1:5000".parse().unwrap(),
            destination: "203.0.113.2:443".parse().unwrap(),
            interface_id: Some(7),
            upload_bytes: 44,
            download_bytes: 0,
        };
        let observation = |inferred| Observation {
            packet: packet::Datagram {
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
                ipv4_bytes: 44,
            },
            interface_id: 7,
            received_filetime_100ns: 300,
            inferred,
        };
        let drain = |observations| Drain {
            observations,
            state: CaptureState::Available,
            error: None,
        };
        let frame = UdpFrame::from_drain(
            &domains,
            drain(vec![observation(Some(Ok(Some(flow.clone()))))]),
        );
        assert_eq!(frame.coverage.state, CaptureState::Available);
        assert_eq!(frame.flows, vec![flow]);
        let gap = UdpFrame::from_drain(&domains, drain(vec![observation(None)]));
        assert_eq!(gap.coverage.state, CaptureState::Interrupted);
        assert!(gap.flows.is_empty());
        assert_eq!(
            gap.coverage.error.unwrap().operation,
            "UDP raw ownership evidence"
        );
    }
}
