//! Desktop-owned process traffic history, aggregated by the reference product's process name.
//! An accepted interval belongs wholly to its end's local date; gaps never create traffic.
use crate::{
    history::LocalDate,
    process_details::{ProcessDetailsRow, ProcessSort},
    process_monitor::{CaptureState, ProcessSnapshot},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
mod worker;
pub(crate) use worker::ProcessHistoryAdmission;
pub use worker::{HistoryDiagnostic, ProcessHistoryHandle, ProcessHistoryView};

pub const HISTORY_FILE: &str = "process-traffic.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistoryRange {
    #[default]
    Today,
    Yesterday,
    Last3Days,
    Last7Days,
    Last30Days,
}
impl HistoryRange {
    pub const ALL: [Self; 5] = [
        Self::Today,
        Self::Yesterday,
        Self::Last3Days,
        Self::Last7Days,
        Self::Last30Days,
    ];
    fn days(self) -> usize {
        match self {
            Self::Today | Self::Yesterday => 1,
            Self::Last3Days => 3,
            Self::Last7Days => 7,
            Self::Last30Days => 30,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct HistoryTime {
    pub date: LocalDate,
    pub elapsed_seconds: u64,
    /// Complete local day lengths, newest first. This keeps DST and unsampled days in the divisor.
    pub previous_day_seconds: [u64; 29],
}
impl HistoryTime {
    /// Converts only the interval end's date; admission does not need average-rate divisors.
    /// # Errors
    /// Reports timestamps Windows cannot convert to a local date.
    pub fn date_from_unix_ms(timestamp: u64) -> io::Result<LocalDate> {
        local_timestamp(timestamp).map(|(_, date)| date)
    }
    /// Converts an observation's UTC timestamp using Windows' current local calendar rules.
    /// # Errors
    /// Reports timestamps or local calendar boundaries Windows cannot convert.
    pub fn from_unix_ms(timestamp: u64) -> io::Result<Self> {
        Self::with_previous_days(timestamp, 29)
    }
    fn with_previous_days(timestamp: u64, previous_days: usize) -> io::Result<Self> {
        let (ticks, date) = local_timestamp(timestamp)?;
        let mut end = midnight_ticks(date)?;
        let elapsed_seconds = ticks.saturating_sub(end) / 10_000_000;
        let mut previous_day_seconds = [0; 29];
        let mut day = date;
        for seconds in &mut previous_day_seconds[..previous_days] {
            day = previous_date(day);
            let start = midnight_ticks(day)?;
            *seconds = end
                .checked_sub(start)
                .ok_or_else(|| io::Error::other("reversed local day"))?
                / 10_000_000;
            end = start;
        }
        Ok(Self {
            date,
            elapsed_seconds,
            previous_day_seconds,
        })
    }
    /// # Errors
    /// Reports clock or local calendar conversion failures.
    pub fn now() -> io::Result<Self> {
        Self::from_unix_ms(now_unix_ms()?)
    }
    fn for_range(timestamp: u64, range: HistoryRange) -> io::Result<Self> {
        Self::with_previous_days(
            timestamp,
            if range == HistoryRange::Yesterday {
                1
            } else {
                range.days() - 1
            },
        )
    }
    fn seconds(self, range: HistoryRange) -> u64 {
        if range == HistoryRange::Yesterday {
            self.previous_day_seconds[0]
        } else {
            self.elapsed_seconds
                + self.previous_day_seconds[..range.days() - 1]
                    .iter()
                    .sum::<u64>()
        }
        .max(1)
    }
}

fn now_unix_ms() -> io::Result<u64> {
    let milliseconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis();
    u64::try_from(milliseconds).map_err(io::Error::other)
}

#[allow(
    unsafe_code,
    reason = "initialized synchronous Windows calendar conversions"
)]
fn local_timestamp(timestamp: u64) -> io::Result<(u64, LocalDate)> {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx},
    };
    let ticks = timestamp
        .checked_mul(10_000)
        .and_then(|value| value.checked_add(116_444_736_000_000_000))
        .ok_or_else(|| io::Error::other("timestamp overflow"))?;
    let bytes = ticks.to_le_bytes();
    let file = FILETIME {
        dwLowDateTime: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        dwHighDateTime: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // SAFETY: all input/output pointers are initialized, disjoint and live for these calls.
    unsafe {
        FileTimeToSystemTime(&raw const file, &raw mut utc).map_err(io::Error::other)?;
        SystemTimeToTzSpecificLocalTimeEx(None, &raw const utc, &raw mut local)
            .map_err(io::Error::other)?;
    }
    let date = LocalDate::new(local.wYear, local.wMonth, local.wDay)
        .ok_or_else(|| io::Error::other("invalid local date"))?;
    Ok((ticks, date))
}

