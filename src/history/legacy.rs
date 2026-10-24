use super::{DailyTraffic, HistoryDays, LocalDate, add_day, at_path, invalid};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

/// A fully validated, read-only snapshot of the original host history file.
#[derive(Clone, Debug)]
pub struct LegacyHistoryImport {
    pub(super) rows: HistoryDays,
    source: String,
    record_count: usize,
    imported_at: u64,
}

#[derive(Clone, Debug)]
pub struct LegacyImportResult {
    pub changed: bool,
    pub summary: String,
}

impl LegacyHistoryImport {
    /// Reads the fixed original `lines: "N"` / KiB text format without mutation.
    /// # Errors
    /// Identifies the source and line for malformed, truncated or overflowing data.
    pub fn read(source: &Path) -> io::Result<Self> {
        let bytes = fs::read(source).map_err(|error| at_path(source, error))?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| at_path(source, invalid("line 1: expected ASCII history text")))?;
        let resolved = fs::canonicalize(source).map_err(|error| at_path(source, error))?;
        let result = Self::parse(text, &resolved);
        result.map_err(|error| at_path(source, error))
    }

    fn parse(text: &str, source: &Path) -> io::Result<Self> {
        let mut lines = text.lines();
        let header = lines
            .next()
            .ok_or_else(|| invalid("line 1: missing lines header"))?;
        let count = header
            .strip_prefix("lines: \"")
            .and_then(|value| value.strip_suffix('"'))
            .filter(|value| !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or_else(|| invalid("line 1: invalid lines header"))?;
        let mut rows = HistoryDays::new();
        let mut record_count = 0;
        for (index, line) in lines.enumerate() {
            let result = parse_row(line).and_then(|row| add_day(&mut rows, &row));
            result.map_err(|error| invalid(&format!("line {}: {error}", index + 2)))?;
            record_count += 1;
        }
        if count != record_count {
            return Err(invalid(&format!(
                "line 1: declared {count} records, found {record_count}; file may be truncated"
            )));
        }
        Ok(Self {
            rows,
            source: source.to_string_lossy().into_owned(),
            record_count,
            imported_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        })
    }

    #[must_use]
    pub fn rows(&self) -> Vec<DailyTraffic> {
        self.rows.values().rev().cloned().collect()
    }

    #[must_use]
    pub fn summary(&self) -> String {
        let range = self
            .rows
            .first_key_value()
            .zip(self.rows.last_key_value())
            .map_or_else(
                || crate::localization::text("无日期记录").into(),
                |((start, _), (end, _))| {
                    crate::localization::format(
                        "{0} 至 {1}",
                        &[&start.to_string(), &end.to_string()],
                    )
                },
            );
        let future = self.rows.keys().any(|date| *date > LocalDate::now());
        let upload: u128 = self
            .rows
            .values()
            .map(|row| u128::from(row.upload_bytes))
            .sum();
        let download: u128 = self
            .rows
            .values()
            .map(|row| u128::from(row.download_bytes))
            .sum();
        let unknown: u128 = self
            .rows
            .values()
            .map(|row| u128::from(row.unknown_direction_bytes))
            .sum();
        crate::localization::format(
            "来源：{0}\n{1} 条记录，{2} 个日期；{3}。原单位 KiB × 1024 → B。{4}\n上传 {5} B，下载 {6} B，方向未知 {7} B，合计 {8} B。\n仅保留一个原版快照；替换先前导入，新版累计保留，重叠日期相加；相同数据不重计。旧总量保留为方向未知。",
            &[
                &self.source,
                &self.record_count.to_string(),
                &self.rows.len().to_string(),
                &range,
                if future {
                    crate::localization::text("包含未来日期，按原日期保留。")
                } else {
                    ""
                },
                &upload.to_string(),
                &download.to_string(),
                &unknown.to_string(),
                &(upload + download + unknown).to_string(),
            ],
        )
    }

    pub(super) fn encode(&self) -> Value {
        json!({"format":"TrafficMonitor-history-kib-v1","source":self.source,"record_count":self.record_count,"imported_at_unix_seconds":self.imported_at,"days":self.rows.values().map(|row| json!({"date":row.date.to_string(),"upload_bytes":row.upload_bytes,"download_bytes":row.download_bytes,"unknown_direction_bytes":row.unknown_direction_bytes})).collect::<Vec<_>>()})
    }

    pub(super) fn decode(value: &Value) -> io::Result<Self> {
        if value["format"] != "TrafficMonitor-history-kib-v1" {
            return Err(invalid("unsupported legacy import format"));
        }
        let source = value["source"]
            .as_str()
            .ok_or_else(|| invalid("missing legacy source"))?
            .into();
        let record_count = value["record_count"]
            .as_u64()
            .and_then(|count| usize::try_from(count).ok())
            .ok_or_else(|| invalid("invalid legacy record count"))?;
        let imported_at = value["imported_at_unix_seconds"]
            .as_u64()
            .ok_or_else(|| invalid("invalid import time"))?;
        let mut rows = HistoryDays::new();
        for row in value["days"]
            .as_array()
            .ok_or_else(|| invalid("invalid legacy days"))?
        {
            let date = row["date"]
                .as_str()
                .and_then(LocalDate::parse)
                .ok_or_else(|| invalid("invalid legacy date"))?;
            if rows.contains_key(&date) {
                return Err(invalid("duplicate imported date"));
            }
            add_day(
                &mut rows,
                &DailyTraffic {
                    date,
                    upload_bytes: row["upload_bytes"]
                        .as_u64()
                        .ok_or_else(|| invalid("invalid legacy upload"))?,
                    download_bytes: row["download_bytes"]
                        .as_u64()
                        .ok_or_else(|| invalid("invalid legacy download"))?,
                    unknown_direction_bytes: row["unknown_direction_bytes"]
                        .as_u64()
                        .ok_or_else(|| invalid("invalid unknown-direction total"))?,
                },
            )?;
        }
        Ok(Self {
            rows,
            source,
            record_count,
            imported_at,
        })
    }
}

