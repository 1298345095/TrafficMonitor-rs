//! Ordinary-permission physical memory monitoring.
#![allow(unsafe_code, reason = "audited Win32 memory query boundary")]

use std::mem::size_of;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryReading {
    Available { used_bytes: u64, total_bytes: u64 },
    Unavailable { error_code: i32 },
}

impl MemoryReading {
    #[must_use]
    pub fn display_text(self) -> String {
        match self {
            Self::Available {
                used_bytes,
                total_bytes,
            } if total_bytes > 0 => format!(
                "内存：{} MiB / {} MiB ({}%)",
                used_bytes / (1024 * 1024),
                total_bytes / (1024 * 1024),
                used_bytes.saturating_mul(100) / total_bytes
            ),
            Self::Available { .. } => "内存：不可用".to_owned(),
            Self::Unavailable { error_code } => format!("内存：不可用（错误 0x{error_code:08X}）"),
        }
    }

    #[must_use]
    pub fn sample() -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Win32 MEMORYSTATUSEX is 64 bytes"
        )]
        let length = size_of::<MEMORYSTATUSEX>() as u32;
        let mut status = MEMORYSTATUSEX {
            dwLength: length,
            ..Default::default()
        };
        // SAFETY: status has the required size and remains writable for this synchronous call.
        match unsafe { GlobalMemoryStatusEx(&raw mut status) } {
            Ok(()) => Self::Available {
                used_bytes: status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
                total_bytes: status.ullTotalPhys,
            },
            Err(error) => Self::Unavailable {
                error_code: error.code().0,
            },
        }
    }
}
