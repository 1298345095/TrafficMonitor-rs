#![allow(
    unsafe_code,
    reason = "owned IP Helper output copied before allocation release"
)]
use super::InterfaceDetails;
use crate::monitor::SamplingError;
use std::{mem::size_of, net::Ipv4Addr};
use windows::Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, ERROR_NOT_FOUND},
    NetworkManagement::{
        IpHelper::{
            GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
            GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, GetIfEntry2, IP_ADAPTER_ADDRESSES_LH,
            MIB_IF_ROW2,
        },
        Ndis::NET_LUID_LH,
    },
    Networking::WinSock::{AF_INET, SOCKADDR_IN, SOCKET_ADDRESS},
};

/// Read only interface information. No service, privilege adjustment or network request.
/// # Errors
/// Returns the IP Helper operation and its Win32 error code on failure.
pub fn query_interfaces(ids: &[u64]) -> Result<Vec<InterfaceDetails>, SamplingError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let adapters = adapters()?;
    let mut output = Vec::new();
    for &id in ids {
        let mut row = MIB_IF_ROW2 {
            InterfaceLuid: NET_LUID_LH { Value: id },
            ..Default::default()
        };
        // SAFETY: the initialized row identifies an interface by LUID and is writable for this call.
        let result = unsafe { GetIfEntry2(&raw mut row) };
        if result == ERROR_NOT_FOUND {
            continue;
        }
        result.ok().map_err(|e| SamplingError {
            message: format!("GetIfEntry2({id}): {e}"),
            windows_error: Some(e.code().0),
        })?;
        let (ipv4, gateways) = addresses(&adapters, id);
        let physical_address = row.PhysicalAddress[..usize::try_from(row.PhysicalAddressLength)
            .unwrap_or(0)
            .min(row.PhysicalAddress.len())]
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join("-");
        output.push(InterfaceDetails {
            id,
            interface_name: format!("{:?}", row.InterfaceGuid),
            description: utf16(&row.Description),
            interface_type: row.Type,
            transmit_bps: row.TransmitLinkSpeed,
            receive_bps: row.ReceiveLinkSpeed,
            physical_address,
            status: status_text(row.OperStatus.0).into(),
            ipv4,
            gateways,
        });
    }
    Ok(output)
}

fn adapters() -> Result<Vec<IP_ADAPTER_ADDRESSES_LH>, SamplingError> {
    // Struct elements provide the alignment required by IP_ADAPTER_ADDRESSES and its linked data.
    // The buffer stays at its final address from the call until all linked values are copied.
    let mut bytes = 15_000_u32;
    for _ in 0..3 {
        let count = usize::try_from(bytes)
            .unwrap_or(0)
            .div_ceil(size_of::<IP_ADAPTER_ADDRESSES_LH>());
        let mut buffer = vec![IP_ADAPTER_ADDRESSES_LH::default(); count.max(1)];
        bytes = u32::try_from(buffer.len() * size_of::<IP_ADAPTER_ADDRESSES_LH>())
            .expect("bounded Windows buffer fits DWORD");
        // SAFETY: buffer is aligned writable storage of the advertised byte size; no reserved data.
        let result = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET.0),
                GAA_FLAG_INCLUDE_GATEWAYS
                    | GAA_FLAG_SKIP_ANYCAST
                    | GAA_FLAG_SKIP_MULTICAST
                    | GAA_FLAG_SKIP_DNS_SERVER,
                None,
                Some(buffer.as_mut_ptr()),
                &raw mut bytes,
            )
        };
        if result == 0 {
            return Ok(buffer);
        }
        if result == ERROR_NO_DATA.0 {
            return Ok(Vec::new());
        }
        if result != ERROR_BUFFER_OVERFLOW.0 || bytes > 16 * 1024 * 1024 {
            return Err(win32_error("GetAdaptersAddresses", result));
        }
    }
    Err(win32_error(
        "GetAdaptersAddresses: interface list kept changing",
        ERROR_BUFFER_OVERFLOW.0,
    ))
}

fn addresses(buffer: &[IP_ADAPTER_ADDRESSES_LH], id: u64) -> (Vec<(Ipv4Addr, u8)>, Vec<Ipv4Addr>) {
    let mut ipv4 = Vec::new();
    let mut gateways = Vec::new();
    let mut pointer = buffer.first().map_or(std::ptr::null(), std::ptr::from_ref);
    while !pointer.is_null() {
        // SAFETY: successful GetAdaptersAddresses initializes all nodes and links in this live buffer.
        let adapter = unsafe { &*pointer };
        // SAFETY: Luid is initialized as the integer-valued NET_LUID union by Windows.
        if unsafe { adapter.Luid.Value } == id {
            let mut address = adapter.FirstUnicastAddress;
            while !address.is_null() {
                // SAFETY: unicast links share the buffer's lifetime and are initialized by Windows.
                let entry = unsafe { &*address };
                if let Some(ip) = ipv4_address(entry.Address) {
                    ipv4.push((ip, entry.OnLinkPrefixLength));
                }
                address = entry.Next;
            }
            let mut gateway = adapter.FirstGatewayAddress;
            while !gateway.is_null() {
                // SAFETY: gateway links are initialized nodes in the same owned buffer.
                let entry = unsafe { &*gateway };
                if let Some(ip) = ipv4_address(entry.Address) {
                    gateways.push(ip);
                }
                gateway = entry.Next;
            }
            break;
        }
        pointer = adapter.Next;
    }
    (ipv4, gateways)
}

fn ipv4_address(address: SOCKET_ADDRESS) -> Option<Ipv4Addr> {
    if address.lpSockaddr.is_null()
        || usize::try_from(address.iSockaddrLength).ok()? < size_of::<SOCKADDR_IN>()
    {
        return None;
    }
    // SAFETY: Windows initialized an address of the checked minimum length; family is checked before its union.
    let address = unsafe { address.lpSockaddr.cast::<SOCKADDR_IN>().read_unaligned() };
    if address.sin_family != AF_INET {
        return None;
    }
    // SAFETY: AF_INET identifies the initialized S_addr IPv4 union value, stored in network byte order.
    Some(Ipv4Addr::from(
        unsafe { address.sin_addr.S_un.S_addr }.to_ne_bytes(),
    ))
}

fn utf16(text: &[u16]) -> String {
    String::from_utf16_lossy(&text[..text.iter().position(|c| *c == 0).unwrap_or(text.len())])
}
fn status_text(status: i32) -> &'static str {
    crate::localization::text(match status {
        1 => "ui.connected_running",
        2 => "ui.disconnected",
        3 => "ui.testing",
        4 => "ui.unknown",
        5 => "ui.dormant",
        6 => "ui.interface_absent",
        7 => "ui.lower_layer_connection_down",
        _ => "ui.unknown_interface_state",
    })
}
fn win32_error(operation: &str, code: u32) -> SamplingError {
    SamplingError {
        message: format!("{operation}: Windows 错误 {code}"),
        windows_error: i32::try_from(code).ok(),
    }
}
