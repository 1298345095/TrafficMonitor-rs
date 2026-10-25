//! UDP owner-module rows are endpoint evidence, never a per-packet PID certificate.
use super::packet::Datagram;
use crate::process_monitor::{CaptureError, FlowTraffic, ProcessIdentity, Protocol};
use std::{
    collections::BTreeSet,
    net::{Ipv4Addr, SocketAddrV4},
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct BoundEndpoint {
    pub pid: u32,
    pub local: SocketAddrV4,
    pub bound_at_100ns: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ObserverDomain {
    pub id: u64,
    pub addresses: Vec<Ipv4Addr>,
}
#[derive(Clone)]
pub(super) struct Observation {
    pub packet: Datagram,
    pub interface_id: u64,
    pub received_filetime_100ns: u64,
    /// Native input resolves ownership within its own bracketed receive batch, before queueing.
    pub inferred: Option<Result<Option<FlowTraffic>, CaptureError>>,
}
pub(super) fn attribute(
    observation: &Observation,
    before: &[BoundEndpoint],
    after: &[BoundEndpoint],
    domains: &[ObserverDomain],
    mut resolve: impl FnMut(u32, u64) -> Result<ProcessIdentity, CaptureError>,
) -> Result<Option<FlowTraffic>, CaptureError> {
    let packet = observation.packet;
    if packet.source.ip().is_loopback() || packet.destination.ip().is_loopback() {
        return Ok(None);
    }
    let ids = |ip: &Ipv4Addr| {
        domains
            .iter()
            .filter(|domain| domain.addresses.contains(ip))
            .map(|domain| domain.id)
            .collect::<BTreeSet<_>>()
    };
    let source = ids(packet.source.ip());
    let destination = ids(packet.destination.ip());
    let (local, upload, interfaces) = match (source.is_empty(), destination.is_empty()) {
        (false, true) => (packet.source, true, source),
        (true, false) => (packet.destination, false, destination),
        _ => return Ok(None),
    };
    if interfaces.len() != 1 {
        return Err(unavailable(
            "local address belongs to multiple observer interfaces",
        ));
    }
    if !interfaces.contains(&observation.interface_id) {
        return Ok(None);
    }
    let matches = |row: &&BoundEndpoint| {
        row.local.port() == local.port()
            && (row.local.ip().is_unspecified() || row.local.ip() == local.ip())
    };
    let mut candidates = before.iter().filter(matches);
    let candidate = candidates
        .next()
        .ok_or_else(|| unavailable("no bound endpoint at the interval start"))?;
    if candidates.next().is_some() {
        return Err(unavailable("multiple bound endpoint candidates"));
    }
    let mut current = after.iter().filter(matches);
    if current.next() != Some(candidate) || current.next().is_some() {
        return Err(unavailable(
            "endpoint disappeared, rebound or became ambiguous during the interval",
        ));
    }
    let bound = u64::try_from(candidate.bound_at_100ns)
        .ok()
        .filter(|time| *time > 0)
        .ok_or_else(|| unavailable("bind generation is unavailable"))?;
    if candidate.pid == 0 {
        return Err(unavailable("native owning PID is unavailable"));
    }
    let identity = resolve(candidate.pid, observation.received_filetime_100ns)?;
    if identity.pid == 0
        || identity.pid != candidate.pid
        || identity
            .started_at_100ns
            .is_none_or(|birth| birth == 0 || birth > bound)
        || bound > observation.received_filetime_100ns
    {
        return Err(unavailable(
            "process birth or bind generation does not match packet observation",
        ));
    }
    let bytes = u64::from(packet.ipv4_bytes);
    Ok(Some(FlowTraffic {
        identity,
        protocol: Protocol::Udp,
        source: packet.source.into(),
        destination: packet.destination.into(),
        interface_id: Some(observation.interface_id),
        upload_bytes: if upload { bytes } else { 0 },
        download_bytes: if upload { 0 } else { bytes },
    }))
}
fn unavailable(message: &str) -> CaptureError {
    CaptureError {
        operation: "UDP endpoint ownership".into(),
        windows_error: None,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_pid_rebinding_or_unverified_birth_never_assigns_observed_udp_bytes() {
        let domain = ObserverDomain {
            id: 7,
            addresses: vec!["192.0.2.1".parse().unwrap()],
        };
        let observation = Observation {
            packet: Datagram {
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
                ipv4_bytes: 44,
            },
            interface_id: 7,
            received_filetime_100ns: 300,
            inferred: None,
        };
        let unknown = BoundEndpoint {
            pid: 0,
            local: observation.packet.source,
            bound_at_100ns: 200,
        };
        assert!(
            attribute(
                &observation,
                std::slice::from_ref(&unknown),
                std::slice::from_ref(&unknown),
                std::slice::from_ref(&domain),
                |_, _| panic!("unknown native PID cannot trigger a guessed process lookup")
            )
            .is_err()
        );
        let stable = BoundEndpoint { pid: 42, ..unknown };
        let mut rebound = stable.clone();
        rebound.bound_at_100ns = 250;
        assert!(
            attribute(
                &observation,
                std::slice::from_ref(&stable),
                &[rebound],
                std::slice::from_ref(&domain),
                |_, _| panic!("rebound endpoint cannot charge an old packet")
            )
            .is_err()
        );
        for birth in [None, Some(0), Some(250)] {
            assert!(
                attribute(
                    &observation,
                    std::slice::from_ref(&stable),
                    std::slice::from_ref(&stable),
                    std::slice::from_ref(&domain),
                    |pid, _| Ok(ProcessIdentity {
                        pid,
                        started_at_100ns: birth,
                        name: String::new()
                    })
                )
                .is_err()
            );
        }
        let error = attribute(
            &observation,
            std::slice::from_ref(&stable),
            std::slice::from_ref(&stable),
            &[domain],
            |_, _| {
                Err(CaptureError {
                    operation: "UDP process pin".into(),
                    windows_error: Some(5),
                    message: "controlled access denied".into(),
                })
            },
        )
        .unwrap_err();
        assert_eq!(error.operation, "UDP process pin");
        assert_eq!(error.windows_error, Some(5));
    }

    #[test]
    fn incoming_unique_wildcard_uses_destination_owner_and_exact_plus_wildcard_is_ambiguous() {
        let wildcard = BoundEndpoint {
            pid: 42,
            local: "0.0.0.0:5000".parse().unwrap(),
            bound_at_100ns: 200,
        };
        let same_source_port = BoundEndpoint {
            pid: 77,
            local: "192.0.2.1:53".parse().unwrap(),
            bound_at_100ns: 200,
        };
        let rows = vec![same_source_port, wildcard.clone()];
        let domains = vec![ObserverDomain {
            id: 7,
            addresses: vec!["192.0.2.1".parse().unwrap()],
        }];
        let observation = Observation {
            packet: Datagram {
                source: "203.0.113.2:53".parse().unwrap(),
                destination: "192.0.2.1:5000".parse().unwrap(),
                ipv4_bytes: 44,
            },
            interface_id: 7,
            received_filetime_100ns: 300,
            inferred: None,
        };
        let flow = attribute(&observation, &rows, &rows, &domains, |pid, _| {
            assert_eq!(
                pid, 42,
                "a familiar source port cannot select an unrelated local owner"
            );
            Ok(ProcessIdentity {
                pid,
                started_at_100ns: Some(100),
                name: "fixture.exe".into(),
            })
        })
        .unwrap()
        .unwrap();
        assert_eq!((flow.upload_bytes, flow.download_bytes), (0, 44));
        let exact = BoundEndpoint {
            pid: 77,
            local: "192.0.2.1:5000".parse().unwrap(),
            bound_at_100ns: 200,
        };
        let ambiguous = vec![wildcard, exact];
        assert!(
            attribute(
                &observation,
                &ambiguous,
                &ambiguous,
                &domains,
                |_, _| panic!("ambiguous endpoints must never choose a PID")
            )
            .is_err()
        );
        assert!(
            attribute(&observation, &rows, &ambiguous, &domains, |_, _| panic!(
                "new ambiguous binding must discard the interval"
            ))
            .is_err()
        );
    }

    #[test]
    fn complete_local_address_and_unique_binding_determine_owner_instead_of_first_matching_port() {
        let rows = vec![
            BoundEndpoint {
                pid: 77,
                local: "192.0.2.2:5000".parse().unwrap(),
                bound_at_100ns: 200,
            },
            BoundEndpoint {
                pid: 42,
                local: "192.0.2.1:5000".parse().unwrap(),
                bound_at_100ns: 200,
            },
        ];
        let domains = vec![ObserverDomain {
            id: 7,
            addresses: vec!["192.0.2.1".parse().unwrap(), "192.0.2.2".parse().unwrap()],
        }];
        let packet = Datagram {
            source: "192.0.2.1:5000".parse().unwrap(),
            destination: "203.0.113.2:443".parse().unwrap(),
            ipv4_bytes: 44,
        };
        let flow = attribute(
            &Observation {
                packet,
                interface_id: 7,
                received_filetime_100ns: 300,
                inferred: None,
            },
            &rows,
            &rows,
            &domains,
            |pid, time| {
                assert_eq!(pid, 42);
                assert_eq!(time, 300);
                Ok(ProcessIdentity {
                    pid,
                    started_at_100ns: Some(100),
                    name: "fixture.exe".into(),
                })
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(flow.identity.pid, 42);
        assert_eq!(flow.interface_id, Some(7));
        assert_eq!((flow.upload_bytes, flow.download_bytes), (44, 0));
    }
}
