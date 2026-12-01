//! Desktop-owned daily traffic. Intervals belong to their observation's local date.
//! Native observations stay separate from confirmed legacy contributions.
#![allow(unsafe_code, reason = "audited local calendar query")]

use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fmt, io,
    path::{Path, PathBuf},
};
use windows::Win32::System::SystemInformation::GetLocalTime;

mod interval;
mod legacy;
pub(crate) mod owner;
mod recovery;
pub use interval::MeasuredTraffic;
pub use legacy::{LegacyHistoryImport, LegacyImportResult};
pub use owner::{HistoryEvent, HistorySnapshot};

pub const HISTORY_FILE: &str = "host-traffic.json";
pub const HISTORY_BACKUP_FILE: &str = "host-traffic.json.bak";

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

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() != 10 || text.as_bytes()[4] != b'-' || text.as_bytes()[7] != b'-' {
            return None;
        }
        Self::new(
            text.get(..4)?.parse().ok()?,
            text.get(5..7)?.parse().ok()?,
            text.get(8..)?.parse().ok()?,
        )
    }

    #[must_use]
    pub const fn year(self) -> u16 {
        self.year
    }
    #[must_use]
    pub const fn month(self) -> u16 {
        self.month
    }
    #[must_use]
    pub const fn day(self) -> u16 {
        self.day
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
    /// Old total-only records do not identify an upload/download split.
    pub unknown_direction_bytes: u64,
}
impl DailyTraffic {
    #[must_use]
    pub const fn total_bytes(&self) -> u64 {
        self.upload_bytes + self.download_bytes + self.unknown_direction_bytes
    }

    #[must_use]
    pub const fn directional_complete(&self) -> bool {
        self.unknown_direction_bytes == 0
    }
}

pub struct HistoryRecorder {
    path: PathBuf,
    days: BTreeMap<LocalDate, DailyTraffic>,
    imported: Option<LegacyHistoryImport>,
    last_sequence: u64,
    dirty: bool,
    recovery_status: Option<String>,
}

impl HistoryRecorder {
    /// Loads committed history, recovering a missing/damaged file from a valid previous save.
    /// Damaged bytes are retained separately; unsupported versions are never rolled back.
    /// # Errors
    /// Returns the path and read/format error; callers should retain and display it.
    pub fn open(root: &Path) -> io::Result<Self> {
        let path = root.join(HISTORY_FILE);
        let loaded = recovery::load(&path).map_err(|error| at_path(&path, error))?;
        Ok(Self {
            path,
            days: loaded.days,
            imported: loaded.imported,
            last_sequence: 0,
            dirty: false,
            recovery_status: loaded.notice,
        })
    }

    /// Recovery remains visible for this run, including the preserved damaged-file path.
    #[must_use]
    pub fn recovery_status(&self) -> Option<&str> {
        self.recovery_status.as_deref()
    }

    /// Records each validated interval once. Reads and view visibility cannot add traffic.
    /// Intervals crossing midnight belong to the local date at the interval's end;
    /// no unobserved within-interval transfer timing is inferred.
    /// `None` retries pending writes without adding another interval or calendar day.
    /// # Errors
    /// A failed save keeps pending bytes in memory for retry and preserves the prior file.
    pub fn observe(
        &mut self,
        interval: impl Into<Option<MeasuredTraffic>>,
        date: LocalDate,
    ) -> io::Result<()> {
        if let Some(interval) = interval.into() {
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
                    .and_then(|total| {
                        self.imported
                            .as_ref()
                            .and_then(|imported| imported.rows.get(&date))
                            .map_or(Some(total), |day| total.checked_add(day.total_bytes()))
                    })
                    .ok_or_else(|| invalid("combined byte total overflow"))?;
                self.days.insert(
                    date,
                    DailyTraffic {
                        date,
                        upload_bytes,
                        download_bytes,
                        unknown_direction_bytes: 0,
                    },
                );
                self.last_sequence = interval.sequence;
                self.dirty = true;
            }
        }
        self.save()
    }

    #[must_use]
    #[allow(
        clippy::missing_panics_doc,
        reason = "all contributions and native updates validate combined totals before mutation"
    )]
    pub fn rows(&self) -> Vec<DailyTraffic> {
        merged_days(&self.days, self.imported.as_ref())
            .expect("validated history totals")
            .into_values()
            .rev()
            .collect()
    }

    /// Persisted provenance and range of the current legacy contribution.
    #[must_use]
    pub fn import_summary(&self) -> Option<String> {
        self.imported.as_ref().map(LegacyHistoryImport::summary)
    }

    /// Retries pending data without adding another measured interval.
    /// # Errors
    /// Returns a path-specific write/flush/replace error.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let rows: Vec<_> = self.days.values().map(|day| json!({"date":day.date.to_string(), "upload_bytes":day.upload_bytes, "download_bytes":day.download_bytes})).collect();
        let bytes = serde_json::to_vec_pretty(&json!({"version":1,"unit":"bytes","date_semantics":"interval-end-local-date","native_days":rows,"legacy_import":self.imported.as_ref().map(LegacyHistoryImport::encode)})).map_err(io::Error::other)?;
        recovery::save(&self.path, &bytes).map_err(|error| at_path(&self.path, error))?;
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

