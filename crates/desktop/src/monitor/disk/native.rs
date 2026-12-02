use super::{DiskCounters, DiskDevice, DiskIdleCounter};
use crate::monitor::{Reading, SamplingError};
use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::{
            IO::DeviceIoControl,
            Ioctl::{
                IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DESCRIPTOR_HEADER,
                STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY, StorageDeviceProperty,
            },
            Performance::{
                PDH_CSTATUS_NEW_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
                PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
                PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
            },
        },
    },
    core::{PCWSTR, w},
};

/// Thread-owned, ordinary-permission read-only PDH/storage queries.
pub struct SystemDiskCounters {
    query: Option<Query>,
    devices: Vec<DiskDevice>,
    previous: Option<Instant>,
}
impl Default for SystemDiskCounters {
    fn default() -> Self {
        Self::new()
    }
}
impl SystemDiskCounters {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            query: None,
            devices: Vec::new(),
            previous: None,
        }
    }
    pub fn reset(&mut self) {
        self.query = None;
        self.previous = None;
    }
    #[must_use]
    pub fn sample(&mut self) -> DiskCounters {
        if self
            .previous
            .is_some_and(|at| at.elapsed() > Duration::from_secs(5))
        {
            self.reset();
        }
        self.previous = Some(Instant::now());
        let Some(query) = self.query.as_ref() else {
            return match Query::open() {
                Ok(query) => {
                    self.query = Some(query);
                    DiskCounters {
                        devices: self.devices.clone(),
                        idle: Reading::Sampling,
                    }
                }
                Err(error) => DiskCounters {
                    devices: self.devices.clone(),
                    idle: Reading::Unavailable(error),
                },
            };
        };
        match query.read() {
            Ok(idle) => {
                let devices: Vec<_> = idle
                    .iter()
                    .filter(|v| v.instance != "_Total")
                    .map(|v| {
                        let identity = disk_identity(&v.instance);
                        DiskDevice {
                            instance: v.instance.clone(),
                            key: identity.as_ref().ok().cloned(),
                            identity_error: identity.err(),
                        }
                    })
                    .collect();
                let changed = self.devices != devices;
                self.devices.clone_from(&devices);
                // A newly discovered/replaced device must receive its own timed baseline.
                DiskCounters {
                    devices,
                    idle: if changed {
                        Reading::Sampling
                    } else {
                        Reading::Available(idle)
                    },
                }
            }
            Err(error) => {
                self.query = None;
                DiskCounters {
                    devices: self.devices.clone(),
                    idle: Reading::Unavailable(error),
                }
            }
        }
    }
}

struct Query {
    handle: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}
impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: owns one successful allocation; PDH closes its counters with the query.
        unsafe { PdhCloseQuery(self.handle) };
    }
}
impl Query {
    fn open() -> Result<Self, SamplingError> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: null selects local real-time data; output handle is writable.
        status(
            unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &raw mut handle) },
            "PdhOpenQueryW",
        )?;
        let mut query = Self {
            handle,
            counter: PDH_HCOUNTER::default(),
        };
        // SAFETY: owned query, static language-neutral path, writable counter output.
        status(
            unsafe {
                PdhAddEnglishCounterW(
                    handle,
                    w!("\\PhysicalDisk(*)\\% Idle Time"),
                    0,
                    &raw mut query.counter,
                )
            },
            "PhysicalDisk % Idle Time",
        )?;
        // SAFETY: owned query; primes the rate counter without presenting a zero.
        status(
            unsafe { PdhCollectQueryData(handle) },
            "PdhCollectQueryData",
        )?;
        Ok(query)
    }
    fn read(&self) -> Result<Vec<DiskIdleCounter>, SamplingError> {
        // SAFETY: this worker exclusively owns the query.
        status(
            unsafe { PdhCollectQueryData(self.handle) },
            "PdhCollectQueryData",
        )?;
        for _ in 0..3 {
            let (mut bytes, mut count) = (0, 0);
            // SAFETY: sizing call writes only initialized stack outputs.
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
                status(result, "disk counter array size")?;
                return Ok(Vec::new());
            }
            let mut storage = vec![0_u64; (bytes as usize).div_ceil(size_of::<u64>())];
            let data = storage.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            // SAFETY: eight-byte aligned allocation is at least bytes bytes and lives through decoding.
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
            status(result, "disk counter array")?;
            if count as usize
                > storage.len() * size_of::<u64>() / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return Err("磁盘计数器数组长度无效".into());
            }
            // SAFETY: successful call initializes count native items within our aligned allocation.
            let items = unsafe { std::slice::from_raw_parts(data, count as usize) };
            let mut values = Vec::new();
            for item in items {
                let start = item.szName.0 as usize;
                let base = storage.as_ptr() as usize;
                let end = base + storage.len() * size_of::<u64>();
                if start < base || start >= end || !start.is_multiple_of(2) {
                    return Err("磁盘计数器名称超出缓冲区".into());
                }
                // SAFETY: validated aligned pointer lies within the live allocation.
                let name = unsafe { std::slice::from_raw_parts(item.szName.0, (end - start) / 2) };
                let length = name
                    .iter()
                    .position(|c| *c == 0)
                    .ok_or("磁盘计数器名称未终止")?;
                let idle_percent = if item.FmtValue.CStatus == 0
                    || item.FmtValue.CStatus == PDH_CSTATUS_NEW_DATA
                {
                    // SAFETY: PDH_FMT_DOUBLE requests this union field; status declares valid data.
                    Reading::Available(unsafe { item.FmtValue.Anonymous.doubleValue })
                } else {
                    Reading::Unavailable(pdh_error(item.FmtValue.CStatus, "PhysicalDisk instance"))
                };
                values.push(DiskIdleCounter {
                    instance: String::from_utf16_lossy(&name[..length]),
                    idle_percent,
                });
            }
            return Ok(values);
        }
        Err("磁盘设备持续变化；下次采样重试".into())
    }
}

