//! IP Helper v0 marshalling, bounded owner-module tables and pinned process lifetimes.
#![allow(unsafe_code, reason = "owned native TCP table and EStats buffers")]
#![deny(unsafe_op_in_unsafe_fn)]
use super::{
    TcpCounters,
    backend::{TcpApi, TcpConnection},
};
use crate::{
    process_monitor::{
        CaptureError, MAX_PROCESSES, ProcessIdentity, connections::MAX_CONNECTION_ROWS,
    },
    service::win,
};
use std::{
    collections::BTreeMap,
    io,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6},
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetPerTcp6ConnectionEStats, GetPerTcpConnectionEStats, MIB_TCP_STATE,
    MIB_TCP6ROW, MIB_TCP6ROW_OWNER_MODULE, MIB_TCP6TABLE_OWNER_MODULE, MIB_TCPROW_LH,
    MIB_TCPROW_LH_0, MIB_TCPROW_OWNER_MODULE, MIB_TCPTABLE_OWNER_MODULE,
    SetPerTcp6ConnectionEStats, SetPerTcpConnectionEStats, TCP_ESTATS_DATA_ROD_v0,
    TCP_ESTATS_DATA_RW_v0, TCP_TABLE_OWNER_MODULE_ALL, TcpConnectionEstatsData,
};
use windows::Win32::{
    Foundation::{FILETIME, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Networking::WinSock::{AF_INET, AF_INET6},
    System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
    },
};

use windows_core::Owned;

const MAX_TABLE_ROWS: usize = 16_384;
const MAX_TABLE_BYTES: u32 = 4 * 1024 * 1024;
fn native_error(operation: &str, code: u32) -> CaptureError {
    CaptureError {
        operation: operation.into(),
        windows_error: i32::try_from(code).ok(),
        message: format!(
            "Windows status {code}: {}",
            io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(1))
        ),
    }
}
fn windows_error(operation: &str, error: windows_result::Error) -> CaptureError {
    let error = win(error);
    CaptureError {
        operation: operation.into(),
        windows_error: error.raw_os_error(),
        message: error.to_string(),
    }
}
fn decode_counters(
    operation: &str,
    code: u32,
    rw: &[u8],
    rod: &[u64],
) -> Result<TcpCounters, CaptureError> {
    if code != 0 {
        return Err(native_error(operation, code));
    }
    if rw.len() != size_of::<TCP_ESTATS_DATA_RW_v0>() {
        return Err(invalid_table());
    }
    let enabled = rw[0] != 0;
    if !enabled {
        return Ok(TcpCounters {
            enabled: false,
            newly_enabled: false,
            outgoing: 0,
            incoming: 0,
        });
    }
    if rod.len().saturating_mul(8) < size_of::<TCP_ESTATS_DATA_ROD_v0>() {
        return Err(invalid_table());
    }
    // SAFETY: successful Get plus RW=true defines this exact integer-only v0 output, in aligned owned storage.
    let value = unsafe { rod.as_ptr().cast::<TCP_ESTATS_DATA_ROD_v0>().read() };
    Ok(TcpCounters {
        enabled: true,
        newly_enabled: false,
        outgoing: value.DataBytesOut,
        incoming: value.DataBytesIn,
    })
}

