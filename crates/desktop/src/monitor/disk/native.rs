use super::{DiskCounters, DiskDevice, DiskIdleCounter};
use crate::monitor::{Reading, SamplingError, pdh::CounterQuery};
use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use windows::Win32::{
    Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    },
    System::{
        IO::DeviceIoControl,
        Ioctl::{
            IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DESCRIPTOR_HEADER,
            STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY, StorageDeviceProperty,
        },
    },
};
use windows_core::Owned;
use windows_strings::PCWSTR;

const COUNTER_PATH: &str = r"\PhysicalDisk(*)\% Idle Time";

/// Thread-owned, ordinary-permission read-only PDH/storage queries.
pub struct SystemDiskCounters {
    query: Option<CounterQuery>,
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
            return match CounterQuery::open(COUNTER_PATH) {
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
        match query.sample_instances(|instance, idle_percent| {
            Some(DiskIdleCounter {
                instance,
                idle_percent,
            })
        }) {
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
    let device = unsafe {
        Owned::new(
            CreateFileW(
                PCWSTR(path.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
            .map_err(|e| win_error("CreateFileW disk identity", &e))?,
        )
    };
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
            *device,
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
            *device,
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
fn win_error(operation: &str, error: &windows_result::Error) -> SamplingError {
    SamplingError {
        message: format!("{operation}: {error}"),
        windows_error: Some(error.code().0),
    }
}