/// Extracts the original filesystem error through a path-specific history error.
#[must_use]
pub fn windows_error(error: &io::Error) -> Option<i32> {
    error
        .raw_os_error()
        .or_else(|| windows_error(&error.get_ref()?.downcast_ref::<HistoryFileError>()?.source))
}

pub(crate) fn at_path(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        HistoryFileError {
            path: path.to_owned(),
            source: error,
        },
    )
}
type HistoryDays = BTreeMap<LocalDate, DailyTraffic>;
fn decode(bytes: &[u8]) -> io::Result<(HistoryDays, Option<LegacyHistoryImport>)> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|error| invalid(&error.to_string()))?;
    let version = value["version"]
        .as_u64()
        .ok_or_else(|| invalid("missing history version"))?;
    if version != 1
        || value["unit"] != "bytes"
        || value["date_semantics"] != "interval-end-local-date"
    {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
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
                    unknown_direction_bytes: 0,
                },
            )
            .is_some()
        {
            return Err(invalid("duplicate local date"));
        }
    }
    let imported = if value["legacy_import"].is_null() {
        None
    } else {
        Some(LegacyHistoryImport::decode(&value["legacy_import"])?)
    };
    merged_days(&days, imported.as_ref())?;
    Ok((days, imported))
}

fn add_day(days: &mut HistoryDays, row: &DailyTraffic) -> io::Result<()> {
    let previous = days.get(&row.date);
    let upload_bytes = previous
        .map_or(0, |day| day.upload_bytes)
        .checked_add(row.upload_bytes)
        .ok_or_else(|| invalid("upload byte total overflow"))?;
    let download_bytes = previous
        .map_or(0, |day| day.download_bytes)
        .checked_add(row.download_bytes)
        .ok_or_else(|| invalid("download byte total overflow"))?;
    let unknown_direction_bytes = previous
        .map_or(0, |day| day.unknown_direction_bytes)
        .checked_add(row.unknown_direction_bytes)
        .ok_or_else(|| invalid("unknown-direction byte total overflow"))?;
    upload_bytes
        .checked_add(download_bytes)
        .and_then(|total| total.checked_add(unknown_direction_bytes))
        .ok_or_else(|| invalid("combined byte total overflow"))?;
    days.insert(
        row.date,
        DailyTraffic {
            date: row.date,
            upload_bytes,
            download_bytes,
            unknown_direction_bytes,
        },
    );
    Ok(())
}

fn merged_days(
    native: &HistoryDays,
    imported: Option<&LegacyHistoryImport>,
) -> io::Result<HistoryDays> {
    let mut days = native.clone();
    if let Some(imported) = imported {
        for row in imported.rows() {
            add_day(&mut days, &row)?;
        }
    }
    Ok(days)
}

impl HistoryRecorder {
    /// Replaces the single legacy snapshot, retaining all native intervals. Identical
    /// dated contributions (including copies at other paths) are already imported.
    /// The history owner serializes imports with observations through this recorder.
    /// # Errors
    /// Validation or persistence failure leaves both the previous contribution and receipt intact.
    pub fn import_legacy(
        &mut self,
        import: &LegacyHistoryImport,
    ) -> io::Result<LegacyImportResult> {
        if self
            .imported
            .as_ref()
            .is_some_and(|previous| previous.rows == import.rows)
        {
            return Ok(LegacyImportResult {
                changed: false,
                summary: crate::localization::format(
                    "ui.identical_data_was_already_imported_no_duplicate_accumulation",
                    &[&import.summary()],
                ),
            });
        }
        merged_days(&self.days, Some(import)).map_err(|error| at_path(&self.path, error))?;
        let previous = self.imported.replace(import.clone());
        let was_dirty = self.dirty;
        self.dirty = true;
        if let Err(error) = self.save() {
            self.imported = previous;
            self.dirty = was_dirty;
            return Err(error);
        }
        Ok(LegacyImportResult {
            changed: true,
            summary: crate::localization::format(
                "ui.import_succeeded_the_previous_original_snapshot_was_replaced_and_native_totals_were_reta",
                &[&import.summary()],
            ),
        })
    }
}
