//! One published source per interval; ETW recovery evidence remains independent of TCP success.
use super::{AttachmentReason, CaptureMode, CaptureState, ProcessSnapshot};
use super::{CaptureError, TcpCollector, tcp_fallback::TcpFallbackCollector};
use super::{etw::NetworkActivity, udp_fallback::FallbackReason};
use crate::{
    diagnostics::{Event, Level, RunLog},
    service::recovery::CaptureRetry,
};
use std::time::Duration;
use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

static LAST_EPOCH: AtomicU64 = AtomicU64::new(0);
fn next_epoch(previous: u64) -> u64 {
    let clock = u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
    )
    .unwrap_or(0);
    let mut last = LAST_EPOCH.load(Ordering::Relaxed);
    loop {
        let next = clock.max(previous).max(last).saturating_add(1);
        match LAST_EPOCH.compare_exchange_weak(last, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(value) => last = value,
        }
    }
}
pub(crate) struct CaptureCollector {
    fixture: super::fixture_provenance::FixtureHandle,
    etw: Option<TcpCollector>,
    tcp: Option<TcpFallbackCollector>,
    policy: SourcePolicy,
    etw_retry: CaptureRetry,
    last_etw_error: Option<CaptureError>,
    owner_path: PathBuf,
    origin: Instant,
    etw_started: Instant,
    last_epoch: u64,
}
impl CaptureCollector {
    pub(crate) fn start(epoch: u64, owner_path: &Path, log: &mut RunLog) -> io::Result<Self> {
        let mut collector = Self {
            fixture: super::fixture_provenance::FixtureHandle::default(),
            etw: None,
            tcp: None,
            policy: SourcePolicy::default(),
            etw_retry: CaptureRetry::default(),
            last_etw_error: None,
            owner_path: owner_path.into(),
            origin: Instant::now(),
            etw_started: Instant::now(),
            last_epoch: next_epoch(epoch),
        };
        collector.start_etw(collector.last_epoch, log)?;
        Ok(collector)
    }
    pub(crate) fn initial_epoch(&self) -> u64 {
        self.last_epoch
    }
    pub(crate) fn set_fixture_provenance(
        &mut self,
        fixture: super::fixture_provenance::FixtureHandle,
    ) {
        self.fixture = fixture;
        if let Some(collector) = self.etw.as_mut() {
            collector.set_fixture_provenance(self.fixture.clone());
        }
    }
    fn start_etw(&mut self, epoch: u64, log: &mut RunLog) -> io::Result<()> {
        log.record(Event {
            level: Level::Info,
            module: "process_monitor",
            operation: "etw_recovery_attempt",
            result: "starting",
            windows_error: None,
            details: &format!(
                "native_attempt={epoch}; attempt={}",
                self.etw_retry.attempt()
            ),
        })?;
        match TcpCollector::start_owned(epoch, &self.owner_path, log) {
            Ok(mut collector) => {
                collector.set_fixture_provenance(self.fixture.clone());
                self.etw = Some(collector);
                self.etw_started = Instant::now();
            }
            Err(failure) => {
                self.last_etw_error = Some(failure.error.clone());
                let delay = self.etw_retry.failed(self.origin.elapsed());
                log.record(Event { level:Level::Warning,module:"process_monitor",operation:"etw_recovery_scheduled",result:"start_failed_tcp_pending",windows_error:failure.error.windows_error,details:&format!("native_attempt={epoch}; retry_ms={}; error={:?}; source={:?}; TCP success is not ETW health",delay.as_millis(),failure.error,failure.source) })?;
            }
        }
        Ok(())
    }
    pub(crate) fn snapshot(
        &mut self,
        log: &mut RunLog,
        topology: &Result<super::NetworkTopology, CaptureError>,
    ) -> io::Result<ProcessSnapshot> {
        if self.etw.is_none() && self.etw_retry.due(self.origin.elapsed()) {
            self.last_epoch = next_epoch(self.last_epoch);
            self.start_etw(self.last_epoch, log)?;
        }
        let etw = self.etw.as_mut().map(TcpCollector::snapshot);
        if let Some(snapshot) = &etw {
            if snapshot.state == CaptureState::Failed {
                self.fixture.invalidate("EtwConsumerEnded");
                self.last_etw_error.clone_from(&snapshot.error);
                self.etw = None;
                let delay = self.etw_retry.failed(self.origin.elapsed());
                log.record(Event { level:Level::Warning,module:"process_monitor",operation:"etw_recovery_scheduled",result:if snapshot.error.as_ref().is_some_and(|error|error.operation=="ETW consumer progress") { "capture_stalled" } else { "capture_progress_unconfirmed" },windows_error:snapshot.error.as_ref().and_then(|error|error.windows_error),details:&format!("sampling_epoch={}; retry_ms={}; error={:?}; no TCP frame resets ETW retry state",snapshot.session_id,delay.as_millis(),snapshot.error) })?;
            } else if observe_etw_health(&mut self.etw_retry, snapshot, self.origin.elapsed()) {
                self.last_etw_error = None;
            } else if snapshot.error.is_some() {
                self.last_etw_error.clone_from(&snapshot.error);
            }
        }
        let activity = self
            .etw
            .as_ref()
            .map(TcpCollector::network_activity)
            .unwrap_or_default();
        let decision =
            self.policy
                .select_with_network(etw.as_ref(), self.etw_started.elapsed(), activity);
        match decision {
            Decision::Etw => Ok(etw.unwrap_or_else(ProcessSnapshot::idle)),
            Decision::WaitEtw => {
                let mut snapshot = etw.unwrap_or_else(ProcessSnapshot::idle);
                clear_boundary(&mut snapshot);
                Ok(snapshot)
            }
            Decision::RenewEtwEpoch => {
                self.last_epoch = next_epoch(self.last_epoch);
                // Stop and join the owned raw worker before opening the new ETW interval.
                self.tcp = None;
                if let Some(collector) = self.etw.as_mut() {
                    collector.begin_sampling_epoch(self.last_epoch);
                }
                let mut snapshot = etw.unwrap_or_else(ProcessSnapshot::idle);
                recovered_boundary(&mut snapshot, self.last_epoch);
                Ok(snapshot)
            }
            Decision::Tcp => {
                if self.tcp.is_none() {
                    self.fixture.invalidate("PublishedSourceNotEtw");
                    self.last_epoch = next_epoch(self.last_epoch);
                    self.tcp = Some(TcpFallbackCollector::new(self.last_epoch));
                }
                let mut snapshot = self
                    .tcp
                    .as_mut()
                    .expect("TCP source initialized above")
                    .snapshot(topology);
                if let Some(tcp) = snapshot
                    .capture_source
                    .as_mut()
                    .and_then(|source| source.tcp.as_mut())
                {
                    tcp.etw_error.clone_from(&self.last_etw_error);
                    tcp.fallback_reason = self.policy.reason;
                }
                Ok(snapshot)
            }
        }
    }
}
fn observe_etw_health(retry: &mut CaptureRetry, snapshot: &ProcessSnapshot, now: Duration) -> bool {
    if proven_etw(snapshot) {
        retry.healthy(now);
        true
    } else {
        false
    }
}
fn recovered_boundary(snapshot: &mut ProcessSnapshot, epoch: u64) {
    snapshot.session_id = epoch;
    snapshot.sequence = 1;
    clear_boundary(snapshot);
}
fn clear_boundary(snapshot: &mut ProcessSnapshot) {
    snapshot.state = CaptureState::Starting;
    snapshot.error = None;
    snapshot.interval_ns = 0;
    snapshot.processes.clear();
    snapshot.flows.clear();
    snapshot.connections = None;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Etw,
    WaitEtw,
    Tcp,
    RenewEtwEpoch,
}
#[derive(Default)]
struct SourcePolicy {
    tcp_selected: bool,
    fallback_activity: (u64, u64),
    reason: Option<FallbackReason>,
}
fn proven_etw(snapshot: &ProcessSnapshot) -> bool {
    snapshot.state == CaptureState::Available
        && snapshot
            .consumer_heartbeat_age_ms
            .is_some_and(|age| u128::from(age) < super::heartbeat::LIMIT.as_millis())
        && snapshot.capture_source.as_ref().is_some_and(|source| {
            matches!(
                source.mode,
                CaptureMode::Owned | CaptureMode::AttachedReadOnly
            ) && source.heartbeat_verified
                && source.unavailable.is_none()
        })
}
impl SourcePolicy {
    #[cfg(test)]
    fn select(&mut self, etw: Option<&ProcessSnapshot>, waiting: Duration) -> Decision {
        let activity = NetworkActivity {
            consumer_epoch: etw.map_or(0, |snapshot| snapshot.session_id),
            retained: etw.map_or(0, |snapshot| snapshot.sequence),
            idle: Duration::ZERO,
        };
        self.select_with_network(etw, waiting, activity)
    }
    fn select_with_network(
        &mut self,
        etw: Option<&ProcessSnapshot>,
        waiting: Duration,
        activity: NetworkActivity,
    ) -> Decision {
        let has_new_network = activity.retained > 0
            && (activity.consumer_epoch != self.fallback_activity.0
                || activity.retained > self.fallback_activity.1);
        if etw.is_some_and(proven_etw) && activity.idle < Duration::from_secs(15) {
            if self.tcp_selected {
                if !has_new_network {
                    return Decision::Tcp;
                }
                self.tcp_selected = false;
                self.reason = None;
                return Decision::RenewEtwEpoch;
            }
            return Decision::Etw;
        }
        if self.tcp_selected {
            return Decision::Tcp;
        }
        let unavailable = etw.is_none_or(|snapshot| {
            snapshot.state == CaptureState::Failed
                || snapshot
                    .capture_source
                    .as_ref()
                    .is_some_and(|source| match source.unavailable {
                        Some(AttachmentReason::HeartbeatUnverified) => {
                            waiting >= super::heartbeat::LIMIT
                        }
                        Some(AttachmentReason::EstablishingBaseline) | None => false,
                        Some(_) => true,
                    })
                || (snapshot.state == CaptureState::Available && waiting >= super::heartbeat::LIMIT)
        });
        let network_idle = etw.is_some_and(proven_etw) && activity.idle >= Duration::from_secs(15);
        if unavailable || network_idle {
            self.tcp_selected = true;
            self.fallback_activity = (activity.consumer_epoch, activity.retained);
            self.reason = Some(if network_idle {
                FallbackReason::NetworkIdle
            } else {
                FallbackReason::EtwUnavailable
            });
            return Decision::Tcp;
        }
        if etw.is_some_and(|snapshot| snapshot.state == CaptureState::Available) {
            Decision::WaitEtw
        } else {
            Decision::Etw
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process_monitor::{AttachmentReason, CaptureMode, CaptureSource};
    #[test]
    fn healthy_idle_etw_enters_fallback_but_only_a_new_retained_network_event_recovers_it() {
        let mut policy = SourcePolicy::default();
        let snapshot = etw(CaptureState::Available, None);
        let activity = |retained, seconds| super::super::etw::NetworkActivity {
            consumer_epoch: 101,
            retained,
            idle: Duration::from_secs(seconds),
        };
        assert_eq!(
            policy.select_with_network(Some(&snapshot), Duration::from_secs(14), activity(5, 14)),
            Decision::Etw
        );
        assert_eq!(
            policy.select_with_network(Some(&snapshot), Duration::from_secs(15), activity(5, 15)),
            Decision::Tcp
        );
        assert_eq!(policy.reason, Some(FallbackReason::NetworkIdle));
        assert_eq!(
            policy.select_with_network(Some(&snapshot), Duration::from_secs(16), activity(5, 16)),
            Decision::Tcp
        );
        assert_eq!(
            policy.select_with_network(Some(&snapshot), Duration::from_secs(17), activity(6, 0)),
            Decision::RenewEtwEpoch
        );
        assert_eq!(
            policy.select_with_network(Some(&snapshot), Duration::from_secs(18), activity(6, 1)),
            Decision::Etw
        );
        assert_eq!(
            policy.select_with_network(Some(&snapshot), Duration::from_secs(32), activity(6, 15)),
            Decision::Tcp
        );
        let mut unhealthy = snapshot.clone();
        unhealthy.consumer_heartbeat_age_ms = Some(10_000);
        assert_eq!(
            policy.select_with_network(Some(&unhealthy), Duration::from_secs(33), activity(7, 0)),
            Decision::Tcp
        );
        assert_eq!(
            policy.select_with_network(Some(&snapshot), Duration::from_secs(34), activity(7, 1)),
            Decision::RenewEtwEpoch
        );
    }
    fn etw(state: CaptureState, unavailable: Option<AttachmentReason>) -> ProcessSnapshot {
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.session_id = 101;
        snapshot.sequence = if state == CaptureState::Available {
            2
        } else {
            1
        };
        snapshot.state = state;
        snapshot.consumer_heartbeat_age_ms = (state == CaptureState::Available).then_some(0);
        snapshot.capture_source = Some(CaptureSource {
            mode: CaptureMode::AttachedReadOnly,
            session_name: Some("controlled".into()),
            session_guid: Some("fixture".into()),
            owner: None,
            configured_network: true,
            network_schemas: Vec::new(),
            heartbeat_verified: state == CaptureState::Available,
            unavailable,
            tcp: None,
        });
        snapshot
    }
    #[test]
    fn ordinary_interruptions_do_not_switch_and_unverified_attachment_keeps_the_ten_second_window()
    {
        let mut policy = SourcePolicy::default();
        assert_eq!(
            policy.select(
                Some(&etw(CaptureState::Starting, None)),
                Duration::from_secs(1)
            ),
            Decision::Etw
        );
        assert_eq!(
            policy.select(
                Some(&etw(CaptureState::Interrupted, None)),
                Duration::from_secs(20)
            ),
            Decision::Etw
        );
        let unverified = etw(
            CaptureState::Interrupted,
            Some(AttachmentReason::HeartbeatUnverified),
        );
        assert_eq!(
            policy.select(Some(&unverified), Duration::from_secs(9)),
            Decision::Etw
        );
        assert_eq!(
            policy.select(Some(&unverified), Duration::from_secs(10)),
            Decision::Tcp
        );
        let mut tcp = etw(CaptureState::Available, None);
        tcp.capture_source.as_mut().unwrap().mode = CaptureMode::TcpEStats;
        assert!(!proven_etw(&tcp));
        assert_eq!(
            policy.select(Some(&tcp), Duration::from_secs(20)),
            Decision::Tcp
        );
        assert_eq!(
            policy.select(
                Some(&etw(CaptureState::Available, None)),
                Duration::from_secs(21)
            ),
            Decision::RenewEtwEpoch
        );
    }
    #[test]
    fn tcp_success_never_resets_the_independent_etw_recovery_budget() {
        let mut retry = CaptureRetry::default();
        assert_eq!(retry.failed(Duration::ZERO), Duration::from_secs(1));
        let mut tcp = etw(CaptureState::Available, None);
        tcp.capture_source.as_mut().unwrap().mode = CaptureMode::TcpEStats;
        for second in 1..=121 {
            assert!(!observe_etw_health(
                &mut retry,
                &tcp,
                Duration::from_secs(second)
            ));
        }
        assert_eq!(
            retry.failed(Duration::from_secs(122)),
            Duration::from_secs(2)
        );
        let verified = etw(CaptureState::Available, None);
        assert!(observe_etw_health(
            &mut retry,
            &verified,
            Duration::from_secs(123)
        ));
        assert!(observe_etw_health(
            &mut retry,
            &verified,
            Duration::from_secs(184)
        ));
        assert_eq!(
            retry.failed(Duration::from_secs(185)),
            Duration::from_secs(1)
        );
    }
    fn measured_etw(
        sampler: &mut super::super::TcpSampler,
        identity: &super::super::ProcessIdentity,
        bytes: u32,
        second: u64,
    ) -> ProcessSnapshot {
        sampler.record(super::super::TcpTraffic {
            identity: identity.clone(),
            direction: super::super::Direction::Upload,
            bytes,
        });
        let mut snapshot = sampler.sample(Duration::from_secs(second), second * 1000);
        snapshot.capture_source = etw(CaptureState::Available, None).capture_source;
        snapshot.consumer_heartbeat_age_ms = Some(0);
        snapshot
    }
    fn tcp_row(
        identity: &super::super::ProcessIdentity,
        outgoing: u64,
    ) -> super::super::tcp_fallback::TcpObservation {
        use super::super::tcp_fallback::{TcpConnectionKey, TcpCounters, TcpObservation};
        TcpObservation {
            connection: TcpConnectionKey {
                identity: identity.clone(),
                local: "192.0.2.1:40000".parse().unwrap(),
                remote: "198.51.100.2:443".parse().unwrap(),
                created_at_100ns: 200,
            },
            counters: Ok(TcpCounters {
                enabled: true,
                newly_enabled: false,
                outgoing,
                incoming: 0,
            }),
        }
    }
    #[test]
    fn source_handoff_discards_overlap_and_history_counts_only_completed_source_intervals_once() {
        use super::super::{ProcessIdentity, TcpSampler, tcp_fallback::TcpFallbackSampler};
        use crate::{
            history::LocalDate,
            process_details::ProcessSort,
            process_history::{HISTORY_FILE, HistoryRange, HistoryTime, ProcessHistory},
        };
        let root = std::env::temp_dir().join(format!(
            "TrafficMonitor-ticket42-epoch-{}-{}",
            std::process::id(),
            next_epoch(0)
        ));
        std::fs::create_dir(&root).unwrap();
        let mut history = ProcessHistory::open(&root).unwrap();
        let time = HistoryTime {
            date: LocalDate::new(2026, 10, 24).unwrap(),
            elapsed_seconds: 100,
            previous_day_seconds: [86400; 29],
        };
        let identity = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "fixture.exe".into(),
        };
        let mut policy = SourcePolicy::default();
        let mut native = TcpSampler::new(101);
        let _ = native.sample(Duration::ZERO, 0);
        let first = measured_etw(&mut native, &identity, 100, 1);
        assert_eq!(
            policy.select(Some(&first), Duration::from_secs(1)),
            Decision::Etw
        );
        history.observe(&first, time).unwrap();
        history.observe(&first, time).unwrap();
        assert_eq!(
            policy.select(
                Some(&etw(CaptureState::Failed, None)),
                Duration::from_secs(2)
            ),
            Decision::Tcp
        );
        let tcp_epoch = next_epoch(101);
        let mut tcp = TcpFallbackSampler::new(tcp_epoch);
        let row = |outgoing| tcp_row(&identity, outgoing);
        history
            .observe(
                &tcp.sample(Ok(vec![row(1000)]), Duration::from_secs(1), 2000),
                time,
            )
            .unwrap();
        let measured = tcp.sample(Ok(vec![row(1100)]), Duration::from_secs(2), 3000);
        history.observe(&measured, time).unwrap();
        history.observe(&measured, time).unwrap();
        let unknown = tcp.sample(
            Err(CaptureError {
                operation: "fixture counter read".into(),
                windows_error: Some(5),
                message: "controlled denied".into(),
            }),
            Duration::from_secs(3),
            4000,
        );
        assert_eq!(unknown.state, CaptureState::Interrupted);
        assert_eq!(unknown.interval_ns, 0);
        history.observe(&unknown, time).unwrap();
        let mut overlap = measured_etw(&mut native, &identity, 9999, 4);
        assert_eq!(
            policy.select(Some(&overlap), Duration::from_secs(4)),
            Decision::RenewEtwEpoch
        );
        let recovered_epoch = next_epoch(tcp_epoch);
        recovered_boundary(&mut overlap, recovered_epoch);
        assert!(overlap.processes.is_empty() && overlap.flows.is_empty());
        assert_eq!(overlap.interval_ns, 0);
        assert_ne!(overlap.session_id, 101);
        assert_ne!(overlap.session_id, tcp_epoch);
        history.observe(&overlap, time).unwrap();
        let mut recovered = TcpSampler::new(recovered_epoch);
        let _ = recovered.sample(Duration::from_secs(4), 4000);
        let final_interval = measured_etw(&mut recovered, &identity, 20, 5);
        history.observe(&final_interval, time).unwrap();
        history.observe(&final_interval, time).unwrap();
        let rows = history.rows(HistoryRange::Today, time, ProcessSort::Name, false);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].upload_total, 220,
            "hidden candidate overlap and unavailable polls cannot enter history"
        );
        drop(history);
        std::fs::remove_file(root.join(HISTORY_FILE)).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
