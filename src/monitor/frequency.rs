//! Lite frequency semantics: total processor performance × highest nominal GHz.
//! Query and counter handles belong to the sampling thread and never leave it.
use super::{Reading, SamplingError};
use std::mem::size_of;
use windows::{
    Win32::System::{
        Performance::{
            PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
            PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
            PdhGetFormattedCounterValue, PdhOpenQueryW,
        },
        Power::{CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation},
        SystemInformation::{GetSystemInfo, SYSTEM_INFO},
        Threading::GetActiveProcessorGroupCount,
    },
    core::{PCWSTR, w},
};

const COUNTER_PATH: PCWSTR = w!("\\Processor Information(_Total)\\% Processor Performance");

#[derive(Default)]
pub(super) struct CpuFrequency {
    query: Option<Query>,
}

impl CpuFrequency {
    #[cfg(test)]
    pub(super) fn invalidate_counter(&mut self) {
        let query = self.query.as_ref().expect("test must establish a query");
        // SAFETY: this fixture owns the counter and removes it once, to exercise
        // real PDH read failure without modifying any OS counter/provider settings.
        assert_eq!(
            unsafe { windows::Win32::System::Performance::PdhRemoveCounter(query.counter) },
            0
        );
    }

    pub(super) fn sample(&mut self) -> Reading<f64> {
        if self.query.is_none() {
            return match Query::open(COUNTER_PATH) {
                Ok(query) => {
                    self.query = Some(query);
                    Reading::Sampling
                }
                Err(error) => Reading::Unavailable(error),
            };
        }
        match self.query.as_ref().expect("query was initialized").sample() {
            Ok(value) => Reading::Available(value),
            Err(error) => {
                // Drop both handles and establish a fresh baseline on the next sample.
                self.query = None;
                Reading::Unavailable(error)
            }
        }
    }
}

struct Query {
    handle: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    nominal_ghz: f64,
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: this owner holds a successful PDH query allocation; closing also
        // releases its counter. No other thread or owner can use either handle.
        unsafe { PdhCloseQuery(self.handle) };
    }
}

fn status(operation: &str, code: u32) -> Result<(), SamplingError> {
    if code == 0 {
        return Ok(());
    }
    Err(SamplingError {
        message: format!("{operation}: 0x{code:08X}"),
        windows_error: Some(i32::from_ne_bytes(code.to_ne_bytes())),
    })
}

impl Query {
    fn open(path: PCWSTR) -> Result<Self, SamplingError> {
        // SAFETY: read-only query without pointer arguments.
        if unsafe { GetActiveProcessorGroupCount() } > 1 {
            return Err("当前不支持多处理器组的 CPU 频率统计".into());
        }
        let mut info = SYSTEM_INFO::default();
        // SAFETY: initialized output lives through this synchronous query.
        unsafe { GetSystemInfo(&raw mut info) };
        if info.dwNumberOfProcessors == 0 {
            return Err("系统未返回处理器数量".into());
        }
        let mut processors =
            vec![PROCESSOR_POWER_INFORMATION::default(); info.dwNumberOfProcessors as usize];
        let bytes = u32::try_from(processors.len() * size_of::<PROCESSOR_POWER_INFORMATION>())
            .map_err(|_| SamplingError::from("处理器信息缓冲区过大"))?;
        // SAFETY: ProcessorInformation requires no input; initialized, aligned output
        // has one 24-byte Windows binding record per installed processor.
        let result = unsafe {
            CallNtPowerInformation(
                ProcessorInformation,
                None,
                0,
                Some(processors.as_mut_ptr().cast()),
                bytes,
            )
        };
        result.ok().map_err(|error| SamplingError {
            message: format!("CallNtPowerInformation: {error}"),
            windows_error: Some(result.0),
        })?;
        let max_mhz = processors
            .iter()
            .map(|processor| processor.MaxMhz)
            .max()
            .unwrap_or(0);
        if max_mhz == 0 {
            return Err("系统未提供有效 CPU 标称频率".into());
        }
        let mut handle = PDH_HQUERY::default();
        // SAFETY: null data source selects local real-time counters, output is writable.
        status("PdhOpenQuery", unsafe {
            PdhOpenQueryW(PCWSTR::null(), 0, &raw mut handle)
        })?;
        let mut query = Self {
            handle,
            counter: PDH_HCOUNTER::default(),
            nominal_ghz: f64::from(max_mhz) / 1000.0,
        };
        // SAFETY: owner query is valid, path is a static terminated UTF-16 string,
        // writable counter output remains owned with the query.
        status("PdhAddEnglishCounter", unsafe {
            PdhAddEnglishCounterW(handle, path, 0, &raw mut query.counter)
        })?;
        // SAFETY: query owns the registered counter; establishes the rate baseline.
        status("PdhCollectQueryData", unsafe {
            PdhCollectQueryData(handle)
        })?;
        Ok(query)
    }

    fn sample(&self) -> Result<f64, SamplingError> {
        // SAFETY: sampling thread exclusively owns this active query.
        status("PdhCollectQueryData", unsafe {
            PdhCollectQueryData(self.handle)
        })?;
        let mut value = PDH_FMT_COUNTERVALUE::default();
        // SAFETY: active counter belongs to this query, DOUBLE selects the union
        // member read below, and output stays writable throughout the call.
        status("PdhGetFormattedCounterValue", unsafe {
            PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &raw mut value)
        })?;
        if value.CStatus != PDH_CSTATUS_VALID_DATA && value.CStatus != PDH_CSTATUS_NEW_DATA {
            status("PDH counter status", value.CStatus)?;
        }
        // SAFETY: successful formatting with PDH_FMT_DOUBLE initialized doubleValue.
        let performance = unsafe { value.Anonymous.doubleValue };
        let ghz = performance / 100.0 * self.nominal_ghz;
        if !ghz.is_finite() || ghz < 0.0 {
            return Err("系统返回无效 CPU 频率".into());
        }
        Ok(ghz)
    }
}