#[allow(
    unsafe_code,
    reason = "initialized synchronous Windows local-midnight conversion"
)]
fn midnight_ticks(date: LocalDate) -> io::Result<u64> {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTimeEx},
    };
    let local = SYSTEMTIME {
        wYear: date.year(),
        wMonth: date.month(),
        wDay: date.day(),
        ..Default::default()
    };
    let mut utc = SYSTEMTIME::default();
    let mut file = FILETIME::default();
    // SAFETY: all pointers refer to initialized, distinct stack values for each synchronous call.
    unsafe {
        TzSpecificLocalTimeToSystemTimeEx(None, &raw const local, &raw mut utc)
            .map_err(io::Error::other)?;
        SystemTimeToFileTime(&raw const utc, &raw mut file).map_err(io::Error::other)?;
    }
    Ok((u64::from(file.dwHighDateTime) << 32) | u64::from(file.dwLowDateTime))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Totals {
    pub(crate) upload: u64,
    pub(crate) download: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Stored {
    version: u32,
    unit: String,
    date_semantics: String,
    days: BTreeMap<String, BTreeMap<String, Totals>>,
    sessions: BTreeMap<u64, u64>,
    #[serde(default)]
    imported: Option<crate::process_import::ProcessHistoryImport>,
}
impl Default for Stored {
    fn default() -> Self {
        Self {
            version: 1,
            unit: "bytes".into(),
            date_semantics: "interval-end-local-date".into(),
            days: BTreeMap::new(),
            sessions: BTreeMap::new(),
            imported: None,
        }
    }
}
pub struct ProcessHistory {
    path: PathBuf,
    data: Stored,
    dirty: bool,
    revision: u64,
    #[cfg(test)]
    save_observer: Option<Box<dyn FnMut(bool) + Send>>,
}
struct HistoryTotal {
    name: String,
    upload: u128,
    download: u128,
}
impl ProcessHistory {
    /// Replaces the single legacy contribution and its exact source receipt together.
    /// Native observations and session deduplication are never replaced.
    /// # Errors
    /// A failed write retains the pending snapshot for retry; the previous file is preserved.
    pub fn import(
        &mut self,
        import: &crate::process_import::ProcessHistoryImport,
    ) -> io::Result<()> {
        if self.data.imported.as_ref().map(|previous| &previous.days) != Some(&import.days) {
            self.revision = self.revision.wrapping_add(1);
        }
        self.data.imported = Some(import.clone());
        self.dirty = true;
        self.save()
    }
    /// # Errors
    /// Invalid or unreadable existing history is retained and reported with its path.
    pub fn open(root: &Path) -> io::Result<Self> {
        let path = root.join(HISTORY_FILE);
        let data = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Stored>(&bytes).map_err(|e| {
                crate::history::at_path(&path, io::Error::new(io::ErrorKind::InvalidData, e))
            })?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Stored::default(),
            Err(e) => return Err(crate::history::at_path(&path, e)),
        };
        if data.version != 1
            || data.unit != "bytes"
            || data.date_semantics != "interval-end-local-date"
            || data
                .days
                .keys()
                .any(|date| LocalDate::parse(date).is_none())
            || data.imported.as_ref().is_some_and(|import| {
                import
                    .days
                    .keys()
                    .any(|date| LocalDate::parse(date).is_none())
            })
        {
            return Err(at_path(
                &path,
                "invalid process history version, unit, date semantics or date",
            ));
        }
        Ok(Self {
            path,
            data,
            dirty: false,
            revision: 0,
            #[cfg(test)]
            save_observer: None,
        })
    }
    /// Consumes a completed measured interval once, independently of any view.
    /// # Errors
    /// Overflow or save failure is reported; failed saves keep pending data for retry.
    pub fn observe(&mut self, snapshot: &ProcessSnapshot, time: HistoryTime) -> io::Result<()> {
        self.observe_date(snapshot, time.date)
    }
    pub(crate) fn observe_date(
        &mut self,
        snapshot: &ProcessSnapshot,
        date: LocalDate,
    ) -> io::Result<()> {
        self.record_date(snapshot, date)?;
        self.save()
    }
    /// The worker may combine adjacent queued intervals before calling `save`.
    /// Each interval still updates its own date and session watermark atomically.
    fn record_date(&mut self, snapshot: &ProcessSnapshot, date: LocalDate) -> io::Result<()> {
        if snapshot.state == CaptureState::Available
            && snapshot.interval_ns > 0
            && snapshot.sequence
                > self
                    .data
                    .sessions
                    .get(&snapshot.session_id)
                    .copied()
                    .unwrap_or(0)
        {
            let mut day = self
                .data
                .days
                .get(&date.to_string())
                .cloned()
                .unwrap_or_default();
            let mut changed = false;
            for process in &snapshot.processes {
                changed |= process.upload_bytes != 0
                    || process.download_bytes != 0
                    || !day.contains_key(&process.identity.name);
                let total = day.entry(process.identity.name.clone()).or_default();
                total.upload = total
                    .upload
                    .checked_add(process.upload_bytes)
                    .ok_or_else(|| at_path(&self.path, "upload byte total overflow"))?;
                total.download = total
                    .download
                    .checked_add(process.download_bytes)
                    .ok_or_else(|| at_path(&self.path, "download byte total overflow"))?;
            }
            self.data.days.insert(date.to_string(), day);
            self.data
                .sessions
                .insert(snapshot.session_id, snapshot.sequence);
            self.dirty = true;
            if changed {
                self.revision = self.revision.wrapping_add(1);
            }
        }
        Ok(())
    }
    /// Retries a pending save without adding traffic.
    /// # Errors
    /// Reports the target path and write/flush/replace failure.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let temporary = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        let result = (|| {
            let bytes = serde_json::to_vec(&self.data)?;
            let mut file = fs::File::create(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            #[cfg(test)]
            if let Some(observer) = &mut self.save_observer {
                observer(false);
            }
            return Err(crate::history::at_path(&self.path, error));
        }
        self.dirty = false;
        #[cfg(test)]
        if let Some(observer) = &mut self.save_observer {
            observer(true);
        }
        Ok(())
    }
    #[must_use]
    pub fn rows(
        &self,
        range: HistoryRange,
        time: HistoryTime,
        sort: ProcessSort,
        descending: bool,
    ) -> Vec<ProcessDetailsRow> {
        project_rows(
            &self.totals(range, time.date),
            time.seconds(range),
            sort,
            descending,
        )
    }
    fn totals(&self, range: HistoryRange, date: LocalDate) -> Vec<HistoryTotal> {
        let end = if range == HistoryRange::Yesterday {
            previous_date(date)
        } else {
            date
        };
        let mut start = end;
        for _ in 1..range.days() {
            start = previous_date(start);
        }
        let mut totals: BTreeMap<String, (u128, u128)> = BTreeMap::new();
        for (_, day) in self
            .data
            .days
            .range(start.to_string()..=end.to_string())
            .chain(
                self.data
                    .imported
                    .iter()
                    .flat_map(|import| import.days.range(start.to_string()..=end.to_string())),
            )
        {
            for (name, value) in day {
                let total = totals.entry(name.clone()).or_default();
                total.0 += u128::from(value.upload);
                total.1 += u128::from(value.download);
            }
        }
        totals
            .into_iter()
            .map(|(name, total)| HistoryTotal {
                name,
                upload: total.0,
                download: total.1,
            })
            .collect()
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "display average rates are approximate"
)]
fn project_rows(
    totals: &[HistoryTotal],
    seconds: u64,
    sort: ProcessSort,
    descending: bool,
) -> Vec<ProcessDetailsRow> {
    let mut rows: Vec<_> = totals
        .iter()
        .map(|total| ProcessDetailsRow {
            identity: None,
            name: total.name.clone(),
            group: false,
            child: false,
            count: 1,
            upload_rate: Some(total.upload as f64 / seconds as f64),
            download_rate: Some(total.download as f64 / seconds as f64),
            upload_total: u64::try_from(total.upload).unwrap_or(u64::MAX),
            download_total: u64::try_from(total.download).unwrap_or(u64::MAX),
            active: false,
            connection_count: None,
        })
        .collect();
    rows.sort_by(|a, b| {
        let order = match sort {
            ProcessSort::Upload => a
                .upload_rate
                .unwrap_or(-1.0)
                .total_cmp(&b.upload_rate.unwrap_or(-1.0)),
            ProcessSort::Download => a
                .download_rate
                .unwrap_or(-1.0)
                .total_cmp(&b.download_rate.unwrap_or(-1.0)),
            ProcessSort::UploadTotal => a.upload_total.cmp(&b.upload_total),
            ProcessSort::DownloadTotal => a.download_total.cmp(&b.download_total),
            _ => a.name.cmp(&b.name),
        }
        .then_with(|| a.name.cmp(&b.name));
        if descending { order.reverse() } else { order }
    });
    rows
}
fn at_path(path: &Path, error: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("{}: {error}", path.display()))
}
fn previous_date(date: LocalDate) -> LocalDate {
    if date.day() > 1 {
        return LocalDate::new(date.year(), date.month(), date.day() - 1).expect("previous day");
    }
    let (year, month) = if date.month() == 1 {
        (date.year().saturating_sub(1).max(1), 12)
    } else {
        (date.year(), date.month() - 1)
    };
    (28..=31)
        .rev()
        .find_map(|day| LocalDate::new(year, month, day))
        .expect("previous month")
}

