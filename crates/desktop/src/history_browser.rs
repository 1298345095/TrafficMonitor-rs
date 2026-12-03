//! Read-only views of the recorder's daily data. No view can record an interval.

use crate::history::{DailyTraffic, HistorySnapshot, LocalDate};
use serde_json::json;
use std::{collections::BTreeMap, io, path::Path, sync::Arc};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grouping {
    #[default]
    Day,
    Week,
    Month,
    Quarter,
    Year,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortColumn {
    #[default]
    Date,
    Upload,
    Download,
    Total,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarScale {
    #[default]
    Linear,
    Logarithmic,
}
impl BarScale {
    pub const ALL: [Self; 2] = [Self::Linear, Self::Logarithmic];

    /// Visual fraction of the query's largest total; byte totals remain exact integers.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "only the normalized display width uses floating point"
    )]
    pub fn fraction(self, bytes: u128, maximum: u128) -> f64 {
        if maximum == 0 || bytes == 0 {
            return 0.0;
        }
        let value = bytes.min(maximum) as f64;
        let maximum = maximum as f64;
        match self {
            Self::Linear => value / maximum,
            Self::Logarithmic => value.ln_1p() / maximum.ln_1p(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    Bytes,
    KiB,
    MiB,
    GiB,
    #[default]
    Automatic,
}
impl Unit {
    pub const ALL: [Self; 5] = [
        Self::Automatic,
        Self::Bytes,
        Self::KiB,
        Self::MiB,
        Self::GiB,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => crate::localization::text("ui.auto"),
            Self::Bytes => crate::localization::text("ui.bytes_b"),
            Self::KiB => "KiB",
            Self::MiB => "MiB",
            Self::GiB => "GiB",
        }
    }

    #[must_use]
    pub fn format(self, value: Option<u128>) -> String {
        let Some(value) = value else {
            return crate::localization::text("ui.unknown").into();
        };
        let (divisor, suffix) = match self {
            Self::Bytes => (1, "B"),
            Self::KiB => (1024, "KiB"),
            Self::MiB => (1_048_576, "MiB"),
            Self::GiB => (1_073_741_824, "GiB"),
            Self::Automatic => {
                const SUFFIXES: [&str; 9] =
                    ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB", "ZiB", "YiB"];
                const UNIT_BASE: u128 = 1024;
                let mut divisor = 1;
                let mut index = 0;
                while index + 1 < SUFFIXES.len() && value / divisor >= UNIT_BASE {
                    divisor *= UNIT_BASE;
                    index += 1;
                }
                (divisor, SUFFIXES[index])
            }
        };
        if divisor == 1 {
            return format!("{value} {suffix}");
        }
        let fraction = (value % divisor) * 100 / divisor;
        format!("{}.{fraction:02} {suffix}", value / divisor)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserQuery {
    pub start: LocalDate,
    pub end: LocalDate,
    pub grouping: Grouping,
    pub sort: SortColumn,
    pub descending: bool,
    pub sunday_first: bool,
}
impl BrowserQuery {
    #[must_use]
    pub const fn range(start: LocalDate, end: LocalDate) -> Self {
        Self {
            start,
            end,
            grouping: Grouping::Day,
            sort: SortColumn::Date,
            descending: true,
            sunday_first: true,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrafficSummary {
    pub upload_bytes: Option<u128>,
    pub download_bytes: Option<u128>,
    pub total_bytes: u128,
    pub recorded_days: usize,
}
impl TrafficSummary {
    fn empty() -> Self {
        Self {
            upload_bytes: Some(0),
            download_bytes: Some(0),
            ..Self::default()
        }
    }
    fn add(&mut self, day: &DailyTraffic) {
        self.upload_bytes = self
            .upload_bytes
            .map(|value| value + u128::from(day.upload_bytes));
        self.download_bytes = self
            .download_bytes
            .map(|value| value + u128::from(day.download_bytes));
        self.total_bytes += u128::from(day.total_bytes());
        self.recorded_days += 1;
        if !day.directional_complete() {
            self.upload_bytes = None;
            self.download_bytes = None;
        }
    }
    #[must_use]
    pub fn text(&self, unit: Unit) -> String {
        crate::localization::format(
            "ui.upload_download_total_recorded_dates",
            &[
                &unit.format(self.upload_bytes),
                &unit.format(self.download_bytes),
                &unit.format(Some(self.total_bytes)),
                &self.recorded_days.to_string(),
            ],
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserRow {
    pub label: String,
    pub traffic: TrafficSummary,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserResult {
    pub rows: Vec<BrowserRow>,
    pub summary: TrafficSummary,
}
impl BrowserResult {
    fn sort(&mut self, query: &BrowserQuery) {
        self.rows.sort_by(|left, right| {
            let order = match query.sort {
                SortColumn::Date => left.label.cmp(&right.label),
                SortColumn::Upload => left.traffic.upload_bytes.cmp(&right.traffic.upload_bytes),
                SortColumn::Download => left
                    .traffic
                    .download_bytes
                    .cmp(&right.traffic.download_bytes),
                SortColumn::Total => left.traffic.total_bytes.cmp(&right.traffic.total_bytes),
            }
            .then_with(|| left.label.cmp(&right.label));
            if query.descending {
                order.reverse()
            } else {
                order
            }
        });
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarDay {
    pub date: LocalDate,
    pub traffic: Option<TrafficSummary>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarMonth {
    pub days: Vec<CalendarDay>,
    pub first_weekday: u16,
    pub summary: TrafficSummary,
}
impl CalendarMonth {
    #[must_use]
    pub fn into_result(self, query: &BrowserQuery) -> BrowserResult {
        let mut result = BrowserResult {
            rows: self
                .days
                .into_iter()
                .map(|day| BrowserRow {
                    label: day.date.to_string(),
                    traffic: day.traffic.unwrap_or_default(),
                })
                .collect(),
            summary: self.summary,
        };
        result.sort(query);
        result
    }
}

pub struct HistoryBrowser {
    rows: HistoryRows,
    days: BTreeMap<LocalDate, usize>,
}
enum HistoryRows {
    Owned(Vec<DailyTraffic>),
    Shared(Arc<HistorySnapshot>),
}
impl HistoryRows {
    fn as_slice(&self) -> &[DailyTraffic] {
        match self {
            Self::Owned(rows) => rows,
            Self::Shared(snapshot) => &snapshot.rows,
        }
    }
}
impl HistoryBrowser {
    #[must_use]
    pub fn new(rows: Vec<DailyTraffic>) -> Self {
        Self::from_rows(HistoryRows::Owned(rows))
    }
    /// Shares a published input without copying its daily rows on the UI thread.
    #[must_use]
    pub fn from_snapshot(snapshot: Arc<HistorySnapshot>) -> Self {
        Self::from_rows(HistoryRows::Shared(snapshot))
    }
    fn from_rows(rows: HistoryRows) -> Self {
        let days = rows
            .as_slice()
            .iter()
            .enumerate()
            .map(|(index, day)| (day.date, index))
            .collect();
        Self {
            rows,
            days,
        }
    }
    /// Inclusive local-date range. Empty dates remain absent, never fabricated zero records.
    /// # Errors
    /// Rejects a range whose start is after its end.
    pub fn query(&self, query: &BrowserQuery) -> io::Result<BrowserResult> {
        if query.start > query.end {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                crate::localization::text("ui.the_start_date_is_later_than_the_end_date_2"),
            ));
        }
        let mut groups = BTreeMap::<String, TrafficSummary>::new();
        let mut summary = TrafficSummary::empty();
        for day in self
            .days
            .range(query.start..=query.end)
            .map(|(_, index)| &self.rows.as_slice()[*index])
        {
            let (year, month, _) = parts(day.date);
            let label = match query.grouping {
                Grouping::Day => day.date.to_string(),
                Grouping::Week => format!("{year:04}-W{:02}", week(day.date, query.sunday_first)),
                Grouping::Month => format!("{year:04}-{month:02}"),
                Grouping::Quarter => format!("{year:04}-Q{}", (month - 1) / 3 + 1),
                Grouping::Year => format!("{year:04}"),
            };
            groups
                .entry(label)
                .or_insert_with(TrafficSummary::empty)
                .add(day);
            summary.add(day);
        }
        let rows: Vec<_> = groups
            .into_iter()
            .map(|(label, traffic)| BrowserRow { label, traffic })
            .collect();
        let mut result = BrowserResult { rows, summary };
        result.sort(query);
        Ok(result)
    }
    /// # Errors
    /// Rejects invalid years or months.
    pub fn calendar(&self, year: u16, month: u16, sunday_first: bool) -> io::Result<CalendarMonth> {
        let first = LocalDate::new(year, month, 1).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                crate::localization::text("ui.invalid_year_month"),
            )
        })?;
        let mut days = Vec::new();
        let mut summary = TrafficSummary::empty();
        for day in 1..=31 {
            let Some(date) = LocalDate::new(year, month, day) else {
                break;
            };
            let traffic = self.days.get(&date).map(|index| {
                let day = &self.rows.as_slice()[*index];
                let mut result = TrafficSummary::empty();
                result.add(day);
                summary.add(day);
                result
            });
            days.push(CalendarDay { date, traffic });
        }
        let offset = if sunday_first { 0 } else { 6 };
        Ok(CalendarMonth {
            days,
            first_weekday: (weekday(first) + offset) % 7,
            summary,
        })
    }
}

fn parts(date: LocalDate) -> (u16, u16, u16) {
    (date.year(), date.month(), date.day())
}
fn weekday(date: LocalDate) -> u16 {
    let (year, month, day) = parts(date);
    let mut year = i32::from(year);
    let mut month = i32::from(month);
    if month <= 2 {
        month += 12;
        year -= 1;
    }
    u16::try_from(
        (i32::from(day) + 2 * month + 3 * (month + 1) / 5 + year + year / 4 - year / 100
            + year / 400
            + 1)
            % 7,
    )
    .expect("weekday 0..6")
}
fn week(date: LocalDate, sunday_first: bool) -> u16 {
    let (year, month, day) = parts(date);
    let before_month = [0_u16, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = u16::from(month > 2 && LocalDate::new(year, 2, 29).is_some());
    let ordinal = before_month[usize::from(month - 1)] + leap + day - 1;
    let first = weekday(LocalDate::new(year, 1, 1).expect("valid year"));
    let offset = if sunday_first { first } else { (first + 6) % 7 };
    (ordinal + offset) / 7 + 1
}

const HISTORY_VIEW_VERSION: u64 = 2;

/// User preferences only; traffic remains solely in `HistoryRecorder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserSettings {
    pub calendar: bool,
    pub grouping: Grouping,
    pub sort: SortColumn,
    pub descending: bool,
    pub unit: Unit,
    pub sunday_first: bool,
    pub scale: BarScale,
}
impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            calendar: false,
            grouping: Grouping::Day,
            sort: SortColumn::Date,
            descending: true,
            unit: Unit::Automatic,
            sunday_first: true,
            scale: BarScale::Linear,
        }
    }
}
impl BrowserSettings {
    /// # Errors
    /// Returns malformed or unreadable settings without overwriting them.
    pub fn load(root: &Path) -> io::Result<Self> {
        let bytes = match std::fs::read(root.join("history-view.json")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                crate::localization::text("ui.invalid_history_view_settings"),
            )
        };
        let version = value["version"].as_u64().ok_or_else(invalid)?;
        if ![1, HISTORY_VIEW_VERSION].contains(&version) {
            return Err(invalid());
        }
        Ok(Self {
            calendar: value["calendar"].as_bool().ok_or_else(invalid)?,
            grouping: match value["grouping"].as_u64() {
                Some(0) => Grouping::Day,
                Some(1) => Grouping::Week,
                Some(2) => Grouping::Month,
                Some(3) => Grouping::Quarter,
                Some(4) => Grouping::Year,
                _ => return Err(invalid()),
            },
            sort: match value["sort"].as_u64() {
                Some(0) => SortColumn::Date,
                Some(1) => SortColumn::Upload,
                Some(2) => SortColumn::Download,
                Some(3) => SortColumn::Total,
                _ => return Err(invalid()),
            },
            descending: value["descending"].as_bool().ok_or_else(invalid)?,
            unit: match value["unit"].as_u64() {
                // Version 1 defaulted to B and did not offer automatic units.
                Some(0) if version == 1 => Unit::Automatic,
                Some(0) => Unit::Bytes,
                Some(1) => Unit::KiB,
                Some(2) => Unit::MiB,
                Some(3) => Unit::GiB,
                Some(4) if version == HISTORY_VIEW_VERSION => Unit::Automatic,
                _ => return Err(invalid()),
            },
            sunday_first: value["sunday_first"].as_bool().ok_or_else(invalid)?,
            scale: match value.get("scale").and_then(serde_json::Value::as_u64) {
                None if value.get("scale").is_none() => BarScale::Linear,
                Some(0) => BarScale::Linear,
                Some(1) => BarScale::Logarithmic,
                _ => return Err(invalid()),
            },
        })
    }
    /// # Errors
    /// A failed replace leaves the previous settings intact.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        let path = root.join("history-view.json");
        let temporary = root.join(format!("history-view.{}.tmp", std::process::id()));
        let bytes = serde_json::to_vec_pretty(
            &json!({"version":HISTORY_VIEW_VERSION,"calendar":self.calendar,"grouping":self.grouping as u8,"sort":self.sort as u8,"descending":self.descending,"unit":self.unit as u8,"sunday_first":self.sunday_first,"scale":self.scale as u8}),
        )?;
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(&temporary, path)
    }
}

#[cfg(test)]
mod shared_tests;
