//! Owned IPv4 UDP owner-module table and raw socket adapter; no native path runs in unit fixtures.
#![allow(
    unsafe_code,
    reason = "owned Winsock buffers and UDP owner-module rows"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::{
    ownership::{self, BoundEndpoint, Observation, ObserverDomain},
    packet,
    worker::{InputBatch, RawInput},
};
use crate::{
    process_monitor::{CaptureError, MAX_PROCESSES, ProcessIdentity},
    service::win,
};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::{
    collections::BTreeMap,
    io,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedUdpTable, MIB_UDPROW_OWNER_MODULE, MIB_UDPTABLE_OWNER_MODULE, UDP_TABLE_OWNER_MODULE,
};
use windows::Win32::{
    Foundation::{FILETIME, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Networking::WinSock::{
        AF_INET, FIONBIO, IN_ADDR, IN_ADDR_0, IPPROTO_IP, POLLERR, POLLHUP, POLLNVAL, POLLRDNORM,
        RCVALL_ON, SEND_RECV_FLAGS, SIO_RCVALL, SOCK_RAW, SOCKADDR, SOCKADDR_IN, SOCKET,
        WSA_FLAG_NO_HANDLE_INHERIT, WSACleanup, WSADATA, WSAEWOULDBLOCK, WSAGetLastError, WSAIoctl,
        WSAPOLLFD, WSAPoll, WSASocketW, WSAStartup, bind, closesocket, ioctlsocket, recv,
    },
    System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
    },
};

use windows_core::Owned;

const MAX_TABLE_BYTES: u32 = 4 * 1024 * 1024;
const MAX_READS_PER_POLL: usize = 256;
fn error(operation: &str, code: i32) -> CaptureError {
    CaptureError {
        operation: operation.into(),
        windows_error: Some(code),
        message: io::Error::from_raw_os_error(code).to_string(),
    }
}
fn last_wsa(operation: &str) -> CaptureError {
    // SAFETY: thread-local error is read immediately after the failing Winsock operation.
    error(operation, unsafe { WSAGetLastError() }.0)
}
pub(super) fn filetime_now() -> u64 {
    filetime_at(SystemTime::now())
}
fn filetime_at(time: SystemTime) -> u64 {
    use windows_time::DateTime;
    DateTime::try_from(time.max(UNIX_EPOCH))
        .ok()
        .and_then(|date| u64::try_from(date.ticks()).ok())
        .unwrap_or(u64::MAX)
}