#[derive(Default)]
pub(super) struct SystemApi {
    processes: BTreeMap<u32, ProcessLease>,
}
struct ProcessLease {
    handle: Owned<HANDLE>,
    identity: ProcessIdentity,
}
enum NativeRow {
    V4(MIB_TCPROW_LH),
    V6(MIB_TCP6ROW),
}
fn native_row(row: &TcpConnection) -> Result<NativeRow, CaptureError> {
    match (row.local, row.remote) {
        (SocketAddr::V4(local), SocketAddr::V4(remote)) => Ok(NativeRow::V4(MIB_TCPROW_LH {
            Anonymous: MIB_TCPROW_LH_0 { dwState: 5 },
            dwLocalAddr: u32::from_ne_bytes(local.ip().octets()),
            dwLocalPort: u32::from(local.port().to_be()),
            dwRemoteAddr: u32::from_ne_bytes(remote.ip().octets()),
            dwRemotePort: u32::from(remote.port().to_be()),
        })),
        (SocketAddr::V6(local), SocketAddr::V6(remote)) => {
            let mut value = MIB_TCP6ROW {
                State: MIB_TCP_STATE(5),
                ..MIB_TCP6ROW::default()
            };
            value.LocalAddr.u.Byte = local.ip().octets();
            value.RemoteAddr.u.Byte = remote.ip().octets();
            value.dwLocalScopeId = local.scope_id().to_be();
            value.dwRemoteScopeId = remote.scope_id().to_be();
            value.dwLocalPort = u32::from(local.port().to_be());
            value.dwRemotePort = u32::from(remote.port().to_be());
            Ok(NativeRow::V6(value))
        }
        _ => Err(CaptureError {
            operation: "TCP address families".into(),
            windows_error: None,
            message: "local/remote native address families do not match".into(),
        }),
    }
}
impl TcpApi for SystemApi {
    fn rows(&mut self) -> Result<Vec<TcpConnection>, CaptureError> {
        let (storage4, bytes4) = table(u32::from(AF_INET.0))?;
        let (storage6, bytes6) = table(u32::from(AF_INET6.0))?;
        let mut rows = decode4(&storage4, bytes4)?;
        rows.extend(decode6(&storage6, bytes6)?);
        if rows.len() > MAX_CONNECTION_ROWS {
            return Err(invalid_table());
        }
        Ok(rows)
    }
    fn identity(&mut self, pid: u32) -> Result<ProcessIdentity, CaptureError> {
        if !self.processes.contains_key(&pid) {
            if self.processes.len() >= MAX_PROCESSES {
                return Err(invalid_table());
            }
            self.processes.insert(pid, ProcessLease::open(pid)?);
        }
        Ok(self.processes[&pid].identity.clone())
    }
    fn alive(&mut self, identity: &ProcessIdentity) -> Result<bool, CaptureError> {
        let Some(lease) = self.processes.get(&identity.pid) else {
            return Ok(false);
        };
        if lease.identity.started_at_100ns != identity.started_at_100ns {
            return Ok(false);
        }
        // SAFETY: this poll owns the process handle with SYNCHRONIZE rights through all counter reads.
        match unsafe { WaitForSingleObject(*lease.handle, 0) } {
            WAIT_TIMEOUT => Ok(true),
            WAIT_OBJECT_0 => Ok(false),
            _ => Err(windows_error(
                "TCP process wait",
                windows_result::Error::from_thread(),
            )),
        }
    }
    fn read(&mut self, connection: &TcpConnection) -> Result<TcpCounters, CaptureError> {
        let mut rw = [0_u8; size_of::<TCP_ESTATS_DATA_RW_v0>()];
        let mut rod = [0_u64; size_of::<TCP_ESTATS_DATA_ROD_v0>().div_ceil(8)];
        // SAFETY: u64 storage is aligned, fully initialized, and covers exactly this integer-only v0 output.
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(
                rod.as_mut_ptr().cast::<u8>(),
                size_of::<TCP_ESTATS_DATA_ROD_v0>(),
            )
        };
        let row = native_row(connection)?;
        let (operation, code) = match &row {
            NativeRow::V4(row) => {
                // SAFETY: live typed tuple and exact initialized v0 buffers; all versions are 0, no ROS exists for Data.
                ("GetPerTcpConnectionEStats", unsafe {
                    GetPerTcpConnectionEStats(
                        row,
                        TcpConnectionEstatsData,
                        Some(&mut rw),
                        0,
                        None,
                        0,
                        Some(bytes),
                        0,
                    )
                })
            }
            NativeRow::V6(row) => {
                // SAFETY: same v0 buffer contract, using the native IPv6 tuple/scope API.
                ("GetPerTcp6ConnectionEStats", unsafe {
                    GetPerTcp6ConnectionEStats(
                        row,
                        TcpConnectionEstatsData,
                        Some(&mut rw),
                        0,
                        None,
                        0,
                        Some(bytes),
                        0,
                    )
                })
            }
        };
        decode_counters(operation, code, &rw, &rod)
    }
    fn enable(&mut self, connection: &TcpConnection) -> Result<(), CaptureError> {
        let rw = [1_u8; size_of::<TCP_ESTATS_DATA_RW_v0>()];
        let row = native_row(connection)?;
        let (operation, code) = match &row {
            NativeRow::V4(row) => {
                // SAFETY: exact initialized v0 EnableCollection=true byte, version/offset 0; never disables a shared counter.
                ("SetPerTcpConnectionEStats", unsafe {
                    SetPerTcpConnectionEStats(row, TcpConnectionEstatsData, &rw, 0, 0)
                })
            }
            NativeRow::V6(row) => {
                // SAFETY: same enable-only v0 contract for the IPv6 tuple.
                ("SetPerTcp6ConnectionEStats", unsafe {
                    SetPerTcp6ConnectionEStats(row, TcpConnectionEstatsData, &rw, 0, 0)
                })
            }
        };
        if code == 0 {
            Ok(())
        } else {
            Err(native_error(operation, code))
        }
    }
}
fn table(family: u32) -> Result<(Vec<u64>, usize), CaptureError> {
    let mut size = 0;
    for _ in 0..4 {
        if size > MAX_TABLE_BYTES {
            return Err(invalid_table());
        }
        let mut storage = vec![0_u64; usize::try_from(size).unwrap_or(0).div_ceil(8)];
        let pointer = if storage.is_empty() {
            None
        } else {
            Some(storage.as_mut_ptr().cast())
        };
        // SAFETY: output is aligned owned storage matching declared byte length; class and family choose only owner-module rows.
        let code = unsafe {
            GetExtendedTcpTable(
                pointer,
                &raw mut size,
                true,
                family,
                TCP_TABLE_OWNER_MODULE_ALL,
                0,
            )
        };
        if code == 122 {
            continue;
        }
        if code != 0 {
            return Err(native_error("GetExtendedTcpTable OWNER_MODULE", code));
        }
        return Ok((storage, usize::try_from(size).map_err(|_| invalid_table())?));
    }
    Err(CaptureError {
        operation: "GetExtendedTcpTable OWNER_MODULE".into(),
        windows_error: Some(122),
        message: "table changed repeatedly while allocating a bounded buffer".into(),
    })
}
impl ProcessLease {
    fn open(pid: u32) -> Result<Self, CaptureError> {
        // SAFETY: opens only a query/synchronize process handle, retained until after this poll's liveness check.
        let handle = unsafe {
            Owned::new(
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                    false,
                    pid,
                )
                .map_err(|error| windows_error("TCP process open", error))?,
            )
        };
        let (mut created, mut exited, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: live owned process handle and initialized FILETIME outputs.
        unsafe {
            GetProcessTimes(
                *handle,
                &raw mut created,
                &raw mut exited,
                &raw mut kernel,
                &raw mut user,
            )
        }
        .map_err(|error| windows_error("TCP process lifetime", error))?;
        let birth = u64::from(created.dwLowDateTime) | (u64::from(created.dwHighDateTime) << 32);
        let mut name = format!("PID {pid}");
        let mut path = [0_u16; 1024];
        let mut count = 1024;
        // SAFETY: live query handle and owned writable path buffer with its UTF-16 capacity.
        if unsafe {
            QueryFullProcessImageNameW(
                *handle,
                PROCESS_NAME_WIN32,
                windows_strings::PWSTR(path.as_mut_ptr()),
                &raw mut count,
            )
        }
        .is_ok()
        {
            name = String::from_utf16_lossy(&path[..usize::try_from(count).unwrap_or(0)])
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or("")
                .chars()
                .take(256)
                .collect();
        }
        Ok(Self {
            handle,
            identity: ProcessIdentity {
                pid,
                started_at_100ns: (birth != 0).then_some(birth),
                name,
            },
        })
    }
}
fn invalid_table() -> CaptureError {
    CaptureError {
        operation: "TCP owner-module table".into(),
        windows_error: None,
        message: "invalid or over-budget native row count/length".into(),
    }
}
/// # Safety
/// T must be the table class's repr(C) row of integers/byte arrays; every bit pattern is valid.
unsafe fn read_rows<T: Copy>(
    storage: &[u64],
    bytes: usize,
    offset: usize,
) -> Result<Vec<T>, CaptureError> {
    if bytes < offset || bytes > storage.len().saturating_mul(8) || offset < size_of::<u32>() {
        return Err(invalid_table());
    }
    // SAFETY: the byte limit above includes the initialized native count header.
    let count = usize::try_from(unsafe { storage.as_ptr().cast::<u32>().read() })
        .map_err(|_| invalid_table())?;
    if count > MAX_TABLE_ROWS
        || count
            .checked_mul(size_of::<T>())
            .and_then(|rows| offset.checked_add(rows))
            .is_none_or(|end| end > bytes)
    {
        return Err(invalid_table());
    }
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        // SAFETY: checked count/length bounds cover this exact typed row; caller guarantees valid integer-only layout.
        rows.push(unsafe {
            storage
                .as_ptr()
                .cast::<u8>()
                .add(offset + index * size_of::<T>())
                .cast::<T>()
                .read_unaligned()
        });
    }
    Ok(rows)
}
fn port(value: u32) -> u16 {
    u16::from_be(u16::try_from(value & 0xffff).unwrap_or_default())
}
fn decode4(storage: &[u64], bytes: usize) -> Result<Vec<TcpConnection>, CaptureError> {
    // SAFETY: this concrete owner-module table class has integer-only repr(C) rows and its ABI offset.
    let rows = unsafe {
        read_rows::<MIB_TCPROW_OWNER_MODULE>(
            storage,
            bytes,
            std::mem::offset_of!(MIB_TCPTABLE_OWNER_MODULE, table),
        )
    }?;
    Ok(rows
        .into_iter()
        .filter(|row| row.dwState == 5)
        .map(|row| TcpConnection {
            pid: row.dwOwningPid,
            local: SocketAddr::from((
                Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes()),
                port(row.dwLocalPort),
            )),
            remote: SocketAddr::from((
                Ipv4Addr::from(row.dwRemoteAddr.to_ne_bytes()),
                port(row.dwRemotePort),
            )),
            created_at_100ns: row.liCreateTimestamp,
        })
        .collect())
}
fn decode6(storage: &[u64], bytes: usize) -> Result<Vec<TcpConnection>, CaptureError> {
    // SAFETY: this concrete owner-module table class has integer-only repr(C) rows and its ABI offset.
    let rows = unsafe {
        read_rows::<MIB_TCP6ROW_OWNER_MODULE>(
            storage,
            bytes,
            std::mem::offset_of!(MIB_TCP6TABLE_OWNER_MODULE, table),
        )
    }?;
    Ok(rows
        .into_iter()
        .filter(|row| row.dwState == 5)
        .map(|row| TcpConnection {
            pid: row.dwOwningPid,
            local: SocketAddr::V6(SocketAddrV6::new(
                Ipv6Addr::from(row.ucLocalAddr),
                port(row.dwLocalPort),
                0,
                u32::from_be(row.dwLocalScopeId),
            )),
            remote: SocketAddr::V6(SocketAddrV6::new(
                Ipv6Addr::from(row.ucRemoteAddr),
                port(row.dwRemotePort),
                0,
                u32::from_be(row.dwRemoteScopeId),
            )),
            created_at_100ns: row.liCreateTimestamp,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rw_false_and_native_failure_never_consume_undefined_rod_bytes() {
        let disabled = decode_counters("GetPerTcpConnectionEStats", 0, &[0], &[]).unwrap();
        assert!(!disabled.enabled);
        assert_eq!((disabled.outgoing, disabled.incoming), (0, 0));
        let error = decode_counters("GetPerTcp6ConnectionEStats", 5, &[], &[]).unwrap_err();
        assert_eq!(error.windows_error, Some(5));
        let mut words = vec![0_u64; size_of::<TCP_ESTATS_DATA_ROD_v0>().div_ceil(8)];
        words[0] = 9000; // Microsoft v0 DataBytesOut at offset 0.
        words[2] = 4000; // DataBytesIn at offset 16, after DataSegsOut.
        let valid = decode_counters("GetPerTcp6ConnectionEStats", 0, &[1], &words).unwrap();
        assert_eq!((valid.outgoing, valid.incoming), (9000, 4000));
    }
    #[test]
    fn owned_owner_module_bytes_preserve_both_families_ports_scopes_and_connection_generation() {
        let offset4 = std::mem::offset_of!(MIB_TCPTABLE_OWNER_MODULE, table);
        let bytes4 = offset4 + size_of::<MIB_TCPROW_OWNER_MODULE>();
        let mut storage4 = vec![0_u64; bytes4.div_ceil(8)];
        assert_eq!(offset4 % size_of::<u64>(), 0);
        // SAFETY: aligned, zero-initialized owned allocation has room for one exact native row.
        unsafe {
            storage4.as_mut_ptr().cast::<u32>().write(1);
            let row = storage4
                .as_mut_ptr()
                .add(offset4 / size_of::<u64>())
                .cast::<MIB_TCPROW_OWNER_MODULE>();
            (*row).dwState = 5;
            (*row).dwOwningPid = 42;
            (*row).dwLocalAddr = u32::from_ne_bytes([192, 0, 2, 1]);
            (*row).dwRemoteAddr = u32::from_ne_bytes([198, 51, 100, 2]);
            (*row).dwLocalPort = u32::from(40000_u16.to_be());
            (*row).dwRemotePort = u32::from(443_u16.to_be());
            (*row).liCreateTimestamp = 200;
        }
        let rows4 = decode4(&storage4, bytes4).unwrap();
        assert_eq!(rows4[0].local.to_string(), "192.0.2.1:40000");
        assert_eq!(rows4[0].remote.to_string(), "198.51.100.2:443");
        assert_eq!(rows4[0].created_at_100ns, 200);
        let offset6 = std::mem::offset_of!(MIB_TCP6TABLE_OWNER_MODULE, table);
        let bytes6 = offset6 + size_of::<MIB_TCP6ROW_OWNER_MODULE>();
        let mut storage6 = vec![0_u64; bytes6.div_ceil(8)];
        assert_eq!(offset6 % size_of::<u64>(), 0);
        // SAFETY: same owned native layout discipline, preserving padding initialization.
        unsafe {
            storage6.as_mut_ptr().cast::<u32>().write(1);
            let row = storage6
                .as_mut_ptr()
                .add(offset6 / size_of::<u64>())
                .cast::<MIB_TCP6ROW_OWNER_MODULE>();
            (*row).dwState = 5;
            (*row).dwOwningPid = 42;
            (*row).ucLocalAddr = "fe80::1".parse::<std::net::Ipv6Addr>().unwrap().octets();
            (*row).ucRemoteAddr = "fe80::2".parse::<std::net::Ipv6Addr>().unwrap().octets();
            (*row).dwLocalScopeId = 7_u32.to_be();
            (*row).dwRemoteScopeId = 7_u32.to_be();
            (*row).dwLocalPort = u32::from(40000_u16.to_be());
            (*row).dwRemotePort = u32::from(443_u16.to_be());
            (*row).liCreateTimestamp = 300;
        }
        let rows6 = decode6(&storage6, bytes6).unwrap();
        assert_eq!(rows6[0].local.to_string(), "[fe80::1%7]:40000");
        assert_eq!(rows6[0].remote.to_string(), "[fe80::2%7]:443");
        assert_eq!(rows6[0].created_at_100ns, 300);
        assert!(
            decode6(&storage6, 4).is_err(),
            "count cannot overrun returned initialized bytes"
        );
    }
}
