use super::{GpuCounters, GpuDevice, GpuEngineCounter};
use crate::monitor::{Reading, SamplingError, pdh::CounterQuery};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND, IDXGIFactory1,
};

const COUNTER_PATH: &str = r"\GPU Engine(*)\Utilization Percentage";

/// Ordinary-permission DXGI inventory and language-neutral PDH GPU Engine counters.
/// Construct and sample on the same owner thread; this type never crosses threads.
pub struct SystemGpuCounters {
    query: Option<CounterQuery>,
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
            self.query = Some(CounterQuery::open(COUNTER_PATH)?);
            return Ok(Reading::Sampling);
        }
        self.query
            .as_ref()
            .expect("initialized query")
            .sample_instances(|name, percent| engine_counter(&name, percent))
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

fn engine_counter(name: &str, percent: Reading<f64>) -> Option<GpuEngineCounter> {
    let (_, suffix) = name.split_once("_luid_")?;
    let (luid, _) = suffix.split_once("_phys_")?;
    let (_, engine_type) = name.rsplit_once("_engtype_")?;
    Some(GpuEngineCounter {
        device_id: format!("luid_{luid}"),
        engine_type: engine_type.into(),
        percent,
    })
}

fn win_error(error: &windows_result::Error) -> SamplingError {
    SamplingError {
        message: error.to_string(),
        windows_error: Some(error.code().0),
    }
}
