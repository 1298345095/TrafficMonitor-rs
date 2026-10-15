//! Desktop-owned daily traffic. Intervals belong to their observation's local date.
//! Native history stays separate from future imported contributions.
#![allow(unsafe_code, reason = "audited local calendar query")]

use crate::monitor::BaseSnapshot;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fmt,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use windows::Win32::System::SystemInformation::GetLocalTime;

pub const HISTORY_FILE: &str = "host-traffic.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalDate {
    year: u16,
    month: u16,
    day: u16,
}

impl LocalDate {
    #[must_use]
    pub fn new(year: u16, month: u16, day: u16) -> Option<Self> {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let maximum = match month {
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            _ => return None,
        };
        (year > 0 && year <= 9999 && day > 0 && day <= maximum).then_some(Self { year, month, day })
    }

    #[must_use]
    pub fn now() -> Self {
        // SAFETY: this call returns the current local SYSTEMTIME by value.
        let time = unsafe { GetLocalTime() };
        Self {
            year: time.wYear,
            month: time.wMonth,
            day: time.wDay,
        }
    }

    fn parse(text: &str) -> Option<Self> {
        if text.len() != 10 || text.as_bytes()[4] != b'-' || text.as_bytes()[7] != b'-' {
            return None;
        }
        Self::new(
            text.get(..4)?.parse().ok()?,
            text.get(5..7)?.parse().ok()?,
            text.get(8..)?.parse().ok()?,
        )
    }
}

impl fmt::Display for LocalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyTraffic {
    pub date: LocalDate,
    pub upload_bytes: u64,
    pub download_bytes: u64,
}
impl DailyTraffic {
    #[must_use]
    pub const fn total_bytes(&self) -> u64 {
        self.upload_bytes + self.download_bytes
    }
}

pub struct HistoryRecorder {
    path: PathBuf,
    days: BTreeMap<LocalDate, DailyTraffic>,
    last_sequence: u64,
    dirty: bool,
}

impl HistoryRecorder {
    /// Loads only this application's native history. Invalid data is never overwritten.
    /// # Errors
    /// Returns the path and read/format error; callers should retain and display it.
    pub fn open(root: &Path) -> io::Result<Self> {
        let path = root.join(HISTORY_FILE);
        let days = match fs::read(&path) {
            Ok(bytes) => decode(&bytes).map_err(|error| at_path(&path, error))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => return Err(at_path(&path, error)),
        };
        Ok(Self {
            path,
            days,
            last_sequence: 0,
            dirty: false,
        })
    }

    /// Records each validated interval once. Reads and view visibility cannot add traffic.
    /// Intervals crossing midnight belong to the local date at the interval's end;
    /// no unobserved within-interval transfer timing is inferred.
    /// # Errors
    /// A failed save keeps pending bytes in memory for retry and preserves the prior file.
    pub fn observe(&mut self, snapshot: &BaseSnapshot, date: LocalDate) -> io::Result<()> {
        if let Some(interval) = snapshot.measured_traffic {
            if interval.sequence > self.last_sequence {
                let previous = self.days.get(&date);
                let upload_bytes = previous
                    .map_or(0, |day| day.upload_bytes)
                    .checked_add(interval.upload_bytes)
                    .ok_or_else(|| invalid("upload byte total overflow"))?;
                let download_bytes = previous
                    .map_or(0, |day| day.download_bytes)
                    .checked_add(interval.download_bytes)
                    .ok_or_else(|| invalid("download byte total overflow"))?;
                upload_bytes
                    .checked_add(download_bytes)
                    .ok_or_else(|| invalid("combined byte total overflow"))?;
                self.days.insert(
                    date,
                    DailyTraffic {
                        date,
                        upload_bytes,
                        download_bytes,
                    },
                );
                self.last_sequence = interval.sequence;
                self.dirty = true;
            }
        }
        self.save()
    }

    #[must_use]
    pub fn rows(&self) -> Vec<DailyTraffic> {
        self.days.values().rev().cloned().collect()
    }

    /// Retries pending data without adding another measured interval.
    /// # Errors
    /// Returns a path-specific write/flush/replace error.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let rows: Vec<_> = self.days.values().map(|day| json!({"date":day.date.to_string(), "upload_bytes":day.upload_bytes, "download_bytes":day.download_bytes})).collect();
        let bytes = serde_json::to_vec_pretty(&json!({"version":1,"unit":"bytes","date_semantics":"interval-end-local-date","native_days":rows})).map_err(io::Error::other)?;
        let temporary = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        let result = (|| {
            let mut file = File::create(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(at_path(&self.path, error));
        }
        self.dirty = false;
        Ok(())
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
#[derive(Debug)]
struct HistoryFileError {
    path: PathBuf,
    source: io::Error,
}

impl fmt::Display for HistoryFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.source)
    }
}

impl std::error::Error for HistoryFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

pub(crate) fn windows_error(error: &io::Error) -> Option<i32> {
    error.raw_os_error().or_else(|| {
        error
            .get_ref()?
            .downcast_ref::<HistoryFileError>()?
            .source
            .raw_os_error()
    })
}

fn at_path(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        HistoryFileError {
            path: path.to_owned(),
            source: error,
        },
    )
}
fn decode(bytes: &[u8]) -> io::Result<BTreeMap<LocalDate, DailyTraffic>> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|error| invalid(&error.to_string()))?;
    if value["version"] != 1
        || value["unit"] != "bytes"
        || value["date_semantics"] != "interval-end-local-date"
    {
        return Err(invalid(
            "unsupported history version, unit or date semantics",
        ));
    }
    let rows = value["native_days"]
        .as_array()
        .ok_or_else(|| invalid("native_days must be an array"))?;
    let mut days = BTreeMap::new();
    for row in rows {
        let date = row["date"]
            .as_str()
            .and_then(LocalDate::parse)
            .ok_or_else(|| invalid("invalid local calendar date"))?;
        let upload_bytes = row["upload_bytes"]
            .as_u64()
            .ok_or_else(|| invalid("invalid upload_bytes"))?;
        let download_bytes = row["download_bytes"]
            .as_u64()
            .ok_or_else(|| invalid("invalid download_bytes"))?;
        upload_bytes
            .checked_add(download_bytes)
            .ok_or_else(|| invalid("combined byte total overflow"))?;
        if days
            .insert(
                date,
                DailyTraffic {
                    date,
                    upload_bytes,
                    download_bytes,
                },
            )
            .is_some()
        {
            return Err(invalid("duplicate local date"));
        }
    }
    Ok(days)
}