struct Device(HANDLE);
impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: owns a successful CreateFile handle, closed once after synchronous queries.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn disk_identity(instance: &str) -> Result<String, SamplingError> {
    let number = instance
        .split_whitespace()
        .next()
        .ok_or("磁盘实例缺少设备序号")?
        .parse::<u32>()
        .map_err(|_| SamplingError::from("磁盘实例序号无效"))?;
    let path: Vec<_> = format!("\\\\.\\PhysicalDrive{number}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: no read/write access requested; Windows copies the terminated path. No disk data is changed.
    let device = Device(
        unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .map_err(|e| win_error("CreateFileW disk identity", &e))?,
    );
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut header = STORAGE_DESCRIPTOR_HEADER::default();
    let mut returned = 0;
    // SAFETY: input/output structures are correctly sized, initialized, and live for this synchronous read-only query.
    unsafe {
        DeviceIoControl(
            device.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const query).cast()),
            u32::try_from(size_of::<STORAGE_PROPERTY_QUERY>()).expect("query size"),
            Some((&raw mut header).cast()),
            u32::try_from(size_of::<STORAGE_DESCRIPTOR_HEADER>()).expect("header size"),
            Some(&raw mut returned),
            None,
        )
    }
    .map_err(|e| win_error("StorageDeviceProperty size", &e))?;
    let size = header.Size as usize;
    if returned as usize != size_of::<STORAGE_DESCRIPTOR_HEADER>()
        || !(size_of::<STORAGE_DEVICE_DESCRIPTOR>()..=1024 * 1024).contains(&size)
    {
        return Err("磁盘硬件描述长度无效".into());
    }
    let mut storage = vec![0_u64; size.div_ceil(size_of::<u64>())];
    // SAFETY: aligned buffer holds header.Size bytes; native call retains no pointers.
    unsafe {
        DeviceIoControl(
            device.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const query).cast()),
            u32::try_from(size_of::<STORAGE_PROPERTY_QUERY>()).expect("query size"),
            Some(storage.as_mut_ptr().cast()),
            header.Size,
            Some(&raw mut returned),
            None,
        )
    }
    .map_err(|e| win_error("StorageDeviceProperty", &e))?;
    if (returned as usize) < size_of::<STORAGE_DEVICE_DESCRIPTOR>() || returned as usize > size {
        return Err("磁盘硬件描述被截断".into());
    }
    // SAFETY: successful Windows call initialized the descriptor in our aligned buffer.
    let descriptor = unsafe { &*storage.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>() };
    // SAFETY: bytes cover only the initialized returned portion of the live allocation.
    let bytes =
        unsafe { std::slice::from_raw_parts(storage.as_ptr().cast::<u8>(), returned as usize) };
    let text = |offset: u32| -> Result<String, SamplingError> {
        if offset == 0 {
            return Ok(String::new());
        }
        let tail = bytes.get(offset as usize..).ok_or("磁盘标识偏移无效")?;
        let end = tail.iter().position(|b| *b == 0).ok_or("磁盘标识未终止")?;
        Ok(String::from_utf8_lossy(&tail[..end]).trim().to_owned())
    };
    let serial = text(descriptor.SerialNumberOffset)?;
    if serial.is_empty() {
        return Err("磁盘未提供稳定序列号；不能安全恢复命名设备，请使用 _Total".into());
    }
    // JSON preserves field boundaries even when a vendor string contains punctuation.
    Ok(serde_json::json!([
        descriptor.BusType.0,
        text(descriptor.VendorIdOffset)?,
        text(descriptor.ProductIdOffset)?,
        serial
    ])
    .to_string())
}
fn status(code: u32, operation: &str) -> Result<(), SamplingError> {
    if code == 0 {
        Ok(())
    } else {
        Err(pdh_error(code, operation))
    }
}
fn pdh_error(code: u32, operation: &str) -> SamplingError {
    SamplingError {
        message: format!("{operation}: PDH 0x{code:08X}"),
        windows_error: Some(i32::from_ne_bytes(code.to_ne_bytes())),
    }
}
fn win_error(operation: &str, error: &windows::core::Error) -> SamplingError {
    SamplingError {
        message: format!("{operation}: {error}"),
        windows_error: Some(error.code().0),
    }
}