fn parse_row(line: &str) -> io::Result<DailyTraffic> {
    if !line.is_ascii() {
        return Err(invalid("expected ASCII date and decimal values"));
    }
    let date_text = line
        .get(..10)
        .filter(|text| text.as_bytes()[4] == b'/' && text.as_bytes()[7] == b'/')
        .ok_or_else(|| invalid("expected YYYY/MM/DD UP/DOWN or TOTAL"))?;
    if line.as_bytes().get(10) != Some(&b' ') {
        return Err(invalid("missing date/value separator"));
    }
    let year = date_text[..4]
        .parse::<u16>()
        .map_err(|_| invalid("invalid year"))?;
    let date = LocalDate::new(
        year,
        date_text[5..7]
            .parse()
            .map_err(|_| invalid("invalid month"))?,
        date_text[8..].parse().map_err(|_| invalid("invalid day"))?,
    )
    .filter(|_| (1900..=3000).contains(&year))
    .ok_or_else(|| invalid("invalid calendar date (supported years 1900..3000)"))?;
    let amount = |text: &str| -> io::Result<u64> {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid("expected unsigned decimal KiB"));
        }
        text.parse::<u64>()
            .ok()
            .and_then(|value| value.checked_mul(1024))
            .ok_or_else(|| invalid("KiB to bytes overflow"))
    };
    let value = line
        .get(11..)
        .ok_or_else(|| invalid("missing traffic value"))?;
    let (upload_bytes, download_bytes, unknown_direction_bytes) =
        if let Some((up, down)) = value.split_once('/') {
            (amount(up)?, amount(down)?, 0)
        } else {
            (0, 0, amount(value)?)
        };
    Ok(DailyTraffic {
        date,
        upload_bytes,
        download_bytes,
        unknown_direction_bytes,
    })
}