struct Winsock;
impl Winsock {
    fn start() -> Result<Self, CaptureError> {
        let mut data = WSADATA::default();
        // SAFETY: owned initialized negotiation buffer lives through synchronous Winsock startup.
        let result = unsafe { WSAStartup(0x0202, &raw mut data) };
        if result != 0 {
            return Err(error("WSAStartup/UDP raw", result));
        }
        let owner = Self;
        if data.wVersion != 0x0202 {
            return Err(CaptureError {
                operation: "WSAStartup/UDP raw version".into(),
                windows_error: None,
                message: format!(
                    "provider negotiated version {:#x}, expected 2.2",
                    data.wVersion
                ),
            });
        }
        Ok(owner)
    }
}
impl Drop for Winsock {
    fn drop(&mut self) {
        // SAFETY: paired exactly once with this owner's successful startup, after owned sockets close.
        let _ = unsafe { WSACleanup() };
    }
}
struct RawSocket {
    socket: SOCKET,
    interface_id: u64,
}
impl RawSocket {
    fn open(domain: &ObserverDomain) -> Result<Self, CaptureError> {
        let ip = domain
            .addresses
            .first()
            .filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
            .ok_or_else(table_error)?;
        // SAFETY: exact SIO_RCVALL IPv4 socket triple; no inherited handle, callbacks or asynchronous buffers.
        let socket = unsafe {
            WSASocketW(
                i32::from(AF_INET.0),
                SOCK_RAW.0,
                IPPROTO_IP.0,
                None,
                0,
                WSA_FLAG_NO_HANDLE_INHERIT,
            )
        }
        .map_err(|_| last_wsa("WSASocketW/IPv4 raw"))?;
        let owner = Self {
            socket,
            interface_id: domain.id,
        };
        let address = SOCKADDR_IN {
            sin_family: AF_INET,
            sin_port: 0,
            sin_addr: IN_ADDR {
                S_un: IN_ADDR_0 {
                    S_addr: u32::from_ne_bytes(ip.octets()),
                },
            },
            sin_zero: [0; 8],
        };
        // SAFETY: explicit local IPv4 address, initialized exact native sockaddr length and live socket.
        if unsafe {
            bind(
                socket,
                (&raw const address).cast::<SOCKADDR>(),
                i32::try_from(size_of::<SOCKADDR_IN>()).unwrap_or(0),
            )
        } != 0
        {
            return Err(last_wsa("bind/IPv4 raw"));
        }
        let mode = RCVALL_ON.0;
        let mut returned = 0;
        // SAFETY: synchronous interface-bound IOCTL copies the exact owned RCVALL_VALUE; no pending overlapped storage.
        if unsafe {
            WSAIoctl(
                socket,
                SIO_RCVALL,
                Some((&raw const mode).cast()),
                u32::try_from(size_of_val(&mode)).unwrap_or(0),
                None,
                0,
                &raw mut returned,
                None,
                None,
            )
        } != 0
        {
            return Err(last_wsa("WSAIoctl/SIO_RCVALL_ON IPv4"));
        }
        let mut nonblocking = 1;
        // SAFETY: owned socket and initialized writable u32 mode live through this synchronous call.
        if unsafe { ioctlsocket(socket, FIONBIO, &raw mut nonblocking) } != 0 {
            return Err(last_wsa("ioctlsocket/FIONBIO IPv4 raw"));
        }
        Ok(owner)
    }
}
impl Drop for RawSocket {
    fn drop(&mut self) {
        // SAFETY: this non-Clone owner is the only closer, after its worker has finished all reads.
        let _ = unsafe { closesocket(self.socket) };
    }
}
pub(super) struct NativeInput {
    sockets: Vec<RawSocket>,
    buffer: Vec<u8>,
    domains: Vec<ObserverDomain>,
    before: Vec<BoundEndpoint>,
    // Fields drop in declaration order: every socket closes before its paired Winsock cleanup.
    _winsock: Winsock,
}
impl NativeInput {
    fn receive(&mut self, index: usize) -> Result<Option<InputBatch>, CaptureError> {
        let socket = &self.sockets[index];
        // SAFETY: live nonblocking raw socket and owned writable buffer; only received scalar UDP metadata escapes.
        let count = unsafe { recv(socket.socket, &mut self.buffer, SEND_RECV_FLAGS(0)) };
        if count < 0 {
            let failure = last_wsa("recv/IPv4 raw");
            if failure.windows_error == Some(WSAEWOULDBLOCK.0) {
                return Ok(None);
            }
            return Err(failure);
        }
        if count == 0 {
            return Err(CaptureError {
                operation: "recv/IPv4 raw".into(),
                windows_error: None,
                message: "raw input ended without an IPv4 header".into(),
            });
        }
        let length = usize::try_from(count).map_err(|_| table_error())?;
        let bytes = self.buffer.get(..length).ok_or_else(table_error)?;
        let mut batch = InputBatch::default();
        match packet::decode(bytes) {
            Ok(Some(packet)) => batch.observations.push(Observation {
                packet,
                interface_id: socket.interface_id,
                received_filetime_100ns: filetime_now(),
                inferred: None,
            }),
            Ok(None) => {}
            Err(reason) => {
                batch.error = Some(CaptureError {
                    operation: "IPv4 UDP raw decode".into(),
                    windows_error: None,
                    message: format!("incomplete supported-scope observation: {reason:?}"),
                });
            }
        }
        Ok(Some(batch))
    }
    pub(super) fn start(domains: &[ObserverDomain]) -> Result<Self, CaptureError> {
        if domains.is_empty() || domains.len() > 8 {
            return Err(CaptureError { operation: "UDP observer interfaces".into(), windows_error: None, message: "IPv4 raw capture requires one to eight non-loopback interface domains; no partial interface coverage was started".into() });
        }
        let winsock = Winsock::start()?;
        let before = bindings()?;
        let sockets = domains
            .iter()
            .map(RawSocket::open)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            sockets,
            buffer: vec![0; u16::MAX as usize],
            domains: domains.to_vec(),
            before,
            _winsock: winsock,
        })
    }
}
impl RawInput for NativeInput {
    fn poll(&mut self, timeout: Duration) -> Result<InputBatch, CaptureError> {
        let mut fds: Vec<_> = self
            .sockets
            .iter()
            .map(|socket| WSAPOLLFD {
                fd: socket.socket,
                events: POLLRDNORM,
                revents: windows::Win32::Networking::WinSock::WSAPOLL_EVENT_FLAGS::default(),
            })
            .collect();
        // SAFETY: exact live mutable native descriptor array; timeout is bounded and sockets stay owned on this worker.
        let result = unsafe {
            WSAPoll(
                fds.as_mut_ptr(),
                u32::try_from(fds.len()).unwrap_or(0),
                i32::try_from(timeout.as_millis().min(50)).unwrap_or(50),
            )
        };
        if result < 0 {
            return Err(last_wsa("WSAPoll/IPv4 raw"));
        }
        for fd in &fds {
            if fd.revents.0 & (POLLERR.0 | POLLHUP.0 | POLLNVAL.0) != 0 {
                return Err(CaptureError {
                    operation: "WSAPoll/IPv4 raw readiness".into(),
                    windows_error: None,
                    message: format!("socket readiness flags {}", fd.revents.0),
                });
            }
        }
        let ready: Vec<_> = fds
            .iter()
            .map(|fd| fd.revents.0 & POLLRDNORM.0 != 0)
            .collect();
        let mut batch = drain_ready(&ready, |index| self.receive(index))?;
        // Each raw batch has its own before/after table evidence. Publication timing cannot
        // reinterpret queued observations using a newer endpoint generation.
        if batch.observations.is_empty() {
            return Ok(batch);
        }
        let after = bindings()?;
        let mut pins = ProcessPins::default();
        for observation in &mut batch.observations {
            observation.inferred = Some(ownership::attribute(
                observation,
                &self.before,
                &after,
                &self.domains,
                |pid, observed| pins.resolve(pid, observed),
            ));
        }
        self.before = after;
        Ok(batch)
    }
}