#[cfg(test)]
mod tests {
    use super::{HistoryRange, HistoryTime, LocalDate, midnight_ticks, previous_date};

    #[test]
    fn admission_date_preserves_local_midnight_and_month_boundaries() {
        for date in [
            LocalDate::new(2026, 1, 1).unwrap(),
            LocalDate::new(2026, 3, 1).unwrap(),
            LocalDate::new(2026, 11, 1).unwrap(),
        ] {
            let midnight = (midnight_ticks(date).unwrap() - 116_444_736_000_000_000) / 10_000;
            assert_eq!(HistoryTime::date_from_unix_ms(midnight).unwrap(), date);
            assert_eq!(
                HistoryTime::date_from_unix_ms(midnight - 1).unwrap(),
                previous_date(date)
            );
            assert_eq!(HistoryTime::date_from_unix_ms(midnight + 1).unwrap(), date);
        }
        assert!(HistoryTime::date_from_unix_ms(u64::MAX).is_err());
    }

    #[test]
    fn query_calendar_computes_only_days_required_by_its_range() {
        let timestamp = 1_792_800_000_000;
        let complete = HistoryTime::from_unix_ms(timestamp).unwrap();
        for range in HistoryRange::ALL {
            let narrow = HistoryTime::for_range(timestamp, range).unwrap();
            assert_eq!(narrow.date, complete.date);
            assert_eq!(narrow.seconds(range), complete.seconds(range));
            let days = if range == HistoryRange::Yesterday {
                1
            } else {
                range.days() - 1
            };
            assert_eq!(
                narrow.previous_day_seconds[..days],
                complete.previous_day_seconds[..days]
            );
            assert!(
                narrow.previous_day_seconds[days..]
                    .iter()
                    .all(|seconds| *seconds == 0)
            );
        }
    }
}
