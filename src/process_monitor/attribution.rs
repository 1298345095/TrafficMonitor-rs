//! Address-based attribution: classic network ETW records contain no interface LUID.
#![allow(
    unsafe_code,
    reason = "read-only IP Helper address table copied into owned values"
)]
use super::{CaptureError, CaptureState, ProcessSnapshot, ProcessTraffic};
use crate::monitor::NetworkSelection;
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkInterface {
    pub id: u64,
    pub connected: bool,
    pub loopback: bool,
    /// Recognized TUN/TAP transport, not every virtual adapter.
    pub tunnel: bool,
    pub addresses: Vec<(IpAddr, u8)>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
    fn locate(&self, source: IpAddr, destination: IpAddr) -> Option<&NetworkInterface> {
        let mut exact = self.interfaces.iter().filter(|i| {
            i.connected
                && i.addresses
                    .iter()
                    .any(|(a, _)| *a == source || *a == destination)
        });
        let first = exact.next()?;
        if exact.next().is_some() {
            return None;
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
            return None;
        }
        Some(first)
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
#[must_use]
pub fn select_snapshot(
    mut snapshot: ProcessSnapshot,
    selection: NetworkSelection,
    topology: &NetworkTopology,
) -> ProcessSnapshot {
    snapshot.selection = selection;
    snapshot.effective_interfaces = topology.selected(selection);
    if matches!(snapshot.state, CaptureState::Idle | CaptureState::Failed) {
        return snapshot;
    }
    snapshot.flows.retain_mut(|flow| {
        let Some(interface) = topology.locate(flow.source.ip(), flow.destination.ip()) else {
            snapshot.unattributed_events = snapshot.unattributed_events.saturating_add(1);
            return false;
        };
        flow.interface_id = Some(interface.id);
        snapshot.effective_interfaces.contains(&interface.id)
    });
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
        snapshot.state = CaptureState::Interrupted;
        snapshot.error = Some(CaptureError {
            operation: "network attribution".into(),
            windows_error: None,
            // Keep the status stable while event counts fluctuate; default logs
            // record availability transitions instead of one error per sample.
            message: if snapshot.effective_interfaces.is_empty() {
                "No connected selected network interface is available"
            } else {
                "Some socket flows have unknown or ambiguous interface attribution; interval incomplete"
            }.into(),
        });
    }
    snapshot
}