fn drain_ready(
    ready: &[bool],
    mut receive: impl FnMut(usize) -> Result<Option<InputBatch>, CaptureError>,
) -> Result<InputBatch, CaptureError> {
    let mut batch = InputBatch::default();
    // Native startup admits at most eight sockets. Split the physical-read budget
    // among every ready socket, including those producing only ignored protocols.
    let per_socket = MAX_READS_PER_POLL / ready.iter().filter(|ready| **ready).count().max(1);
    for (index, ready) in ready.iter().enumerate() {
        if !ready {
            continue;
        }
        let mut exhausted = true;
        for _ in 0..per_socket {
            let Some(input) = receive(index)? else {
                exhausted = false;
                break;
            };
            batch.observations.extend(input.observations);
            if let Some(error) = input.error {
                batch.error.get_or_insert(error);
            }
        }
        if exhausted {
            batch.error.get_or_insert(CaptureError { operation: "UDP raw receive budget".into(), windows_error: None, message: "per-interface receive budget exhausted; unread datagrams may include supported IPv4 UDP, so this interval is incomplete".into() });
        }
    }
    Ok(batch)
}

pub(super) fn bindings() -> Result<Vec<BoundEndpoint>, CaptureError> {
    let mut required = 0;
    // SAFETY: size-only native table query, no output buffer or uninitialized rows are consumed.
    let first = unsafe {
        GetExtendedUdpTable(
            None,
            &raw mut required,
            false,
            u32::from(AF_INET.0),
            UDP_TABLE_OWNER_MODULE,
            0,
        )
    };
    if first != 0 && first != 122 {
        return Err(error(
            "GetExtendedUdpTable/IPv4 owner-module",
            i32::try_from(first).unwrap_or(1),
        ));
    }
    for _ in 0..4 {
        if !(4..=MAX_TABLE_BYTES).contains(&required) {
            return Err(table_error());
        }
        let mut storage = vec![
            0_u64;
            usize::try_from(required)
                .map_err(|_| table_error())?
                .div_ceil(8)
        ];
        let capacity = storage.len() * 8;
        // SAFETY: aligned zero-initialized owned storage has at least required writable bytes for this exact table class.
        let result = unsafe {
            GetExtendedUdpTable(
                Some(storage.as_mut_ptr().cast()),
                &raw mut required,
                false,
                u32::from(AF_INET.0),
                UDP_TABLE_OWNER_MODULE,
                0,
            )
        };
        if result == 122 {
            continue;
        }
        if result != 0 {
            return Err(error(
                "GetExtendedUdpTable/IPv4 owner-module",
                i32::try_from(result).unwrap_or(1),
            ));
        }
        let bytes = usize::try_from(required).map_err(|_| table_error())?;
        if bytes > capacity {
            return Err(table_error());
        }
        return decode_bindings(&storage, bytes);
    }
    Err(table_error())
}

