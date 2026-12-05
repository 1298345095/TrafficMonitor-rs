//! One thread-owned PDH query with a single, primed rate counter.
use super::{Reading, SamplingError};
use std::mem::{size_of, size_of_val};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows_strings::{HSTRING, PCWSTR, PWSTR};

pub(super) struct CounterQuery {
    handle: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    path: &'static str,
}

impl Drop for CounterQuery {
    fn drop(&mut self) {
        // SAFETY: the query owns the handle and closing it releases its counter.
        unsafe { PdhCloseQuery(self.handle) };
    }
}

impl CounterQuery {
    pub(super) fn open(path: &'static str) -> Result<Self, SamplingError> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: null selects the local real-time source; the output is writable.
        status(path, "PdhOpenQueryW", unsafe {
            PdhOpenQueryW(PCWSTR::null(), 0, &raw mut handle)
        })?;
        let mut query = Self {
            handle,
            counter: PDH_HCOUNTER::default(),
            path,
        };
        // SAFETY: the query owns the handle. The terminated path and counter output
        // both live throughout this call.
        status(path, "PdhAddEnglishCounterW", unsafe {
            PdhAddEnglishCounterW(handle, &HSTRING::from(path), 0, &raw mut query.counter)
        })?;
        query.collect()?;
        Ok(query)
    }

    fn collect(&self) -> Result<(), SamplingError> {
        // SAFETY: this worker exclusively owns the live query.
        status(self.path, "PdhCollectQueryData", unsafe {
            PdhCollectQueryData(self.handle)
        })
    }

    pub(super) fn sample(&self) -> Result<f64, SamplingError> {
        self.collect()?;
        let mut value = PDH_FMT_COUNTERVALUE::default();
        // SAFETY: the owned counter is live and the output is writable.
        status(self.path, "PdhGetFormattedCounterValue", unsafe {
            PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &raw mut value)
        })?;
        double_value(self.path, &value)
    }

    pub(super) fn sample_instances<T>(
        &self,
        mut instance: impl FnMut(String, Reading<f64>) -> Option<T>,
    ) -> Result<Vec<T>, SamplingError> {
        self.collect()?;
        // Instances can come and go between sizing and reading, so size afresh on each retry.
        for _ in 0..3 {
            let (mut bytes, mut count) = (0, 0);
            // SAFETY: the sizing call writes only the two stack outputs.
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
                status(self.path, "PdhGetFormattedCounterArrayW (size)", result)?;
                return Ok(Vec::new());
            }
            let mut storage = vec![0_u64; (bytes as usize).div_ceil(size_of::<u64>())];
            let data = storage.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            // SAFETY: the allocation is eight-byte aligned and holds at least bytes bytes.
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
            status(self.path, "PdhGetFormattedCounterArrayW", result)?;
            if count as usize
                > size_of_val(storage.as_slice()) / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return Err(format!("{}: 计数器数组长度无效", self.path).into());
            }
            // SAFETY: PDH initialized count native items within the live allocation.
            let items = unsafe { std::slice::from_raw_parts(data, count as usize) };
            let mut values = Vec::new();
            for item in items {
                let name = instance_name(&storage, item.szName)?;
                let value = double_value(self.path, &item.FmtValue)
                    .map_or_else(Reading::Unavailable, Reading::Available);
                if let Some(entry) = instance(name, value) {
                    values.push(entry);
                }
            }
            return Ok(values);
        }
        Err(format!("{}: 计数器实例持续变化；下次采样重试", self.path).into())
    }

    #[cfg(test)]
    pub(super) fn invalidate_counter(&self) {
        // SAFETY: the test removes its own counter once to exercise real read failure.
        assert_eq!(
            unsafe { windows::Win32::System::Performance::PdhRemoveCounter(self.counter) },
            0
        );
    }
}

fn status(path: &str, operation: &str, code: u32) -> Result<(), SamplingError> {
    if code == 0 {
        Ok(())
    } else {
        Err(SamplingError {
            message: format!("{path} ({operation}): PDH 0x{code:08X}"),
            windows_error: Some(i32::from_ne_bytes(code.to_ne_bytes())),
        })
    }
}

fn double_value(path: &str, value: &PDH_FMT_COUNTERVALUE) -> Result<f64, SamplingError> {
    if value.CStatus != PDH_CSTATUS_VALID_DATA && value.CStatus != PDH_CSTATUS_NEW_DATA {
        status(path, "counter status", value.CStatus)?;
    }
    // SAFETY: both readers requested PDH_FMT_DOUBLE and CStatus confirms valid data.
    Ok(unsafe { value.Anonymous.doubleValue })
}

fn instance_name(storage: &[u64], name: PWSTR) -> Result<String, SamplingError> {
    let offset = (name.0 as usize)
        .checked_sub(storage.as_ptr() as usize)
        .filter(|&offset| offset < size_of_val(storage) && offset.is_multiple_of(size_of::<u16>()))
        .ok_or("计数器名称超出缓冲区")?;
    // SAFETY: offset selects an aligned location inside the live native buffer.
    // Bound the UTF-16 scan to the remaining allocation.
    let units = unsafe {
        std::slice::from_raw_parts(
            storage
                .as_ptr()
                .cast::<u16>()
                .add(offset / size_of::<u16>()),
            (size_of_val(storage) - offset) / size_of::<u16>(),
        )
    };
    let length = units
        .iter()
        .position(|&unit| unit == 0)
        .ok_or("计数器名称未终止")?;
    Ok(String::from_utf16_lossy(&units[..length]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_names_must_be_aligned_and_terminated_inside_the_array() {
        // Four UTF-16 units on Windows: 'a', NUL, 'b', NUL.
        let storage = [0x0000_0062_0000_0061_u64];
        let base = storage.as_ptr().cast::<u16>().cast_mut();
        assert_eq!(
            instance_name(&storage, PWSTR(base.wrapping_add(2))).unwrap(),
            "b"
        );
        assert!(instance_name(&storage, PWSTR::null()).is_err());
        assert!(instance_name(&storage, PWSTR(base.wrapping_byte_add(1))).is_err());
        assert!(instance_name(&storage, PWSTR(base.wrapping_add(4))).is_err());

        let unterminated = [u64::MAX];
        let name = PWSTR(unterminated.as_ptr().cast::<u16>().cast_mut());
        assert!(instance_name(&unterminated, name).is_err());
    }
}
