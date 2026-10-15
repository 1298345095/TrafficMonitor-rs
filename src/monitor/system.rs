//! Windows owns the table allocation; callers receive only copied Rust values.
use super::{CounterSample, CpuCounters, InterfaceCounters, MemoryReading, SamplingError};
use std::time::Instant;
use windows::Win32::{
    Foundation::FILETIME,
    NetworkManagement::{
        IpHelper::{
            FreeMibTable, GetBestInterface, GetIfTable2, MIB_IF_TABLE2, MIB_IF_TYPE_LOOPBACK,
        },
        Ndis::IfOperStatusUp,
    },
    System::Threading::{GetActiveProcessorGroupCount, GetSystemTimes},
};

pub struct SystemCounters {
    started: Instant,
}

impl Default for SystemCounters {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemCounters {
    #[must_use]
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }

    #[must_use]
    pub fn sample(&mut self) -> CounterSample {
        let (interfaces, automatic_interface) = match interfaces() {
            Ok((interfaces, automatic)) => (Ok(interfaces), automatic),
            Err(error) => (Err(error), None),
        };
        CounterSample {
            elapsed: self.started.elapsed(),
            interfaces,
            automatic_interface,
            cpu: cpu(),
            memory: MemoryReading::sample(),
        }
    }
}

struct InterfaceTable(*mut MIB_IF_TABLE2);
impl Drop for InterfaceTable {
    fn drop(&mut self) {
        // SAFETY: this successful GetIfTable2 allocation is owned here and released exactly once.
        unsafe { FreeMibTable(self.0.cast()) };
    }
}

fn interfaces() -> Result<(Vec<InterfaceCounters>, Option<u64>), SamplingError> {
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

fn cpu() -> Result<CpuCounters, SamplingError> {
    // SAFETY: this read-only query has no pointer parameters and needs no elevation.
    let groups = unsafe { GetActiveProcessorGroupCount() };
    if groups > 1 {
        return Err("当前不支持多处理器组的整机 CPU 统计".into());
    }
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: all three FILETIMEs are distinct writable outputs for this synchronous call.
    unsafe {
        GetSystemTimes(
            Some(&raw mut idle),
            Some(&raw mut kernel),
            Some(&raw mut user),
        )
    }
    .map_err(|e| SamplingError {
        message: format!("GetSystemTimes: {e}"),
        windows_error: Some(e.code().0),
    })?;
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Ok(CpuCounters {
        idle: ticks(idle),
        kernel: ticks(kernel),
        user: ticks(user),
    })
}
