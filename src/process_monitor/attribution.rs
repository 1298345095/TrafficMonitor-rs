//! Address-based attribution: classic network ETW records contain no interface LUID.
#![allow(
    unsafe_code,
    reason = "read-only IP Helper address table copied into owned values"
)]
use super::{CaptureError, CaptureState, FlowTraffic, ProcessSnapshot, ProcessTraffic, Protocol};
use crate::monitor::NetworkSelection;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io,
    mem::size_of,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};
use windows::Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA},
    NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
    },
    Networking::WinSock::{
        AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS,
    },
};

pub(crate) const MAX_DIAGNOSTIC_FLOWS: usize = 32;
pub(crate) const MAX_DIAGNOSTIC_INTERFACES: usize = 32;
pub(crate) const MAX_DIAGNOSTIC_ADDRESSES: usize = 32;
pub(crate) const MAX_DIAGNOSTIC_NAME_CHARS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttributionFailure {
    NoExactConnectedAddress,
    MultipleExactInterfaces,
    TunnelPrefixConflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RejectedFlow {
    pub flow: FlowTraffic,
    pub reason: AttributionFailure,
    pub omitted_name_chars: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributionDiagnostics {
    pub rejected_flows: Vec<RejectedFlow>,
    pub omitted_flows: u64,
    /// The address table used for this snapshot's classification, not a later OS query.
    pub topology: NetworkTopology,
    pub omitted_interfaces: usize,
    pub omitted_addresses: usize,
}

impl AttributionDiagnostics {
    fn new(topology: &NetworkTopology) -> Self {
        let omitted_interfaces = topology
            .interfaces
            .len()
            .saturating_sub(MAX_DIAGNOSTIC_INTERFACES);
        let mut omitted_addresses = topology
            .interfaces
            .iter()
            .skip(MAX_DIAGNOSTIC_INTERFACES)
            .map(|interface| interface.addresses.len())
            .sum::<usize>();
        let interfaces = topology
            .interfaces
            .iter()
            .take(MAX_DIAGNOSTIC_INTERFACES)
            .map(|interface| {
                omitted_addresses = omitted_addresses.saturating_add(
                    interface
                        .addresses
                        .len()
                        .saturating_sub(MAX_DIAGNOSTIC_ADDRESSES),
                );
                NetworkInterface {
                    id: interface.id,
                    connected: interface.connected,
                    loopback: interface.loopback,
                    tunnel: interface.tunnel,
                    addresses: interface
                        .addresses
                        .iter()
                        .copied()
                        .take(MAX_DIAGNOSTIC_ADDRESSES)
                        .collect(),
                }
            })
            .collect();
        Self {
            rejected_flows: Vec::new(),
            omitted_flows: 0,
            topology: NetworkTopology {
                interfaces,
                automatic_interface: topology.automatic_interface,
            },
            omitted_interfaces,
            omitted_addresses,
        }
    }
    fn reject(&mut self, flow: &FlowTraffic, reason: AttributionFailure) {
        if self.rejected_flows.len() == MAX_DIAGNOSTIC_FLOWS {
            self.omitted_flows = self.omitted_flows.saturating_add(1);
            return;
        }
        let mut flow = flow.clone();
        let omitted_name_chars = flow
            .identity
            .name
            .chars()
            .count()
            .saturating_sub(MAX_DIAGNOSTIC_NAME_CHARS);
        flow.identity.name = flow
            .identity
            .name
            .chars()
            .take(MAX_DIAGNOSTIC_NAME_CHARS)
            .collect();
        self.rejected_flows.push(RejectedFlow {
            flow,
            reason,
            omitted_name_chars,
        });
    }
    pub(crate) fn within_limits(&self) -> bool {
        self.rejected_flows.len() <= MAX_DIAGNOSTIC_FLOWS
            && self.topology.interfaces.len() <= MAX_DIAGNOSTIC_INTERFACES
            && self
                .topology
                .interfaces
                .iter()
                .all(|interface| interface.addresses.len() <= MAX_DIAGNOSTIC_ADDRESSES)
            && self.rejected_flows.iter().all(|rejected| {
                rejected.flow.identity.name.chars().count() <= MAX_DIAGNOSTIC_NAME_CHARS
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub id: u64,
    pub connected: bool,
    pub loopback: bool,
    /// Recognized TUN/TAP transport, not every virtual adapter.
    pub tunnel: bool,
    pub addresses: Vec<(IpAddr, u8)>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[allow(
    clippy::unsafe_derive_deserialize,
    reason = "query's FFI builds a new owned table and never consumes deserialized fields"
)]
pub struct NetworkTopology {
    pub interfaces: Vec<NetworkInterface>,
    pub automatic_interface: Option<u64>,
}
impl NetworkTopology {
    /// Queries the same interface LUIDs/default route as basic monitoring.
    /// # Errors
    /// Returns IP Helper failures; no packet capture or network mutation occurs.
    pub fn query() -> io::Result<Self> {
        let (interfaces, automatic_interface) =
            crate::monitor::system::interfaces().map_err(|error| match error.windows_error {
                Some(code) => io::Error::from_raw_os_error(code),
                None => io::Error::other(error.message),
            })?;
        let mut output = Self {
            interfaces: interfaces
                .into_iter()
                .map(|i| NetworkInterface {
                    id: i.id,
                    connected: i.connected,
                    loopback: i.loopback,
                    tunnel: false,
                    addresses: Vec::new(),
                })
                .collect(),
            automatic_interface,
        };
        let mut bytes = 15_000_u32;
        for _ in 0..3 {
            let mut buffer = vec![
                IP_ADAPTER_ADDRESSES_LH::default();
                (bytes as usize)
                    .div_ceil(size_of::<IP_ADAPTER_ADDRESSES_LH>())
                    .max(1)
            ];
            bytes = u32::try_from(buffer.len() * size_of::<IP_ADAPTER_ADDRESSES_LH>())
                .map_err(io::Error::other)?;
            // SAFETY: aligned owned allocation is writable for exactly the advertised size.
            let result = unsafe {
                GetAdaptersAddresses(
                    u32::from(AF_UNSPEC.0),
                    GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER,
                    None,
                    Some(buffer.as_mut_ptr()),
                    &raw mut bytes,
                )
            };
            if result == ERROR_NO_DATA.0 {
                return Ok(output);
            }
            if result == ERROR_BUFFER_OVERFLOW.0 && bytes <= 16 * 1024 * 1024 {
                continue;
            }
            if result != 0 {
                return Err(io::Error::from_raw_os_error(
                    i32::try_from(result).unwrap_or(1),
                ));
            }
            let mut pointer = buffer.as_ptr();
            while !pointer.is_null() {
                // SAFETY: successful IP Helper call initialized linked nodes in the live allocation.
                let adapter = unsafe { &*pointer };
                // SAFETY: IP Helper initialized Luid's integer union member.
                if let Some(interface) = output
                    .interfaces
                    .iter_mut()
                    .find(|i| i.id == unsafe { adapter.Luid.Value })
                {
                    // SAFETY: adapter strings are terminated in the live IP Helper allocation.
                    let name = unsafe {
                        adapter.FriendlyName.to_string().unwrap_or_default()
                            + " "
                            + &adapter.Description.to_string().unwrap_or_default()
                    }
                    .to_lowercase();
                    interface.tunnel = [
                        "tun",
                        "tap",
                        "mihomo",
                        "clash",
                        "wireguard",
                        "tailscale",
                        "zerotier",
                    ]
                    .iter()
                    .any(|word| name.contains(word));
                    let mut address = adapter.FirstUnicastAddress;
                    while !address.is_null() {
                        // SAFETY: all address links share the allocation lifetime.
                        let entry = unsafe { &*address };
                        if let Some(ip) = copy_address(entry.Address) {
                            interface.addresses.push((ip, entry.OnLinkPrefixLength));
                        }
                        address = entry.Next;
                    }
                    interface.addresses.sort();
                }
                pointer = adapter.Next;
            }
            return Ok(output);
        }
        Err(io::Error::other("network address table kept changing"))
    }
    fn selected(&self, selection: NetworkSelection) -> Vec<u64> {
        self.interfaces
            .iter()
            .filter(|i| {
                i.connected
                    && match selection {
                        NetworkSelection::Automatic => Some(i.id) == self.automatic_interface,
                        NetworkSelection::Interface(id) => i.id == id,
                        NetworkSelection::All => !i.loopback,
                    }
            })
            .map(|i| i.id)
            .collect()
    }
    fn locate(
        &self,
        source: IpAddr,
        destination: IpAddr,
    ) -> Result<&NetworkInterface, AttributionFailure> {
        let mut exact = self.interfaces.iter().filter(|i| {
            i.connected
                && i.addresses
                    .iter()
                    .any(|(a, _)| *a == source || *a == destination)
        });
        let first = exact
            .next()
            .ok_or(AttributionFailure::NoExactConnectedAddress)?;
        if exact.next().is_some() {
            return Err(AttributionFailure::MultipleExactInterfaces);
        }
        // A physical source address plus another interface's TUN fake-IP route
        // does not establish the actual interface. Keep that interval partial.
        if self.interfaces.iter().any(|i| {
            i.id != first.id
                && i.connected
                && i.tunnel
                && i.addresses.iter().any(|(address, prefix)| {
                    prefix_contains(*address, *prefix, source)
                        || prefix_contains(*address, *prefix, destination)
                })
        }) {
            return Err(AttributionFailure::TunnelPrefixConflict);
        }
        Ok(first)
    }
}
fn prefix_contains(network: IpAddr, prefix: u8, address: IpAddr) -> bool {
    match (network, address) {
        (IpAddr::V4(network), IpAddr::V4(address)) if (1..=32).contains(&prefix) => {
            (u32::from(network) >> (32 - prefix)) == (u32::from(address) >> (32 - prefix))
        }
        (IpAddr::V6(network), IpAddr::V6(address)) if (1..=128).contains(&prefix) => {
            (u128::from(network) >> (128 - prefix)) == (u128::from(address) >> (128 - prefix))
        }
        _ => false,
    }
}
fn copy_address(address: SOCKET_ADDRESS) -> Option<IpAddr> {
    if address.lpSockaddr.is_null() {
        return None;
    }
    // SAFETY: family is present in every initialized Windows socket address.
    let family = unsafe { (*address.lpSockaddr).sa_family };
    let length = usize::try_from(address.iSockaddrLength).ok()?;
    if family == AF_INET && length >= size_of::<SOCKADDR_IN>() {
        // SAFETY: family and advertised byte length identify a complete IPv4 address.
        let value = unsafe { address.lpSockaddr.cast::<SOCKADDR_IN>().read_unaligned() };
        // SAFETY: AF_INET initializes S_addr, in network byte order.
        Some(Ipv4Addr::from(unsafe { value.sin_addr.S_un.S_addr }.to_ne_bytes()).into())
    } else if family == AF_INET6 && length >= size_of::<SOCKADDR_IN6>() {
        // SAFETY: family and advertised length identify a complete IPv6 address.
        let value = unsafe { address.lpSockaddr.cast::<SOCKADDR_IN6>().read_unaligned() };
        // SAFETY: AF_INET6 initializes the 16-byte IPv6 union member.
        Some(Ipv6Addr::from(unsafe { value.sin6_addr.u.Byte }).into())
    } else {
        None
    }
}

/// Applies one desktop's connection choice to a service interval, without accumulating old intervals.
/// A loopback-only choice excludes definite non-loopback endpoints before interface attribution.
/// Unresolved endpoints and existing capture gaps retain their unavailable state.
#[must_use]
pub fn select_snapshot(
    snapshot: ProcessSnapshot,
    selection: NetworkSelection,
    topology: &NetworkTopology,
) -> ProcessSnapshot {
    select_interval(snapshot, selection, topology, false)
}

pub(crate) fn select_snapshot_with_diagnostics(
    snapshot: ProcessSnapshot,
    selection: NetworkSelection,
    topology: &NetworkTopology,
) -> ProcessSnapshot {
    select_interval(snapshot, selection, topology, true)
}

fn select_interval(
    mut snapshot: ProcessSnapshot,
    selection: NetworkSelection,
    topology: &NetworkTopology,
    diagnostics: bool,
) -> ProcessSnapshot {
    snapshot.attribution_diagnostics = None;
    snapshot.selection = selection;
    snapshot.effective_interfaces = topology.selected(selection);
    if matches!(snapshot.state, CaptureState::Idle | CaptureState::Failed) {
        return snapshot;
    }
    let loopback_only = !snapshot.effective_interfaces.is_empty()
        && topology
            .interfaces
            .iter()
            .filter(|interface| snapshot.effective_interfaces.contains(&interface.id))
            .all(|interface| interface.loopback);
    let mut evidence = diagnostics.then(|| AttributionDiagnostics::new(topology));
    let capture_complete = snapshot.state == CaptureState::Available
        && snapshot.interval_ns > 0
        && snapshot.events_lost == 0
        && snapshot.buffers_lost == 0
        && snapshot.unattributed_events == 0;
    let mut only_multicast_receives_rejected = true;
    snapshot.flows.retain_mut(|flow| {
        // Multicast receives may have no endpoint matching a local address.
        // A loopback-only view can exclude two definite non-loopback endpoints
        // before resolving their physical interface.
        if loopback_only
            && [flow.source.ip(), flow.destination.ip()]
                .into_iter()
                .map(|ip| ip.to_canonical())
                .all(|ip| !ip.is_unspecified() && !ip.is_loopback())
        {
            return false;
        }
        let interface = match topology.locate(flow.source.ip(), flow.destination.ip()) {
            Ok(interface) => interface,
            Err(reason) => {
                let source = flow.source.ip().to_canonical();
                only_multicast_receives_rejected &= flow.protocol == Protocol::Udp
                    && flow.upload_bytes == 0
                    && flow.download_bytes > 0
                    && flow.destination.ip().to_canonical().is_multicast()
                    && !source.is_unspecified()
                    && !source.is_multicast()
                    && !source.is_loopback();
                snapshot.unattributed_events = snapshot.unattributed_events.saturating_add(1);
                if let Some(evidence) = &mut evidence {
                    evidence.reject(flow, reason);
                }
                return false;
            }
        };
        flow.interface_id = Some(interface.id);
        snapshot.effective_interfaces.contains(&interface.id)
    });
    snapshot.attribution_diagnostics = evidence;
    let mut rows = BTreeMap::new();
    for flow in &snapshot.flows {
        let row = rows.entry(flow.identity.clone()).or_insert((0_u64, 0_u64));
        row.0 = row.0.saturating_add(flow.upload_bytes);
        row.1 = row.1.saturating_add(flow.download_bytes);
    }
    snapshot.processes = rows
        .into_iter()
        .map(
            |(identity, (upload_bytes, download_bytes))| ProcessTraffic {
                identity,
                upload_bytes,
                download_bytes,
            },
        )
        .collect();
    if snapshot.unattributed_events > 0 || snapshot.effective_interfaces.is_empty() {
        // Classic network ETW supplies no ingress interface for multicast receives.
        // Do not guess from the default route or an IPv6 link-local prefix shared
        // by several adapters. Keep known current ranking data explicitly partial;
        // losses, unresolved unicast, and pre-existing gaps still invalidate rates.
        let partial = capture_complete
            && only_multicast_receives_rejected
            && !snapshot.effective_interfaces.is_empty();
        snapshot.state = if partial {
            CaptureState::Partial
        } else {
            CaptureState::Interrupted
        };
        snapshot.error = Some(CaptureError {
            operation: "network attribution".into(),
            windows_error: None,
            // Keep the status stable while event counts fluctuate; default logs
            // record availability transitions instead of one error per sample.
            message: if snapshot.effective_interfaces.is_empty() {
                "No connected selected network interface is available"
            } else if partial {
                "Some multicast receives have no provable ingress interface; rankings contain only attributed traffic, complete rates unavailable"
            } else {
                "Some socket flows have unknown or ambiguous interface attribution; interval incomplete"
            }.into(),
        });
    }
    snapshot
}
