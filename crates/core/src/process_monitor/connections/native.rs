//! Owned read-only process handles pin lifecycle observations across four system tables.
#![allow(
    unsafe_code,
    reason = "bounded IP Helper output buffers and owned read-only process handles"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::{
    ConnectionRow, ConnectionSnapshot, MAX_CONNECTION_BYTES, MAX_CONNECTION_PROCESSES,
    MAX_CONNECTION_ROWS, ProcessConnections,
};
use crate::process_monitor::{CaptureError, ProcessIdentity, Protocol};
use std::{
    collections::BTreeMap,
    io,
    mem::{offset_of, size_of},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE, WAIT_TIMEOUT},
        NetworkManagement::IpHelper::{
            GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID,
            MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
            MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID, MIB_UDPROW_OWNER_PID,
            MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
        },
        Networking::WinSock::{AF_INET, AF_INET6},
        System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
    core::PWSTR,
};

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this wrapper uniquely owns its valid process/snapshot handle.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn error(operation: &str, value: &io::Error) -> CaptureError {
    CaptureError {
        operation: operation.into(),
        windows_error: value.raw_os_error(),
        message: value.to_string(),
    }
}
#[allow(clippy::needless_pass_by_value, reason = "Result::map_err adapter")]
fn win(value: windows::core::Error) -> io::Error {
    io::Error::from_raw_os_error(value.code().0 & 0xffff)
}
fn birth(handle: &Handle) -> io::Result<u64> {
    let mut created = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: live query handle and initialized writable FILETIMEs live through the call.
    unsafe {
        GetProcessTimes(
            handle.0,
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .map_err(win)?;
    Ok(u64::from(created.dwLowDateTime) | u64::from(created.dwHighDateTime) << 32)
}
fn path(handle: &Handle) -> io::Result<String> {
    let mut buffer = vec![0_u16; 32768];
    let mut length = u32::try_from(buffer.len()).expect("bounded path buffer");
    // SAFETY: buffer capacity matches its input length; handle remains owned throughout.
    unsafe {
        QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        )
    }
    .map_err(win)?;
    let value =
        String::from_utf16(&buffer[..usize::try_from(length).expect("bounded native length")])
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if value.len() > 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "process path exceeds 1024-byte snapshot limit",
        ));
    }
    Ok(value)
}
type Pinned = Vec<(ProcessConnections, Option<Handle>)>;
fn processes(identities: &[ProcessIdentity]) -> Pinned {
    identities
        .iter()
        .take(MAX_CONNECTION_PROCESSES)
        .map(|identity| {
            let mut process = ProcessConnections {
                identity: identity.clone(),
                path: None,
                path_error: None,
                rows: Vec::new(),
                rows_complete: true,
            };
            let result = (|| {
                let expected = identity
                    .started_at_100ns
                    .ok_or_else(|| io::Error::other("process creation identity is unavailable"))?;
                // SAFETY: read-only query/synchronize rights; owned handle pins this object while tables are read.
                let handle = Handle(
                    unsafe {
                        OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                            false,
                            identity.pid,
                        )
                    }
                    .map_err(win)?,
                );
                if birth(&handle)? != expected {
                    return Err(io::Error::other(
                        "PID lifetime changed before connection query",
                    ));
                }
                Ok(handle)
            })();
            let handle = match result {
                Ok(handle) => Some(handle),
                Err(value) => {
                    process.identity.started_at_100ns = None;
                    process.path_error =
                        Some(error("OpenProcess/GetProcessTimes identity", &value));
                    None
                }
            };
            (process, handle)
        })
        .collect()
}

