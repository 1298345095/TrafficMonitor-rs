//! Read-only foreign-session capabilities are separate from durable owned-session proof.
use super::super::{
    AttachmentReason, CaptureError, CaptureMode, CaptureSource, CaptureState, Protocol,
};
use std::net::SocketAddr;
use windows::Win32::System::Diagnostics::Etw::{
    EVENT_TRACE_FLAG_NETWORK_TCPIP, EVENT_TRACE_FLAG_PROCESS, EVENT_TRACE_PROPERTIES,
    EVENT_TRACE_REAL_TIME_MODE, EVENT_TRACE_SYSTEM_LOGGER_MODE,
};
use windows::core::GUID;

pub(super) struct Attachment {
    cutoff_100ns: i64,
    schemas: u8,
    ready: bool,
    configuration: Option<AttachmentReason>,
    guid: GUID,
    status: Option<AttachmentReason>,
    was_available: bool,
}
impl Attachment {
    pub(super) fn new(cutoff_100ns: i64) -> Self {
        Self {
            cutoff_100ns,
            schemas: 0,
            ready: false,
            configuration: None,
            guid: GUID::zeroed(),
            status: None,
            was_available: false,
        }
    }
    pub(super) fn configure(
        &mut self,
        properties: &EVENT_TRACE_PROPERTIES,
        expected_guid: GUID,
    ) -> bool {
        self.guid = expected_guid;
        let configuration = if properties.Wnode.Guid != expected_guid {
            Some(AttachmentReason::SessionChanged)
        } else if properties.LogFileMode & EVENT_TRACE_REAL_TIME_MODE == 0 {
            Some(AttachmentReason::NotRealTime)
        } else if properties.LogFileMode & EVENT_TRACE_SYSTEM_LOGGER_MODE == 0
            || properties.EnableFlags & (EVENT_TRACE_FLAG_NETWORK_TCPIP | EVENT_TRACE_FLAG_PROCESS)
                != (EVENT_TRACE_FLAG_NETWORK_TCPIP | EVENT_TRACE_FLAG_PROCESS)
        {
            Some(AttachmentReason::MissingSystemNetworkOrProcessEvents)
        } else {
            None
        };
        let changed = configuration != self.configuration;
        if changed {
            self.ready = false;
            self.schemas = 0;
            self.cutoff_100ns = super::clock::filetime_now();
        }
        self.configuration = configuration;
        changed
    }
    pub(super) fn observe(&mut self, protocol: Protocol, address: SocketAddr, timestamp: i64) {
        if timestamp < self.cutoff_100ns {
            return;
        }
        let bit = match (protocol, address.is_ipv6()) {
            (Protocol::Tcp, false) => 1,
            (Protocol::Tcp, true) => 2,
            (Protocol::Udp, false) => 4,
            (Protocol::Udp, true) => 8,
        };
        self.schemas |= bit;
    }
    pub(super) fn reason(&self, heartbeat_fresh: bool) -> Option<AttachmentReason> {
        if self.configuration.is_some() {
            self.configuration
        } else if !heartbeat_fresh {
            Some(AttachmentReason::HeartbeatUnverified)
        } else {
            None
        }
    }
    pub(super) fn current(&self, timestamp: i64) -> bool {
        timestamp >= self.cutoff_100ns
    }
    pub(super) fn accepts(&self, timestamp: i64) -> bool {
        self.ready && self.current(timestamp)
    }
    pub(super) fn advance(
        &mut self,
        heartbeat_fresh: bool,
        timestamp: i64,
    ) -> Option<AttachmentReason> {
        self.status = self.reason(heartbeat_fresh);
        if self.status.is_some() {
            self.ready = false;
        } else if !self.ready {
            self.ready = true;
            self.cutoff_100ns = timestamp;
            self.status = Some(AttachmentReason::EstablishingBaseline);
        }
        self.status
    }
    pub(super) fn source(&self, heartbeat_fresh: bool) -> CaptureSource {
        CaptureSource {
            mode: CaptureMode::AttachedReadOnly,
            session_name: Some(super::SESSION_NAME.into()),
            session_guid: Some(format!("{:?}", self.guid)),
            owner: None,
            configured_network: self.configuration.is_none(),
            network_schemas: [
                (1, "TCP IPv4"),
                (2, "TCP IPv6"),
                (4, "UDP IPv4"),
                (8, "UDP IPv6"),
            ]
            .into_iter()
            .filter(|(bit, _)| self.schemas & bit != 0)
            .map(|(_, name)| name.into())
            .collect(),
            heartbeat_verified: heartbeat_fresh,
            unavailable: if self.needs_reopen() {
                Some(AttachmentReason::ConsumerProgressUnconfirmed)
            } else {
                self.status.or(self.reason(heartbeat_fresh))
            },
            tcp: None,
        }
    }
    pub(super) fn available(&mut self) {
        self.was_available = true;
    }
    fn needs_reopen(&self) -> bool {
        self.was_available && self.status == Some(AttachmentReason::HeartbeatUnverified)
    }
    pub(super) fn disposition(&self) -> Option<(CaptureState, CaptureError)> {
        let reason = self.status?;
        let reopen = self.needs_reopen();
        Some((
            if reopen || reason == AttachmentReason::SessionChanged {
                CaptureState::Failed
            } else {
                CaptureState::Interrupted
            },
            CaptureError {
                operation: if reopen {
                    "ETW attached consumer progress"
                } else {
                    "ETW attachment capability"
                }
                .into(),
                windows_error: None,
                message: if reopen {
                    "previously available attached consumer progress cannot be confirmed: no fresh same-consumer heartbeat for 10 seconds; reopening only this reader".into()
                } else {
                    format!("{reason:?}")
                },
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_only_foreign_capture_is_unavailable_without_fresh_same_consumer_heartbeat() {
        let mut attachment = Attachment::new(100);
        for protocol in [
            crate::process_monitor::Protocol::Tcp,
            crate::process_monitor::Protocol::Udp,
        ] {
            for address in ["127.0.0.1:80", "[::1]:80"] {
                attachment.observe(protocol, address.parse().unwrap(), 101);
            }
        }
        assert_eq!(
            attachment.reason(false),
            Some(AttachmentReason::HeartbeatUnverified)
        );
        assert!(!attachment.accepts(101));
    }

    #[test]
    fn attachment_discards_backlog_and_requires_a_new_interval_after_readiness_or_health_loss() {
        let mut attachment = Attachment::new(100);
        for protocol in [Protocol::Tcp, Protocol::Udp] {
            for address in ["127.0.0.1:80", "[::1]:80"] {
                attachment.observe(protocol, address.parse().unwrap(), 99);
            }
        }
        assert_eq!(
            attachment.source(true).network_schemas,
            [] as [std::string::String; 0]
        );
        for protocol in [Protocol::Tcp, Protocol::Udp] {
            for address in ["127.0.0.1:80", "[::1]:80"] {
                attachment.observe(protocol, address.parse().unwrap(), 101);
            }
        }
        assert_eq!(
            attachment.advance(true, 200),
            Some(AttachmentReason::EstablishingBaseline)
        );
        assert!(!attachment.accepts(199));
        assert!(attachment.accepts(201));
        assert_eq!(attachment.advance(true, 300), None);
        assert_eq!(
            attachment.advance(false, 400),
            Some(AttachmentReason::HeartbeatUnverified)
        );
        assert!(!attachment.accepts(401));
        assert_eq!(
            attachment.advance(true, 500),
            Some(AttachmentReason::EstablishingBaseline)
        );
        assert!(!attachment.accepts(499));
        assert!(attachment.accepts(501));
    }
}
