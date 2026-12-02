use super::{GpuCounters, GpuDevice, GpuEngineCounter};
use crate::monitor::{Reading, SamplingError};
use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Graphics::Dxgi::{
            CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND, IDXGIFactory1,
        },
        System::Performance::{
            PDH_CSTATUS_NEW_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
            PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
            PdhGetFormattedCounterArrayW, PdhOpenQueryW,
        },
    },
    core::{PCWSTR, w},
};

/// Ordinary-permission DXGI inventory and language-neutral PDH GPU Engine counters.
/// Construct and sample on the same owner thread; this type never crosses threads.
pub struct SystemGpuCounters {
    query: Option<Query>,
    device_ids: Vec<String>,
    previous: Option<Instant>,
}

impl Default for SystemGpuCounters {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemGpuCounters {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            query: None,
            device_ids: Vec::new(),
            previous: None,
        }
    }

    pub fn reset(&mut self) {
        self.query = None;
        self.previous = None;
    }

    #[must_use]
    pub fn sample(&mut self) -> GpuCounters {
        let devices = match devices() {
            Ok(devices) => devices,
            Err(error) => {
                self.reset();
                return GpuCounters {
                    devices: Vec::new(),
                    engines: Reading::Unavailable(error),
                };
            }
        };
        let ids: Vec<_> = devices.iter().map(|d| d.id.clone()).collect();
        if ids != self.device_ids
            || self
                .previous
                .is_some_and(|at| at.elapsed() > Duration::from_secs(5))
        {
            self.reset();
            self.device_ids = ids;
        }
        self.previous = Some(Instant::now());
        let engines = self.read().unwrap_or_else(|error| {
            self.query = None;
            Reading::Unavailable(error)
        });
        GpuCounters { devices, engines }
    }

    fn read(&mut self) -> Result<Reading<Vec<GpuEngineCounter>>, SamplingError> {
        if self.query.is_none() {
            self.query = Some(Query::open()?);
            return Ok(Reading::Sampling);
        }
        self.query
            .as_ref()
            .expect("initialized query")
            .read()
            .map(Reading::Available)
    }
}

fn devices() -> Result<Vec<GpuDevice>, SamplingError> {
    // SAFETY: creates a thread-owned DXGI COM interface with no caller pointers.
    let factory: IDXGIFactory1 =
        unsafe { CreateDXGIFactory1() }.map_err(|error| win_error(&error))?;
    let mut devices = Vec::new();
    for index in 0.. {
        // SAFETY: factory remains alive; DXGI validates the index and owns returned interfaces.
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(error) => return Err(win_error(&error)),
        };
        // SAFETY: live adapter returns an initialized copied descriptor.
        let desc = unsafe { adapter.GetDesc1() }.map_err(|error| win_error(&error))?;
        #[allow(clippy::cast_sign_loss, reason = "DXGI flags are positive bit masks")]
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let end = desc
            .Description
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(desc.Description.len());
        #[allow(
            clippy::cast_sign_loss,
            reason = "LUID high part formatted as its unsigned bit pattern"
        )]
        devices.push(GpuDevice {
            id: format!(
                "luid_0x{:08x}_0x{:08x}",
                desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart
            ),
            name: String::from_utf16_lossy(&desc.Description[..end]),
            key: format!(
                "{:04x}:{:04x}:{:08x}:{:08x}:{}",
                desc.VendorId,
                desc.DeviceId,
                desc.SubSysId,
                desc.Revision,
                String::from_utf16_lossy(&desc.Description[..end])
            ),
        });
    }
    Ok(devices)
}

struct Query {
    handle: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: query owns this successful PDH allocation; closing releases its counters once.
        unsafe { PdhCloseQuery(self.handle) };
    }
}