/// Only called with the four integer-only IP Helper row types below. The private adapter
/// validates buffer/count/offset before copying rows; no native references escape the buffer.
fn table<T: Copy>(
    protocol: Protocol,
    family: u32,
    offset: usize,
    convert: fn(T) -> (u32, ConnectionRow),
) -> io::Result<(Vec<(u32, ConnectionRow)>, bool)> {
    let mut required = 0_u32;
    for _ in 0..4 {
        if required > 4 * 1024 * 1024 {
            return Err(io::Error::other("connection table exceeds 4 MiB limit"));
        }
        let mut buffer = vec![
            0_u64;
            usize::try_from(required)
                .expect("bounded bytes")
                .div_ceil(8)
        ];
        let pointer = (!buffer.is_empty()).then(|| buffer.as_mut_ptr().cast());
        // SAFETY: aligned, initialized owned storage has at least required bytes; size pointer is writable.
        let result = unsafe {
            match protocol {
                Protocol::Tcp => GetExtendedTcpTable(
                    pointer,
                    &raw mut required,
                    false,
                    family,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                ),
                Protocol::Udp => GetExtendedUdpTable(
                    pointer,
                    &raw mut required,
                    false,
                    family,
                    UDP_TABLE_OWNER_PID,
                    0,
                ),
            }
        };
        if result == ERROR_INSUFFICIENT_BUFFER.0 {
            continue;
        }
        if result != 0 {
            return Err(io::Error::from_raw_os_error(
                i32::try_from(result).unwrap_or(1),
            ));
        }
        let bytes = usize::try_from(required).expect("bounded bytes");
        if bytes < offset || bytes > buffer.len() * 8 {
            return Err(io::Error::other("invalid native connection table size"));
        }
        // SAFETY: successful table has at least its validated count header; unaligned copy has no borrowed lifetime.
        let count = unsafe { buffer.as_ptr().cast::<u32>().read_unaligned() } as usize;
        let end = count
            .checked_mul(size_of::<T>())
            .and_then(|length| offset.checked_add(length));
        if end.is_none_or(|end| end > bytes) {
            return Err(io::Error::other("invalid native connection row count"));
        }
        let rows = (0..count.min(MAX_CONNECTION_ROWS))
            .map(|index| {
                // SAFETY: integer-only T has valid initialized bytes in the successful native table;
                // bounds include the complete row and read_unaligned avoids alignment assumptions.
                convert(unsafe {
                    buffer
                        .as_ptr()
                        .cast::<u8>()
                        .add(offset + index * size_of::<T>())
                        .cast::<T>()
                        .read_unaligned()
                })
            })
            .collect();
        return Ok((rows, count > MAX_CONNECTION_ROWS));
    }
    Err(io::Error::other(
        "connection table changed size repeatedly; retry next sample",
    ))
}
fn port(value: u32) -> u16 {
    u16::from_be(u16::try_from(value & 0xffff).expect("masked port"))
}
fn v4(value: u32, number: u32) -> SocketAddr {
    (Ipv4Addr::from(value.to_ne_bytes()), port(number)).into()
}
// Both OWNER_PID row APIs supply scope IDs in network byte order.
fn v6(value: [u8; 16], network_scope: u32, number: u32) -> SocketAddr {
    SocketAddr::V6(SocketAddrV6::new(
        Ipv6Addr::from(value),
        port(number),
        0,
        u32::from_be(network_scope),
    ))
}
fn tcp4(row: MIB_TCPROW_OWNER_PID) -> (u32, ConnectionRow) {
    (
        row.dwOwningPid,
        ConnectionRow {
            protocol: Protocol::Tcp,
            local: v4(row.dwLocalAddr, row.dwLocalPort),
            remote: Some(v4(row.dwRemoteAddr, row.dwRemotePort)),
            tcp_state: Some(row.dwState),
        },
    )
}
fn tcp6(row: MIB_TCP6ROW_OWNER_PID) -> (u32, ConnectionRow) {
    (
        row.dwOwningPid,
        ConnectionRow {
            protocol: Protocol::Tcp,
            local: v6(row.ucLocalAddr, row.dwLocalScopeId, row.dwLocalPort),
            remote: Some(v6(row.ucRemoteAddr, row.dwRemoteScopeId, row.dwRemotePort)),
            tcp_state: Some(row.dwState),
        },
    )
}
fn udp4(row: MIB_UDPROW_OWNER_PID) -> (u32, ConnectionRow) {
    (
        row.dwOwningPid,
        ConnectionRow {
            protocol: Protocol::Udp,
            local: v4(row.dwLocalAddr, row.dwLocalPort),
            remote: None,
            tcp_state: None,
        },
    )
}
fn udp6(row: MIB_UDP6ROW_OWNER_PID) -> (u32, ConnectionRow) {
    (
        row.dwOwningPid,
        ConnectionRow {
            protocol: Protocol::Udp,
            local: v6(row.ucLocalAddr, row.dwLocalScopeId, row.dwLocalPort),
            remote: None,
            tcp_state: None,
        },
    )
}

