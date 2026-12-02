//! Owns the Windows interface table until every row has been copied.
#![allow(unsafe_code, reason = "owned Win32 interface-table allocation")]
use super::{InterfaceCounters, SamplingError};
use windows::Win32::NetworkManagement::{
    IpHelper::{FreeMibTable, GetBestInterface, GetIfTable2, MIB_IF_TABLE2, MIB_IF_TYPE_LOOPBACK},
    Ndis::IfOperStatusUp,
};

struct InterfaceTable(*mut MIB_IF_TABLE2);
impl Drop for InterfaceTable {
    fn drop(&mut self) {
        // SAFETY: this successful GetIfTable2 allocation is owned here and released exactly once.
        unsafe { FreeMibTable(self.0.cast()) };
    }
}

/// Copies the current interface counters and the automatic interface selection.
/// # Errors
/// Returns the native IP Helper failure when the table cannot be queried.
pub fn interfaces() -> Result<(Vec<InterfaceCounters>, Option<u64>), SamplingError> {
    let mut table = std::ptr::null_mut();
    // SAFETY: pointer output is writable; Windows allocates the returned table.
    unsafe { GetIfTable2(&raw mut table) }
        .ok()
        .map_err(|e| SamplingError {
            message: format!("GetIfTable2: {e}"),
            windows_error: Some(e.code().0),
        })?;
    if table.is_null() {
        return Err("GetIfTable2 returned no table".into());
    }
    let table = InterfaceTable(table);
    let mut best_index = 0;
    // SAFETY: output is writable. This is a routing-table query for 8.8.8.8, not network traffic.
    let best =
        unsafe { GetBestInterface(u32::from_ne_bytes([8, 8, 8, 8]), &raw mut best_index) } == 0;
    // SAFETY: successful GetIfTable2 returns NumEntries initialized rows. addr_of avoids
    // constraining the flexible array to the binding's one-element placeholder; C layout
    // supplies the correct offset, alignment and stride. The owner outlives this slice.
    let rows: &[windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2] = unsafe {
        std::slice::from_raw_parts(
            std::ptr::addr_of!((*table.0).Table).cast(),
            (*table.0).NumEntries as usize,
        )
    };
    let mut automatic = None;
    let mut interfaces = Vec::new();
    for row in rows {
        // NDIS filter rows repeat the same packets at each filter layer. They are not
        // user-selectable connections and must not be added again in All mode.
        if row.InterfaceAndOperStatusFlags._bitfield & 0b10 != 0 {
            continue;
        }
        // SAFETY: Value is the integer representation of the initialized NET_LUID union.
        let id = unsafe { row.InterfaceLuid.Value };
        let connected = row.OperStatus == IfOperStatusUp;
        let loopback = row.Type == MIB_IF_TYPE_LOOPBACK;
        if best && row.InterfaceIndex == best_index && connected && !loopback {
            automatic = Some(id);
        }
        let length = row
            .Alias
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(row.Alias.len());
        interfaces.push(InterfaceCounters {
            id,
            name: String::from_utf16_lossy(&row.Alias[..length]),
            connected,
            loopback,
            download_bytes: row.InOctets,
            upload_bytes: row.OutOctets,
        });
    }
    interfaces.sort_by_key(|i| i.id);
    // IPv6-only/local networks still get a deterministic connected interface.
    if automatic.is_none() {
        automatic = interfaces
            .iter()
            .find(|i| i.connected && !i.loopback)
            .map(|i| i.id);
    }
    Ok((interfaces, automatic))
}