impl Query {
    fn open() -> Result<Self, SamplingError> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: null means local real-time counters; output handle is writable.
        status(
            unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &raw mut handle) },
            "PdhOpenQueryW",
        )?;
        let mut query = Self {
            handle,
            counter: PDH_HCOUNTER::default(),
        };
        // SAFETY: owned query and static UTF-16 counter path; output is writable.
        status(
            unsafe {
                PdhAddEnglishCounterW(
                    handle,
                    w!("\\GPU Engine(*)\\Utilization Percentage"),
                    0,
                    &raw mut query.counter,
                )
            },
            "PdhAddEnglishCounterW",
        )?;
        // SAFETY: owned query; prime rate counters before the next timed sample.
        status(
            unsafe { PdhCollectQueryData(handle) },
            "PdhCollectQueryData",
        )?;
        Ok(query)
    }

    fn read(&self) -> Result<Vec<GpuEngineCounter>, SamplingError> {
        // SAFETY: owned query; only this thread calls it.
        status(
            unsafe { PdhCollectQueryData(self.handle) },
            "PdhCollectQueryData",
        )?;
        // Instances can appear between sizing and reading. Retry with a fresh zero-size query.
        for _ in 0..3 {
            let (mut bytes, mut count) = (0, 0);
            // SAFETY: zero-size sizing call writes only the two stack outputs.
            let result = unsafe {
                PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &raw mut bytes,
                    &raw mut count,
                    None,
                )
            };
            if result != PDH_MORE_DATA {
                status(result, "GPU counter array size")?;
                return Ok(Vec::new());
            }
            // u64 storage guarantees the native structure's eight-byte alignment; extra space holds names.
            let mut storage = vec![0_u64; (bytes as usize).div_ceil(size_of::<u64>())];
            let data = storage.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            // SAFETY: aligned allocation holds at least bytes bytes and remains live while decoding.
            let result = unsafe {
                PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &raw mut bytes,
                    &raw mut count,
                    Some(data),
                )
            };
            if result == PDH_MORE_DATA {
                continue;
            }
            status(result, "GPU counter array")?;
            if count as usize
                > storage.len() * size_of::<u64>() / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return Err("GPU counter array returned an invalid length".into());
            }
            // SAFETY: successful PDH call initializes count items in our aligned owned buffer.
            let items = unsafe { std::slice::from_raw_parts(data, count as usize) };
            let mut engines = Vec::new();
            for item in items {
                // Decode names within this allocation rather than scanning an unbounded pointer.
                let start = item.szName.0 as usize;
                let base = storage.as_ptr() as usize;
                let end = base + storage.len() * size_of::<u64>();
                if start < base || start >= end || !start.is_multiple_of(2) {
                    return Err("GPU counter name is outside its buffer".into());
                }
                // SAFETY: validated aligned address points into our initialized allocation.
                let name = unsafe { std::slice::from_raw_parts(item.szName.0, (end - start) / 2) };
                let length = name
                    .iter()
                    .position(|c| *c == 0)
                    .ok_or("GPU counter name is unterminated")?;
                let name = String::from_utf16_lossy(&name[..length]);
                let Some((_, suffix)) = name.split_once("_luid_") else {
                    continue;
                };
                let Some((luid, _)) = suffix.split_once("_phys_") else {
                    continue;
                };
                let Some((_, engine_type)) = name.rsplit_once("_engtype_") else {
                    continue;
                };
                let percent = if item.FmtValue.CStatus <= PDH_CSTATUS_NEW_DATA {
                    // SAFETY: PDH_FMT_DOUBLE requests this union member; CStatus confirms valid data.
                    Reading::Available(unsafe { item.FmtValue.Anonymous.doubleValue })
                } else {
                    Reading::Unavailable(pdh_error(item.FmtValue.CStatus, "GPU engine status"))
                };
                engines.push(GpuEngineCounter {
                    device_id: format!("luid_{luid}"),
                    engine_type: engine_type.into(),
                    percent,
                });
            }
            return Ok(engines);
        }
        Err("GPU 计数器设备变化过快；下次采样重新建立查询".into())
    }
}

fn status(code: u32, operation: &str) -> Result<(), SamplingError> {
    if code == 0 {
        Ok(())
    } else {
        Err(pdh_error(code, operation))
    }
}
#[allow(
    clippy::cast_possible_wrap,
    reason = "Windows error code bit pattern is preserved"
)]
fn pdh_error(code: u32, operation: &str) -> SamplingError {
    SamplingError {
        message: format!("{operation}: 0x{code:08X}"),
        windows_error: Some(code as i32),
    }
}
fn win_error(error: &windows::core::Error) -> SamplingError {
    SamplingError {
        message: error.to_string(),
        windows_error: Some(error.code().0),
    }
}