#[derive(Default)]
pub(super) struct ProcessPins(BTreeMap<u32, ProcessPin>);
struct ProcessPin {
    handle: Owned<HANDLE>,
    identity: ProcessIdentity,
}
impl ProcessPins {
    pub(super) fn resolve(
        &mut self,
        pid: u32,
        observed: u64,
    ) -> Result<ProcessIdentity, CaptureError> {
        if !self.0.contains_key(&pid) {
            if self.0.len() >= MAX_PROCESSES {
                return Err(table_error());
            }
            self.0.insert(pid, ProcessPin::open(pid)?);
        }
        let pin = &self.0[&pid];
        if pin
            .identity
            .started_at_100ns
            .is_none_or(|birth| birth > observed)
        {
            return Err(CaptureError {
                operation: "UDP process birth".into(),
                windows_error: None,
                message: "current process lifetime is newer than packet observation or unknown"
                    .into(),
            });
        }
        // SAFETY: owned synchronize handle; zero timeout never waits for another process.
        match unsafe { WaitForSingleObject(*pin.handle, 0) } {
            WAIT_TIMEOUT => Ok(pin.identity.clone()),
            WAIT_OBJECT_0 => Err(CaptureError {
                operation: "UDP process lifetime".into(),
                windows_error: None,
                message: "owning process exited during observation".into(),
            }),
            _ => Err(CaptureError {
                operation: "WaitForSingleObject/UDP owner".into(),
                windows_error: io::Error::last_os_error().raw_os_error(),
                message: "process liveness cannot be verified".into(),
            }),
        }
    }
}
impl ProcessPin {
    fn open(pid: u32) -> Result<Self, CaptureError> {
        let convert = |operation: &str, value: windows_result::Error| {
            let value = win(value);
            CaptureError {
                operation: operation.into(),
                windows_error: value.raw_os_error(),
                message: value.to_string(),
            }
        };
        // SAFETY: query/synchronize access only; unique handle retained until all packet attribution finishes.
        let handle = unsafe {
            Owned::new(
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                    false,
                    pid,
                )
                .map_err(|e| convert("OpenProcess/UDP owner", e))?,
            )
        };
        let (mut created, mut exited, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: live pinned handle and disjoint initialized native time outputs.
        unsafe {
            GetProcessTimes(
                *handle,
                &raw mut created,
                &raw mut exited,
                &raw mut kernel,
                &raw mut user,
            )
        }
        .map_err(|e| convert("GetProcessTimes/UDP owner", e))?;
        let birth = u64::from(created.dwLowDateTime) | (u64::from(created.dwHighDateTime) << 32);
        let mut name = format!("PID {pid}");
        let mut path = [0_u16; 1024];
        let mut length = 1024;
        // SAFETY: pinned query handle and owned UTF-16 path buffer with exact writable capacity.
        if unsafe {
            QueryFullProcessImageNameW(
                *handle,
                PROCESS_NAME_WIN32,
                windows_strings::PWSTR(path.as_mut_ptr()),
                &raw mut length,
            )
        }
        .is_ok()
        {
            name = String::from_utf16_lossy(&path[..usize::try_from(length).unwrap_or(0)])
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
                started_at_100ns: (birth > 0).then_some(birth),
                name,
            },
        })
    }
}

