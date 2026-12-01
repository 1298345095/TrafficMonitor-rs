use super::{LegacyClock, at, invalid, read_source};
use crate::process_history::{HistoryTime, Totals};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessHistoryImport {
    source: PathBuf,
    source_bytes: Vec<u8>,
    version: u32,
    clock: LegacyClock,
    pub(crate) days: BTreeMap<String, BTreeMap<String, Totals>>,
}
impl ProcessHistoryImport {
    /// # Errors
    /// Reports source path, byte offset and the unsupported or malformed structure.
    pub fn read(path: &Path, clock: LegacyClock) -> io::Result<Self> {
        let (source, source_bytes) = read_source(path, 64 * 1024 * 1024)?;
        let result = (|| {
            let mut reader = Reader {
                bytes: &source_bytes,
                offset: 0,
            };
            if reader.u32()? != 0x504e_4d48 {
                return Err(invalid("unrecognized ProcessNetMonitor history magic"));
            }
            let version = reader.u32()?;
            if !(1..=4).contains(&version) {
                return Err(invalid(format!("unsupported history version {version}")));
            }
            let groups = reader.u32()?;
            if u64::from(groups) > u64::try_from(source_bytes.len() / 12).unwrap_or(0) {
                return Err(invalid("impossible process group count"));
            }
            let mut days: BTreeMap<String, BTreeMap<String, Totals>> = BTreeMap::new();
            for _ in 0..groups {
                let name = reader.string(512)?;
                if name.is_empty() {
                    return Err(invalid("empty process name"));
                }
                let _path = reader.string(260)?;
                for maximum in
                    [3700, 1540, 268, 465]
                        .into_iter()
                        .take(if version == 1 { 1 } else { 4 })
                {
                    let count = reader.u32()?;
                    if count > maximum {
                        return Err(invalid(format!("tier count {count} exceeds {maximum}")));
                    }
                    let mut previous = None;
                    for _ in 0..count {
                        let mut tick = reader.u64()?;
                        let recv = reader.u64()?;
                        let sent = reader.u64()?;
                        let (download, upload) = if version < 4 {
                            previous.map_or((recv, sent), |(r, s)| {
                                (
                                    recv.checked_sub(r).unwrap_or(recv),
                                    sent.checked_sub(s).unwrap_or(sent),
                                )
                            })
                        } else {
                            (recv, sent)
                        };
                        previous = Some((recv, sent));
                        if version < 3 {
                            tick = if tick > clock.uptime_ms {
                                clock.wall_unix_ms
                            } else {
                                clock
                                    .wall_unix_ms
                                    .checked_sub(clock.uptime_ms - tick)
                                    .ok_or_else(|| invalid("reference clock predates Unix epoch"))?
                            };
                        }
                        let date = HistoryTime::from_unix_ms(tick)?.date.to_string();
                        let total = days
                            .entry(date)
                            .or_default()
                            .entry(name.clone())
                            .or_default();
                        total.upload = total
                            .upload
                            .checked_add(upload)
                            .ok_or_else(|| invalid("upload byte total overflow"))?;
                        total.download = total
                            .download
                            .checked_add(download)
                            .ok_or_else(|| invalid("download byte total overflow"))?;
                    }
                }
            }
            if reader.offset != source_bytes.len() {
                return Err(invalid(format!(
                    "trailing bytes at offset {}",
                    reader.offset
                )));
            }
            Ok((version, days))
        })()
        .map_err(|e| at(path, e))?;
        Ok(Self {
            source,
            source_bytes,
            version: result.0,
            clock,
            days: result.1,
        })
    }
    #[must_use]
    pub fn summary(&self) -> String {
        use crate::localization as l10n;
        let dates = if self.version < 3 {
            l10n::format(
                "ui.estimated_dates_uptime_timestamps_lack_an_epoch_fixed_preview_anchor_wall_ms_uptime_ms_f",
                &[
                    &self.clock.wall_unix_ms.to_string(),
                    &self.clock.uptime_ms.to_string(),
                ],
            )
        } else {
            l10n::text("ui.utc_timestamps_converted_using_current_local_calendar").into()
        };
        l10n::format(
            "ui.v_local_dates_bytes",
            &[
                &self.source.display().to_string(),
                &self.version.to_string(),
                &self.days.len().to_string(),
                &dates,
            ],
        )
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let end = self
            .offset
            .checked_add(N)
            .ok_or_else(|| invalid("offset overflow"))?;
        let bytes = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| invalid(format!("short read at byte {} (needs {N})", self.offset)))?;
        self.offset = end;
        Ok(bytes.try_into().expect("checked length"))
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }
    fn string(&mut self, maximum: u32) -> io::Result<String> {
        let count = self.u32()?;
        if count > maximum {
            return Err(invalid(format!(
                "UTF-16 length {count} exceeds {maximum} at byte {}",
                self.offset
            )));
        }
        let words = (0..count)
            .map(|_| self.bytes().map(u16::from_le_bytes))
            .collect::<io::Result<Vec<_>>>()?;
        String::from_utf16(&words)
            .map_err(|_| invalid(format!("invalid UTF-16 at byte {}", self.offset)))
    }
}
