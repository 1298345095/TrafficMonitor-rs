//! Optional fixture evidence is projected from the same locked interval before accounting.
use super::decode::{NetworkEventBytes, property_bytes};
use crate::process_monitor::{
    ProcessIdentity,
    fixture_provenance::{Accounting, FixtureHandle, NumericProperty, SourceRecord},
};
use windows::Win32::System::Diagnostics::Etw::{
    EVENT_RECORD, PROPERTY_DATA_DESCRIPTOR, TdhGetPropertySize,
};
use windows_strings::{PCWSTR, w};

#[derive(Clone, Copy)]
pub(super) struct FixtureProjection<'a> {
    pub(super) fixture: &'a FixtureHandle,
    pub(super) identity: &'a ProcessIdentity,
    pub(super) event: NetworkEventBytes,
    pub(super) accounting: Accounting,
    pub(super) timestamp: i64,
    pub(super) consumer_thread_id: u32,
    pub(super) session_id: u64,
    pub(super) sequence: u64,
}

/// # Safety
/// The initialized native record and its schema must describe this projection and remain live.
pub(super) unsafe fn capture_fixture(record: &EVENT_RECORD, projection: FixtureProjection<'_>) {
    let FixtureProjection {
        fixture,
        identity,
        event,
        accounting,
        timestamp,
        consumer_thread_id,
        session_id,
        sequence,
    } = projection;
    fixture.record(
        identity,
        SourceRecord {
            consumer_thread_id,
            session_id,
            sequence,
            provider: format!("{:?}", record.EventHeader.ProviderId),
            opcode: record.EventHeader.EventDescriptor.Opcode,
            version: record.EventHeader.EventDescriptor.Version,
            native_filetime_100ns: timestamp,
            payload_pid: event.pid,
            birth_filetime: identity.started_at_100ns.unwrap_or(0),
            size: event.bytes,
            protocol: event.protocol,
            source: event.source,
            destination: event.destination,
            // SAFETY: property sizes are queried from this live original record, never assumed from pointer width.
            connid: unsafe { numeric_property(record, w!("connid"), true) },
            // SAFETY: seqnum is schema-sized and constrained to its documented uint32 width.
            seqnum: unsafe { numeric_property(record, w!("seqnum"), false) },
            accounting,
        },
    );
}
unsafe fn numeric_property(record: &EVENT_RECORD, name: PCWSTR, pointer: bool) -> NumericProperty {
    let descriptor = PROPERTY_DATA_DESCRIPTOR {
        PropertyName: name.0 as u64,
        ArrayIndex: u32::MAX,
        Reserved: 0,
    };
    let mut width = 0;
    // SAFETY: initialized descriptor/record and writable width live through the synchronous TDH call.
    let status = unsafe { TdhGetPropertySize(record, None, &[descriptor], &raw mut width) };
    if status != 0 {
        return NumericProperty {
            value: None,
            width_bytes: None,
            windows_error: Some(status),
        };
    }
    let value = match width {
        // SAFETY: queried schema requires exactly four writable bytes.
        4 => unsafe {
            property_bytes::<4>(record, name).map(|bytes| u64::from(u32::from_le_bytes(bytes)))
        },
        // SAFETY: pointer property explicitly reports eight bytes; output has that exact capacity.
        8 if pointer => unsafe { property_bytes::<8>(record, name).map(u64::from_le_bytes) },
        _ => Err(13),
    };
    NumericProperty {
        value: value.as_ref().ok().copied(),
        width_bytes: u8::try_from(width).ok(),
        windows_error: value.err(),
    }
}