fn decode_bindings(storage: &[u64], bytes: usize) -> Result<Vec<BoundEndpoint>, CaptureError> {
    let offset = std::mem::offset_of!(MIB_UDPTABLE_OWNER_MODULE, table);
    if bytes < offset || bytes > storage.len().saturating_mul(8) {
        return Err(table_error());
    }
    // SAFETY: validated byte extent contains the count in initialized aligned owned storage.
    let count = usize::try_from(unsafe { storage.as_ptr().cast::<u32>().read() })
        .map_err(|_| table_error())?;
    if count > 2048
        || count
            .checked_mul(size_of::<MIB_UDPROW_OWNER_MODULE>())
            .and_then(|size| offset.checked_add(size))
            .is_none_or(|end| end > bytes)
    {
        return Err(table_error());
    }
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        // SAFETY: exact count/byte bounds cover this integer-only repr(C) row and union; padding started initialized. No reference escapes.
        let row = unsafe {
            storage
                .as_ptr()
                .cast::<u8>()
                .add(offset + index * size_of::<MIB_UDPROW_OWNER_MODULE>())
                .cast::<MIB_UDPROW_OWNER_MODULE>()
                .read_unaligned()
        };
        rows.push(BoundEndpoint {
            pid: row.dwOwningPid,
            local: SocketAddrV4::new(
                Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes()),
                u16::from_be(u16::try_from(row.dwLocalPort & 0xffff).unwrap_or_default()),
            ),
            bound_at_100ns: row.liCreateTimestamp,
        });
    }
    Ok(rows)
}
fn table_error() -> CaptureError {
    CaptureError {
        operation: "GetExtendedUdpTable/IPv4 owner-module".into(),
        windows_error: None,
        message: "invalid or over-budget native UDP table count/length".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::NetworkManagement::IpHelper::{
        MIB_UDPROW_OWNER_MODULE, MIB_UDPTABLE_OWNER_MODULE,
    };

    #[test]
    fn receipt_time_keeps_the_unix_clamp_and_native_tick_precision() {
        let epoch = u64::try_from(windows_time::DateTime::UNIX_EPOCH.ticks()).unwrap();
        assert_eq!(filetime_at(UNIX_EPOCH - Duration::from_secs(1)), epoch);
        assert_eq!(filetime_at(UNIX_EPOCH), epoch);
        assert_eq!(
            filetime_at(UNIX_EPOCH + Duration::new(1, 123_456_789)),
            epoch + 11_234_567
        );
    }

    #[test]
    fn busy_non_udp_socket_cannot_starve_later_udp_and_unread_budget_is_a_gap() {
        use std::collections::VecDeque;
        let udp = |interface_id| InputBatch {
            observations: vec![Observation {
                packet: packet::Datagram {
                    source: "203.0.113.2:443".parse().unwrap(),
                    destination: "192.0.2.1:5000".parse().unwrap(),
                    ipv4_bytes: 44,
                },
                interface_id,
                received_filetime_100ns: 300,
                inferred: None,
            }],
            error: None,
        };
        let mut first =
            VecDeque::from_iter((0..MAX_READS_PER_POLL + 10).map(|_| InputBatch::default()));
        first.push_back(udp(7));
        let mut pending = [first, VecDeque::from([udp(8)])];
        let mut calls = [0; 2];
        let batch = drain_ready(&[true, true], |index| {
            calls[index] += 1;
            Ok(pending[index].pop_front())
        })
        .unwrap();
        assert_eq!(
            batch.observations.len(),
            1,
            "a later ready interface must be serviced despite more than 256 ignored first-interface packets"
        );
        assert_eq!(batch.observations[0].interface_id, 8);
        assert!(calls[0] + calls[1] <= MAX_READS_PER_POLL);
        assert!(!pending[0].is_empty());
        assert_eq!(
            pending[0].back().unwrap().observations[0].interface_id,
            7,
            "supported observations remain unread behind the busy protocol stream"
        );
        assert_eq!(
            batch.error.unwrap().operation,
            "UDP raw receive budget",
            "unclassified unread packets cannot be an Available interval"
        );
    }
    #[test]
    fn owned_udp_module_bytes_preserve_address_port_pid_and_bind_generation_with_checked_bounds() {
        let offset = std::mem::offset_of!(MIB_UDPTABLE_OWNER_MODULE, table);
        let bytes = offset + size_of::<MIB_UDPROW_OWNER_MODULE>();
        let mut storage = vec![0_u64; bytes.div_ceil(8)];
        assert_eq!(offset % 8, 0);
        // SAFETY: aligned zero-initialized owned allocation has space for the native count and complete row, including padding.
        unsafe {
            storage.as_mut_ptr().cast::<u32>().write(1);
            let row = storage
                .as_mut_ptr()
                .add(offset / 8)
                .cast::<MIB_UDPROW_OWNER_MODULE>();
            (*row).dwLocalAddr = u32::from_ne_bytes([192, 0, 2, 1]);
            (*row).dwLocalPort = u32::from(5000_u16.to_be());
            (*row).dwOwningPid = 42;
            (*row).liCreateTimestamp = 200;
        }
        let rows = decode_bindings(&storage, bytes).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].local.to_string(), "192.0.2.1:5000");
        assert_eq!(rows[0].pid, 42);
        assert_eq!(rows[0].bound_at_100ns, 200);
        assert!(decode_bindings(&storage, bytes - 1).is_err());
        assert!(decode_bindings(&storage, 4).is_err());
        storage[0] = u64::from(u32::MAX);
        assert!(decode_bindings(&storage, bytes).is_err());
    }
}
