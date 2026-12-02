//! Native TDH schema decoding into owned TCP/UDP event values.
use crate::process_monitor::{Direction, Protocol};
use std::io;
use windows::Win32::System::Diagnostics::Etw::{
    EVENT_RECORD, PROPERTY_DATA_DESCRIPTOR, TdhGetProperty,
};
use windows_core::GUID;
use windows_strings::{PCWSTR, w};

pub(super) const TCP_GUID: GUID = GUID::from_u128(0x9a280ac0_c8e0_11d1_84e2_00c04fb998a2);
pub(super) const UDP_GUID: GUID = GUID::from_u128(0xbf3a50c5_a9c9_4988_a005_2df0b7c80f80);
pub(super) const PROCESS_GUID: GUID = GUID::from_u128(0x3d6fa8d0_fe05_11d0_9dda_00c04fd7ba7c);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpEventBytes {
    pub pid: u32,
    pub bytes: u32,
    pub direction: Direction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkEventBytes {
    pub pid: u32,
    pub bytes: u32,
    pub direction: Direction,
    pub protocol: Protocol,
    pub source: std::net::SocketAddr,
    pub destination: std::net::SocketAddr,
}

/// Decodes only classic TCP/UDP Send/Recv records, excluding retransmit/copy records.
/// # Safety
/// Every pointer in `record` must remain live and initialized for this synchronous TDH call.
/// # Errors
/// Returns the native TDH error for unsupported or truncated network schemas.
pub unsafe fn decode_network_event(record: &EVENT_RECORD) -> io::Result<Option<NetworkEventBytes>> {
    let protocol = if record.EventHeader.ProviderId == TCP_GUID {
        Protocol::Tcp
    } else if record.EventHeader.ProviderId == UDP_GUID {
        Protocol::Udp
    } else {
        return Ok(None);
    };
    let opcode = record.EventHeader.EventDescriptor.Opcode;
    if !matches!(opcode, 10 | 11 | 26 | 27) {
        return Ok(None);
    }
    // SAFETY: caller supplies the original live schema/record; eligibility is unchanged.
    unsafe { decode_network_fields(record, protocol).map(Some) }
}
pub(super) unsafe fn decode_network_fields(
    record: &EVENT_RECORD,
    protocol: Protocol,
) -> io::Result<NetworkEventBytes> {
    let opcode = record.EventHeader.EventDescriptor.Opcode;
    if record.UserData.is_null() || record.UserDataLength < 8 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "truncated network event",
        ));
    }
    let convert = |code| io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(1));
    // SAFETY: caller guarantees native record storage; each read uses its schema-sized output.
    unsafe {
        let address = |name| -> io::Result<std::net::IpAddr> {
            if opcode < 26 {
                Ok(
                    std::net::Ipv4Addr::from(property_bytes::<4>(record, name).map_err(convert)?)
                        .into(),
                )
            } else {
                Ok(
                    std::net::Ipv6Addr::from(property_bytes::<16>(record, name).map_err(convert)?)
                        .into(),
                )
            }
        };
        Ok(NetworkEventBytes {
            pid: property(record, w!("PID")).map_err(convert)?,
            bytes: property(record, w!("size")).map_err(convert)?,
            direction: if matches!(opcode, 10 | 26) {
                Direction::Upload
            } else {
                Direction::Download
            },
            protocol,
            source: std::net::SocketAddr::new(
                address(w!("saddr"))?,
                u16::from_be_bytes(property_bytes::<2>(record, w!("sport")).map_err(convert)?),
            ),
            destination: std::net::SocketAddr::new(
                address(w!("daddr"))?,
                u16::from_be_bytes(property_bytes::<2>(record, w!("dport")).map_err(convert)?),
            ),
        })
    }
}

/// Decodes the native ETW boundary. The payload's PID, rather than the dispatch thread, owns the bytes.
/// # Safety
/// All pointers inside `record` must refer to their documented, initialized ETW buffers for the duration of the call.
/// # Errors
/// Returns TDH's Windows error when a TCP Send/Recv schema cannot be decoded.
pub unsafe fn decode_tcp_event(record: &EVENT_RECORD) -> io::Result<Option<TcpEventBytes>> {
    let opcode = record.EventHeader.EventDescriptor.Opcode;
    if record.EventHeader.ProviderId != TCP_GUID || !matches!(opcode, 10 | 11 | 26 | 27) {
        return Ok(None);
    }
    if record.UserData.is_null() || record.UserDataLength < 8 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "truncated TCP event",
        ));
    }
    // SAFETY: caller guarantees record data is live; static property names and sized output are valid.
    let (pid, bytes) = unsafe { (property(record, w!("PID")), property(record, w!("size"))) };
    let convert = |code| io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(1));
    Ok(Some(TcpEventBytes {
        pid: pid.map_err(convert)?,
        bytes: bytes.map_err(convert)?,
        direction: if matches!(opcode, 10 | 26) {
            Direction::Upload
        } else {
            Direction::Download
        },
    }))
}
pub(super) unsafe fn property(record: &EVENT_RECORD, name: PCWSTR) -> Result<u32, u32> {
    // SAFETY: caller provides a live native record and static property name.
    unsafe { property_bytes::<4>(record, name).map(u32::from_le_bytes) }
}
pub(super) unsafe fn property_bytes<const N: usize>(
    record: &EVENT_RECORD,
    name: PCWSTR,
) -> Result<[u8; N], u32> {
    let descriptor = PROPERTY_DATA_DESCRIPTOR {
        PropertyName: name.0 as u64,
        ArrayIndex: u32::MAX,
        Reserved: 0,
    };
    let mut bytes = [0; N];
    // SAFETY: descriptor names static UTF-16 memory; record is live; output has the schema property's documented byte size.
    let status = unsafe { TdhGetProperty(record, None, &[descriptor], &mut bytes) };
    if status == 0 { Ok(bytes) } else { Err(status) }
}
