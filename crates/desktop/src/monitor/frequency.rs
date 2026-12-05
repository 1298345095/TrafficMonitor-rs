//! Lite frequency semantics: total processor performance × highest nominal GHz.
//! Query and counter handles belong to the sampling thread and never leave it.
use super::{Reading, SamplingError, pdh::CounterQuery};
use std::mem::size_of;
use windows::Win32::System::{
    Power::{CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation},
    SystemInformation::{GetSystemInfo, SYSTEM_INFO},
    Threading::GetActiveProcessorGroupCount,
};

const COUNTER_PATH: &str = r"\Processor Information(_Total)\% Processor Performance";

#[derive(Default)]
pub(super) struct CpuFrequency {
    query: Option<Query>,
}

impl CpuFrequency {
    #[cfg(test)]
    pub(super) fn invalidate_counter(&mut self) {
        let query = self.query.as_ref().expect("test must establish a query");
        query.pdh.invalidate_counter();
    }

    pub(super) fn sample(&mut self) -> Reading<f64> {
        if self.query.is_none() {
            return match Query::open() {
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
    pdh: CounterQuery,
    nominal_ghz: f64,
}

impl Query {
    fn open() -> Result<Self, SamplingError> {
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
        Ok(Self {
            pdh: CounterQuery::open(COUNTER_PATH)?,
            nominal_ghz: f64::from(max_mhz) / 1000.0,
        })
    }

    fn sample(&self) -> Result<f64, SamplingError> {
        let performance = self.pdh.sample()?;
        let ghz = performance / 100.0 * self.nominal_ghz;
        if !ghz.is_finite() || ghz < 0.0 {
            return Err("系统返回无效 CPU 频率".into());
        }
        Ok(ghz)
    }
}
