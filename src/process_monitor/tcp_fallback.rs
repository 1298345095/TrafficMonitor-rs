//! Connection-scoped TCP `EStats` deltas; kernel collection is shared and is never disabled here.
mod backend;
mod native;
use super::{
    CaptureError, CaptureMode, CaptureSource, CaptureState, FlowTraffic, ProcessIdentity,
    ProcessSnapshot, Protocol, TcpSampler,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, net::SocketAddr, time::Duration};

fn loopback(endpoint: SocketAddr) -> bool {
    match endpoint.ip() {
        std::net::IpAddr::V4(ip) => ip.is_loopback(),
        std::net::IpAddr::V6(ip) => {
            ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback())
        }
    }
}
fn flow_endpoint(endpoint: SocketAddr) -> SocketAddr {
    if let SocketAddr::V6(address) = endpoint {
        if address.scope_id() == 0 && address.flowinfo() == 0 {
            if let Some(ip) = address.ip().to_ipv4_mapped() {
                return SocketAddr::new(ip.into(), address.port());
            }
        }
    }
    endpoint
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TcpFamily {
    Ipv4,
    Ipv6,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TcpCoverage {
    pub families: Vec<TcpFamily>,
    pub counter_state: CaptureState,
    pub readable_connections: u32,
    pub baseline_connections: u32,
    pub unreadable_connections: u32,
    pub discarded_baselines: u32,
    pub counter_error: Option<CaptureError>,
    pub etw_error: Option<CaptureError>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udp: Option<super::udp_fallback::UdpCoverage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<super::udp_fallback::FallbackReason>,
}
impl TcpCoverage {
    pub(crate) fn description(&self) -> String {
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
                super::udp_fallback::FallbackReason::NetworkIdle => {
                    "ui.etw_has_retained_no_network_event_for_15_seconds_automatic_fallback_independent_of_consu"
                }
                super::udp_fallback::FallbackReason::EtwUnavailable => "ui.etw_unavailable_automatic_fallback",
            }));
        }
        text
    }
}
pub(super) fn error_text(error: &CaptureError) -> String {
    format!(
        "{}: {}{}",
        error.operation,
        error.message,
        error
            .windows_error
            .map_or_else(String::new, |code| format!(" (Windows {code})"))
    )
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TcpConnectionKey {
    pub identity: ProcessIdentity,
    pub local: SocketAddr,
    pub remote: SocketAddr,
    pub created_at_100ns: i64,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct TcpCounters {
    pub enabled: bool,
    pub newly_enabled: bool,
    pub outgoing: u64,
    pub incoming: u64,
}
pub(crate) struct TcpObservation {
    pub connection: TcpConnectionKey,
    pub counters: Result<TcpCounters, CaptureError>,
}
pub(crate) struct TcpFallbackSampler {
    sampler: TcpSampler,
    previous: BTreeMap<TcpConnectionKey, TcpCounters>,
    initialized: bool,
}
#[derive(Default)]
struct CounterPoll {
    next: BTreeMap<TcpConnectionKey, TcpCounters>,
    baseline: bool,
    error: Option<CaptureError>,
    readable: u32,
    baselines: u32,
    unreadable: u32,
}
pub(crate) struct TcpFallbackCollector {
    sampler: TcpFallbackSampler,
    started: std::time::Instant,
    udp: super::udp_fallback::UdpFallbackCollector,
}
impl TcpFallbackCollector {
    pub(crate) fn new(epoch: u64) -> Self {
        Self {
            sampler: TcpFallbackSampler::new(epoch),
            started: std::time::Instant::now(),
            udp: super::udp_fallback::UdpFallbackCollector::default(),
        }
    }
    pub(crate) fn snapshot(
        &mut self,
        topology: &Result<super::NetworkTopology, CaptureError>,
    ) -> ProcessSnapshot {
        let poll = backend::poll_with(&mut native::SystemApi::default());
        let udp = self.udp.snapshot(topology);
        self.sampler
            .sample_with_udp(poll, udp, self.started.elapsed(), super::etw::unix_ms())
    }
}
impl TcpFallbackSampler {
    pub(crate) fn sample_with_udp(
        &mut self,
        poll: Result<Vec<TcpObservation>, CaptureError>,
        udp: super::udp_fallback::UdpFrame,
        elapsed: Duration,
        unix_ms: u64,
    ) -> ProcessSnapshot {
        let table_failed = poll.is_err();
        for flow in udp.flows {
            self.sampler.record_flow(flow);
        }
        let mut snapshot = self.sample(poll, elapsed, unix_ms);
        let coverage = snapshot
            .capture_source
            .as_mut()
            .and_then(|source| source.tcp.as_mut())
            .expect("TCP coverage always accompanies fallback");
        let tcp_failed = table_failed
            || (coverage.readable_connections == 0 && coverage.unreadable_connections > 0);
        coverage.udp = Some(udp.coverage.clone());
        if udp.coverage.state != CaptureState::Available {
            snapshot.state = if tcp_failed && udp.coverage.state == CaptureState::Failed {
                CaptureState::Failed
            } else if snapshot.state == CaptureState::Starting
                || udp.coverage.state == CaptureState::Starting
            {
                CaptureState::Starting
            } else {
                CaptureState::Interrupted
            };
            snapshot.error = udp.coverage.error.or(snapshot.error);
            snapshot.interval_ns = 0;
            snapshot.processes.clear();
            snapshot.flows.clear();
        }
        snapshot
    }
    pub(crate) fn new(epoch: u64) -> Self {
        Self {
            sampler: TcpSampler::new(epoch),
            previous: BTreeMap::new(),
            initialized: false,
        }
    }
    fn accept(&mut self, observation: TcpObservation, poll: &mut CounterPoll) {
        let key = observation.connection;
        if loopback(key.local) || loopback(key.remote) {
            return;
        }
        let counters = match observation.counters {
            Err(failure) => {
                poll.unreadable += 1;
                poll.error.get_or_insert(failure);
                return;
            }
            Ok(counters) if counters.enabled => counters,
            Ok(_) => {
                poll.unreadable += 1;
                poll.error.get_or_insert(CaptureError {
                    operation: "TCP EStats collection disabled".into(),
                    windows_error: None,
                    message: "RW.EnableCollection is false; dynamic counters are undefined".into(),
                });
                return;
            }
        };
        if key.identity.started_at_100ns.is_none()
            || key.identity.pid == 0
            || key.created_at_100ns <= 0
        {
            poll.unreadable += 1;
            poll.error.get_or_insert(CaptureError {
                operation: "TCP process lifetime".into(),
                windows_error: None,
                message: "process lifetime or connection creation evidence unavailable".into(),
            });
            return;
        }
        poll.readable += 1;
        let previous = self.previous.get(&key).filter(|_| !counters.newly_enabled);
        if let Some((up, down)) = previous.and_then(|previous| {
            Some((
                counters.outgoing.checked_sub(previous.outgoing)?,
                counters.incoming.checked_sub(previous.incoming)?,
            ))
        }) {
            if up != 0 || down != 0 {
                self.sampler.record_flow(FlowTraffic {
                    identity: key.identity.clone(),
                    protocol: Protocol::Tcp,
                    source: flow_endpoint(key.local),
                    destination: flow_endpoint(key.remote),
                    interface_id: None,
                    upload_bytes: up,
                    download_bytes: down,
                });
            }
        } else {
            poll.baseline = true;
            poll.baselines += 1;
        }
        poll.next.insert(key, counters);
    }
    pub(crate) fn sample(
        &mut self,
        poll: Result<Vec<TcpObservation>, CaptureError>,
        elapsed: Duration,
        unix_ms: u64,
    ) -> ProcessSnapshot {
        let first = !self.initialized;
        self.initialized = true;
        let mut poll_state = CounterPoll {
            baseline: first,
            ..CounterPoll::default()
        };
        match poll {
            Err(failure) => {
                poll_state.error = Some(failure);
                self.previous.clear();
                self.initialized = false;
            }
            Ok(observations) => {
                for observation in observations {
                    self.accept(observation, &mut poll_state);
                }
            }
        }
        let discarded = u32::try_from(
            self.previous
                .keys()
                .filter(|key| !poll_state.next.contains_key(key))
                .count(),
        )
        .unwrap_or(u32::MAX);
        if discarded > 0 {
            poll_state.baseline = true;
            poll_state.error.get_or_insert(CaptureError {
                operation: "TCP EStats connection lifecycle".into(), windows_error: None,
                message: "connection disappeared or became unreadable; final unread counter tail is unavailable".into(),
            });
        }
        self.previous = poll_state.next;
        let mut snapshot = self.sampler.sample(elapsed, unix_ms);
        if let Some(error) = poll_state.error {
            snapshot.state = CaptureState::Interrupted;
            snapshot.error = Some(error);
        } else if poll_state.baseline {
            snapshot.state = if first {
                CaptureState::Starting
            } else {
                CaptureState::Interrupted
            };
            if !first {
                snapshot.error = Some(CaptureError { operation: "TCP EStats baseline".into(), windows_error: None, message: "new connection, counter reset or read gap; only a new baseline is available".into() });
            }
        }
        if snapshot.state != CaptureState::Available {
            snapshot.interval_ns = 0;
            snapshot.processes.clear();
            snapshot.flows.clear();
        }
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
                counter_state: snapshot.state,
                readable_connections: poll_state.readable,
                baseline_connections: poll_state.baselines,
                unreadable_connections: poll_state.unreadable,
                discarded_baselines: discarded,
                counter_error: snapshot.error.clone(),
                etw_error: None,
                udp: None,
                fallback_reason: None,
            }),
        });
        snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process_monitor::{CaptureState, ProcessIdentity};
    use std::time::Duration;
    #[test]
    fn udp_and_tcp_share_one_interval_and_udp_gap_suppresses_partial_history() {
        use super::super::udp_fallback::{UdpCoverage, UdpFrame};
        let mut sampler = TcpFallbackSampler::new(43);
        sampler.sample(Ok(vec![observation(1000, 0)]), Duration::from_secs(1), 1000);
        let udp = || UdpFrame {
            flows: vec![FlowTraffic {
                identity: observation(0, 0).connection.identity,
                protocol: Protocol::Udp,
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
                interface_id: Some(7),
                upload_bytes: 44,
                download_bytes: 0,
            }],
            coverage: UdpCoverage {
                state: CaptureState::Available,
                interfaces: vec![7],
                error: None,
            },
        };
        let measured = sampler.sample_with_udp(
            Ok(vec![observation(1100, 0)]),
            udp(),
            Duration::from_secs(2),
            2000,
        );
        assert_eq!(
            (measured.session_id, measured.sequence, measured.interval_ns),
            (43, 2, 1_000_000_000)
        );
        assert_eq!(measured.processes[0].upload_bytes, 144);
        assert_eq!(measured.flows.len(), 2);
        assert_eq!(
            measured
                .flows
                .iter()
                .find(|flow| flow.protocol == Protocol::Udp)
                .unwrap()
                .interface_id,
            Some(7)
        );
        let mut gap = udp();
        gap.coverage.state = CaptureState::Interrupted;
        gap.coverage.error = Some(CaptureError {
            operation: "UDP endpoint ownership".into(),
            windows_error: None,
            message: "ambiguous".into(),
        });
        let interrupted = sampler.sample_with_udp(
            Ok(vec![observation(1200, 0)]),
            gap,
            Duration::from_secs(3),
            3000,
        );
        assert_eq!(
            (interrupted.state, interrupted.interval_ns),
            (CaptureState::Interrupted, 0)
        );
        assert!(interrupted.processes.is_empty() && interrupted.flows.is_empty());
        let recovered = sampler.sample_with_udp(
            Ok(vec![observation(1300, 0)]),
            udp(),
            Duration::from_secs(4),
            4000,
        );
        assert_eq!(
            recovered.processes[0].upload_bytes, 144,
            "discarded gap cannot leak into recovery"
        );
        let source = recovered.capture_source.unwrap();
        assert!(source.description().contains("IPv6"));
        let all_failed = sampler.sample_with_udp(
            Err(CaptureError {
                operation: "TCP fixture table".into(),
                windows_error: Some(5),
                message: "denied".into(),
            }),
            UdpFrame {
                flows: Vec::new(),
                coverage: UdpCoverage {
                    state: CaptureState::Failed,
                    interfaces: vec![7],
                    error: Some(CaptureError {
                        operation: "UDP fixture raw".into(),
                        windows_error: Some(10013),
                        message: "denied".into(),
                    }),
                },
            },
            Duration::from_secs(5),
            5000,
        );
        assert_eq!(
            (all_failed.state, all_failed.interval_ns),
            (CaptureState::Failed, 0)
        );
        assert!(all_failed.processes.is_empty() && all_failed.flows.is_empty());
    }

    #[test]
    fn whole_table_read_gap_needs_baseline_even_for_empty_recovery() {
        let mut sampler = TcpFallbackSampler::new(42);
        sampler.sample(Ok(Vec::new()), Duration::from_secs(1), 1000);
        assert_eq!(
            sampler
                .sample(Ok(Vec::new()), Duration::from_secs(2), 2000)
                .state,
            CaptureState::Available
        );
        let failed = sampler.sample(
            Err(CaptureError {
                operation: "GetExtendedTcpTable OWNER_MODULE".into(),
                windows_error: Some(5),
                message: "controlled denied".into(),
            }),
            Duration::from_secs(3),
            3000,
        );
        assert_eq!(failed.interval_ns, 0);
        let baseline = sampler.sample(Ok(Vec::new()), Duration::from_secs(4), 4000);
        assert_eq!(baseline.state, CaptureState::Starting);
        assert_eq!(baseline.interval_ns, 0);
    }

    fn observation(out: u64, incoming: u64) -> TcpObservation {
        TcpObservation {
            connection: TcpConnectionKey {
                identity: ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(100),
                    name: "fixture.exe".into(),
                },
                local: "192.0.2.1:40000".parse().unwrap(),
                remote: "198.51.100.2:443".parse().unwrap(),
                created_at_100ns: 200,
            },
            counters: Ok(TcpCounters {
                enabled: true,
                newly_enabled: false,
                outgoing: out,
                incoming,
            }),
        }
    }
    #[test]
    fn idle_connections_do_not_exhaust_flow_budget_and_mapped_ipv4_uses_the_ipv4_route() {
        let rows = |out: u64| {
            let mut rows: Vec<_> = (1..=300)
                .map(|port| {
                    let mut row = observation(1000, 0);
                    row.connection.local.set_port(port);
                    row
                })
                .collect();
            let mut active = observation(out, 0);
            active.connection.local = "[::ffff:192.0.2.1]:40000".parse().unwrap();
            active.connection.remote = "[::ffff:198.51.100.2]:443".parse().unwrap();
            rows.push(active);
            rows
        };
        let mut sampler = TcpFallbackSampler::new(42);
        sampler.sample(Ok(rows(1000)), Duration::from_secs(1), 1000);
        let next = sampler.sample(Ok(rows(5096)), Duration::from_secs(2), 2000);
        assert_eq!(next.state, CaptureState::Available);
        assert_eq!(next.flows.len(), 1);
        assert_eq!(next.flows[0].source, "192.0.2.1:40000".parse().unwrap());
        assert_eq!(next.processes[0].upload_bytes, 4096);
    }
    #[test]
    fn native_identity_failure_keeps_its_windows_code_instead_of_replacing_it_with_unknown_lifetime()
     {
        let mut sampler = TcpFallbackSampler::new(42);
        let mut row = observation(0, 0);
        row.connection.identity.started_at_100ns = None;
        row.counters = Err(CaptureError {
            operation: "TCP process open".into(),
            windows_error: Some(5),
            message: "controlled access denied".into(),
        });
        let snapshot = sampler.sample(Ok(vec![row]), Duration::from_secs(1), 1000);
        assert_eq!(snapshot.error.unwrap().windows_error, Some(5));
        assert!(snapshot.processes.is_empty());
    }

    #[test]
    fn tcp_mode_reports_coverage_and_retransmission_without_fabricating_etw_health_or_identity() {
        let mut sampler = TcpFallbackSampler::new(42);
        let first = sampler.sample(
            Ok(vec![observation(1000, 2000)]),
            Duration::from_secs(1),
            1000,
        );
        assert!(first.consumer_thread_id.is_none() && first.consumer_heartbeat_age_ms.is_none());
        let source = first.capture_source.unwrap();
        assert_eq!(source.mode, super::super::CaptureMode::TcpEStats);
        assert!(source.session_name.is_none() && source.session_guid.is_none());
        assert!(!source.heartbeat_verified);
        let text = source.description();
        assert!(text.contains("UDP 不支持") && text.contains("重传") && text.contains("短连接"));
    }

    #[test]
    fn loopback_proxy_hops_are_excluded_and_selected_external_bytes_keep_the_actual_proxy_pid() {
        use crate::{
            monitor::NetworkSelection,
            process_monitor::{NetworkInterface, NetworkTopology, select_snapshot},
        };
        let rows = |n: u64| {
            let mut browser = observation(n * 1000, 0);
            browser.connection.local = "127.0.0.42:40000".parse().unwrap();
            browser.connection.remote = "127.0.0.1:7890".parse().unwrap();
            let mut browser6 = observation(n * 2000, 0);
            browser6.connection.local = "[::1]:40000".parse().unwrap();
            browser6.connection.remote = "[::1]:7890".parse().unwrap();
            let mut mapped = observation(n * 3000, 0);
            mapped.connection.local = "[::ffff:127.1.2.3]:40000".parse().unwrap();
            mapped.connection.remote = "[::ffff:127.0.0.1]:7890".parse().unwrap();
            let mut proxy = observation(n * 8000, 0);
            proxy.connection.identity.pid = 77;
            proxy.connection.identity.name = "proxy.exe".into();
            vec![browser, browser6, mapped, proxy]
        };
        let mut sampler = TcpFallbackSampler::new(42);
        sampler.sample(Ok(rows(1)), Duration::from_secs(1), 1000);
        let next = sampler.sample(Ok(rows(2)), Duration::from_secs(2), 2000);
        assert_eq!(next.processes.len(), 1);
        assert_eq!(next.processes[0].identity.pid, 77);
        assert_eq!(next.processes[0].upload_bytes, 8000);
        let topology = NetworkTopology {
            automatic_interface: Some(10),
            interfaces: vec![
                NetworkInterface {
                    id: 10,
                    connected: true,
                    loopback: false,
                    tunnel: false,
                    addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
                },
                NetworkInterface {
                    id: 20,
                    connected: true,
                    loopback: false,
                    tunnel: true,
                    addresses: vec![("198.18.0.1".parse().unwrap(), 24)],
                },
            ],
        };
        let selected = select_snapshot(next.clone(), NetworkSelection::Automatic, &topology);
        assert_eq!(selected.processes[0].identity.pid, 77);
        assert_eq!(selected.processes[0].upload_bytes, 8000);
        assert!(
            select_snapshot(next, NetworkSelection::Interface(20), &topology)
                .processes
                .is_empty()
        );
    }

    #[test]
    fn reenabled_collection_always_discards_old_baseline_even_when_windows_keeps_counters() {
        let mut sampler = TcpFallbackSampler::new(42);
        sampler.sample(Ok(vec![observation(1000, 0)]), Duration::from_secs(1), 1000);
        let mut reenabled = observation(9000, 0);
        reenabled.counters.as_mut().unwrap().newly_enabled = true;
        let gap = sampler.sample(Ok(vec![reenabled]), Duration::from_secs(2), 2000);
        assert_eq!(gap.state, CaptureState::Interrupted);
        assert_eq!(gap.interval_ns, 0);
        assert!(gap.processes.is_empty());
        let next = sampler.sample(Ok(vec![observation(9500, 0)]), Duration::from_secs(3), 3000);
        assert_eq!(next.processes[0].upload_bytes, 500);
    }

    #[test]
    fn unknown_process_lifetime_never_receives_repeated_connection_bytes() {
        let mut sampler = TcpFallbackSampler::new(42);
        let row = |out| {
            let mut row = observation(out, 0);
            row.connection.identity.started_at_100ns = None;
            row
        };
        sampler.sample(Ok(vec![row(1000)]), Duration::from_secs(1), 1000);
        let unknown = sampler.sample(Ok(vec![row(2000)]), Duration::from_secs(2), 2000);
        assert_eq!(unknown.state, CaptureState::Interrupted);
        assert!(unknown.processes.is_empty());
        assert_eq!(unknown.error.unwrap().operation, "TCP process lifetime");
    }

    #[test]
    fn disabled_collection_never_reads_undefined_bytes_and_a_read_gap_starts_a_new_baseline() {
        let mut sampler = TcpFallbackSampler::new(42);
        sampler.sample(
            Ok(vec![observation(1000, 2000)]),
            Duration::from_secs(1),
            1000,
        );
        let mut disabled = observation(9_000_000_000, 9_000_000_000);
        disabled.counters.as_mut().unwrap().enabled = false;
        let failed = sampler.sample(Ok(vec![disabled]), Duration::from_secs(2), 2000);
        assert_eq!(failed.state, CaptureState::Interrupted);
        assert_eq!(
            failed.error.unwrap().operation,
            "TCP EStats collection disabled"
        );
        assert!(failed.processes.is_empty());
        let restored = sampler.sample(
            Ok(vec![observation(100_000, 200_000)]),
            Duration::from_secs(3),
            3000,
        );
        assert_eq!(restored.state, CaptureState::Interrupted);
        assert!(restored.processes.is_empty());
        let next = sampler.sample(
            Ok(vec![observation(104_096, 208_192)]),
            Duration::from_secs(4),
            4000,
        );
        assert_eq!(next.state, CaptureState::Available);
        assert_eq!(next.processes[0].upload_bytes, 4096);
        assert_eq!(next.processes[0].download_bytes, 8192);
    }

    #[test]
    fn connection_close_discards_the_unread_tail_interval_without_subtracting_pid_totals() {
        let mut sampler = TcpFallbackSampler::new(42);
        let second = |out| {
            let mut row = observation(out, 0);
            row.connection.local = "192.0.2.1:40001".parse().unwrap();
            row
        };
        sampler.sample(
            Ok(vec![observation(1000, 0), second(2000)]),
            Duration::from_secs(2),
            2000,
        );
        let complete = sampler.sample(
            Ok(vec![observation(1500, 0), second(2500)]),
            Duration::from_secs(4),
            4000,
        );
        assert_eq!(complete.processes[0].upload_bytes, 1000);
        let closing = sampler.sample(Ok(vec![second(3000)]), Duration::from_secs(6), 6000);
        assert_eq!(
            closing.state,
            CaptureState::Interrupted,
            "a closed connection's unread tail cannot be reported as complete zero"
        );
        assert_eq!(closing.interval_ns, 0);
        assert!(closing.processes.is_empty());
        let later = sampler.sample(Ok(vec![second(3500)]), Duration::from_secs(8), 8000);
        assert_eq!(later.state, CaptureState::Available);
        assert_eq!(later.processes[0].upload_bytes, 500);
    }

    #[test]
    fn connection_generation_pid_birth_and_counter_reset_each_require_a_new_baseline() {
        let mut sampler = TcpFallbackSampler::new(42);
        let row = |out, created, birth| {
            let mut row = observation(out, 0);
            row.connection.created_at_100ns = created;
            row.connection.identity.started_at_100ns = Some(birth);
            row
        };
        let cases = [
            (1000, 200, 100, CaptureState::Starting, 0),
            (1500, 200, 100, CaptureState::Available, 500),
            (9000, 300, 100, CaptureState::Interrupted, 0),
            (9500, 300, 100, CaptureState::Available, 500),
            (10000, 400, 250, CaptureState::Interrupted, 0),
            (10200, 400, 250, CaptureState::Available, 200),
            (100, 400, 250, CaptureState::Interrupted, 0),
            (200, 400, 250, CaptureState::Available, 100),
        ];
        for (index, (out, created, birth, state, bytes)) in cases.into_iter().enumerate() {
            let seconds = u64::try_from(index + 1).unwrap();
            let snapshot = sampler.sample(
                Ok(vec![row(out, created, birth)]),
                Duration::from_secs(seconds),
                seconds * 1000,
            );
            assert_eq!(snapshot.state, state, "case {index}");
            assert_eq!(
                snapshot
                    .processes
                    .iter()
                    .map(|process| process.upload_bytes)
                    .sum::<u64>(),
                bytes,
                "case {index}"
            );
            if state != CaptureState::Available {
                assert_eq!(snapshot.interval_ns, 0);
            }
        }
    }
    #[test]
    fn first_poll_only_establishes_baselines_and_later_deltas_preserve_more_than_four_gibibytes() {
        let mut sampler = TcpFallbackSampler::new(42);
        let first = sampler.sample(
            Ok(vec![observation(10_000, 20_000)]),
            Duration::from_secs(2),
            2000,
        );
        assert_eq!(first.state, CaptureState::Starting);
        assert_eq!(first.interval_ns, 0);
        assert!(first.processes.is_empty());
        let next = sampler.sample(
            Ok(vec![observation(5_368_719_120, 24_096)]),
            Duration::from_secs(4),
            4000,
        );
        assert_eq!(next.state, CaptureState::Available);
        assert_eq!(next.interval_ns, 2_000_000_000);
        assert_eq!(next.processes[0].upload_bytes, 5_368_709_120);
        assert_eq!(next.processes[0].download_bytes, 4096);
        assert_eq!(next.flows[0].upload_bytes, 5_368_709_120);
    }
}