pub(super) fn query(
    session_id: u64,
    sequence: u64,
    sampled_at_unix_ms: u64,
    identities: &[ProcessIdentity],
) -> ConnectionSnapshot {
    let mut snapshot = ConnectionSnapshot {
        session_id,
        sequence,
        sampled_at_unix_ms,
        processes: Vec::new(),
        errors: Vec::new(),
        truncated: identities.len() > MAX_CONNECTION_PROCESSES,
    };
    let pinned = processes(identities);
    let tables = [
        (
            "GetExtendedTcpTable/IPv4",
            table(
                Protocol::Tcp,
                u32::from(AF_INET.0),
                offset_of!(MIB_TCPTABLE_OWNER_PID, table),
                tcp4,
            ),
        ),
        (
            "GetExtendedTcpTable/IPv6",
            table(
                Protocol::Tcp,
                u32::from(AF_INET6.0),
                offset_of!(MIB_TCP6TABLE_OWNER_PID, table),
                tcp6,
            ),
        ),
        (
            "GetExtendedUdpTable/IPv4",
            table(
                Protocol::Udp,
                u32::from(AF_INET.0),
                offset_of!(MIB_UDPTABLE_OWNER_PID, table),
                udp4,
            ),
        ),
        (
            "GetExtendedUdpTable/IPv6",
            table(
                Protocol::Udp,
                u32::from(AF_INET6.0),
                offset_of!(MIB_UDP6TABLE_OWNER_PID, table),
                udp6,
            ),
        ),
    ];
    let mut rows: BTreeMap<u32, Vec<ConnectionRow>> = BTreeMap::new();
    let mut count = 0;
    for (operation, result) in tables {
        match result {
            Ok((table, truncated)) => {
                snapshot.truncated |= truncated;
                for (pid, row) in table {
                    if count == MAX_CONNECTION_ROWS {
                        snapshot.truncated = true;
                        break;
                    }
                    rows.entry(pid).or_default().push(row);
                    count += 1;
                }
            }
            Err(value) => snapshot.errors.push(error(operation, &value)),
        }
    }
    for (mut process, handle) in pinned {
        process.rows_complete = !snapshot.truncated && snapshot.errors.is_empty();
        if let Some(handle) = handle {
            // SAFETY: owned synchronize handle and zero timeout never wait for a process.
            let alive = unsafe { WaitForSingleObject(handle.0, 0) } == WAIT_TIMEOUT;
            if alive && birth(&handle).ok() == process.identity.started_at_100ns {
                match path(&handle) {
                    Ok(value) => process.path = Some(value),
                    Err(value) => {
                        process.path_error = Some(error("QueryFullProcessImageNameW", &value));
                    }
                }
                process.rows = rows.remove(&process.identity.pid).unwrap_or_default();
            } else {
                process.identity.started_at_100ns = None;
                process.path_error = Some(error(
                    "process lifetime check",
                    &io::Error::other(
                        "process exited or identity could not be verified across system table query",
                    ),
                ));
            }
        }
        snapshot.processes.push(process);
    }
    snapshot.limit_bytes(MAX_CONNECTION_BYTES);
    snapshot
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_ipv6_owner_pid_rows_decode_network_order_scopes_for_connection_details() {
        let local = "fe80::1".parse::<Ipv6Addr>().unwrap().octets();
        let remote = "fe80::2".parse::<Ipv6Addr>().unwrap().octets();
        let (_, tcp) = tcp6(MIB_TCP6ROW_OWNER_PID {
            ucLocalAddr: local,
            dwLocalScopeId: 7_u32.to_be(),
            dwLocalPort: u32::from(40000_u16.to_be()),
            ucRemoteAddr: remote,
            dwRemoteScopeId: 7_u32.to_be(),
            dwRemotePort: u32::from(443_u16.to_be()),
            dwState: 5,
            dwOwningPid: 42,
        });
        let (_, udp) = udp6(MIB_UDP6ROW_OWNER_PID {
            ucLocalAddr: local,
            dwLocalScopeId: 7_u32.to_be(),
            dwLocalPort: u32::from(5353_u16.to_be()),
            dwOwningPid: 42,
        });
        assert_eq!(tcp.local.to_string(), "[fe80::1%7]:40000");
        assert_eq!(tcp.remote.unwrap().to_string(), "[fe80::2%7]:443");
        assert_eq!(udp.local.to_string(), "[fe80::1%7]:5353");
        assert!(udp.remote.is_none());
    }
}
