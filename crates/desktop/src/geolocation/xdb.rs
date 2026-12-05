//! The local ip2region xdb byte format (v2 IPv4; v3 IPv4/IPv6).
use super::{IpFamily, Region};
use std::{
    fs::File,
    io::{self, Read},
    net::IpAddr,
    path::Path,
};

pub(super) const MAX_DATABASE_BYTES: u64 = 128 * 1024 * 1024;

pub(super) enum LoadError {
    Open(io::Error),
    Read(io::Error),
    Invalid(String),
}

const VECTOR_END: usize = 256 + 524_288;
const INVALID: &str = "无效 xdb 数据库";
pub struct Xdb {
    bytes: Vec<u8>,
    start: usize,
    end: usize,
    family: IpFamily,
    width: usize,
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, String> {
    bytes
        .get(offset..offset + 2)
        .and_then(|value| value.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| INVALID.into())
}
fn u32_at(bytes: &[u8], offset: usize) -> Result<usize, String> {
    bytes
        .get(offset..offset + 4)
        .and_then(|value| value.try_into().ok())
        .map(u32::from_le_bytes)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| INVALID.into())
}
impl Xdb {
    pub(super) fn open(path: &Path, family: IpFamily) -> Result<Self, LoadError> {
        let file = File::open(path).map_err(LoadError::Open)?;
        let mut bytes = Vec::new();
        // Read one extra byte so an oversized database is rejected even if its prefix is valid.
        file.take(MAX_DATABASE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(LoadError::Read)?;
        Self::from_bytes(bytes, family).map_err(LoadError::Invalid)
    }

    /// # Errors
    /// Rejects an incompatible or malformed local database.
    pub fn from_bytes(bytes: Vec<u8>, family: IpFamily) -> Result<Self, String> {
        if bytes.len() < VECTOR_END || bytes.len() as u64 > MAX_DATABASE_BYTES {
            return Err(INVALID.into());
        }
        let version = u16_at(&bytes, 0)?;
        let (version_number, width) = match family {
            IpFamily::V4 => (4, 4),
            IpFamily::V6 => (6, 16),
        };
        if !matches!(version, 2 | 3)
            || (version == 2 && family != IpFamily::V4)
            || (version == 3 && (u16_at(&bytes, 16)? != version_number || u16_at(&bytes, 18)? != 4))
        {
            return Err(INVALID.into());
        }
        let start = u32_at(&bytes, 8)?;
        let end = u32_at(&bytes, 12)?;
        let segment = width * 2 + 6;
        if start < VECTOR_END
            || end < start
            || (end - start) % segment != 0
            || end.checked_add(segment).is_none_or(|end| end > bytes.len())
        {
            return Err(INVALID.into());
        }
        let database = Self {
            bytes,
            start,
            end,
            family,
            width,
        };
        for prefix in 0..=u16::MAX {
            database.vector_bounds(prefix)?;
        }
        let mut previous = None;
        for offset in (start..=end).step_by(segment) {
            let first = database.boundary(offset)?;
            let last = database.boundary(offset + width)?;
            if first > last || previous.is_some_and(|previous| previous >= first) {
                return Err(INVALID.into());
            }
            database.region_text(offset)?;
            previous = Some(last);
        }
        Ok(database)
    }
    /// # Errors
    /// Reports corrupt record or text data, separately from an absent match.
    pub fn lookup(&self, address: IpAddr) -> Result<Option<Region>, String> {
        let (value, prefix) = match (self.family, address) {
            (IpFamily::V4, IpAddr::V4(address)) => (
                u128::from(u32::from(address)),
                u16::from_be_bytes([address.octets()[0], address.octets()[1]]),
            ),
            (IpFamily::V6, IpAddr::V6(address)) => (
                u128::from(address),
                u16::from_be_bytes([address.octets()[0], address.octets()[1]]),
            ),
            _ => return Err("xdb 地址族不匹配".into()),
        };
        let Some((start, end)) = self.vector_bounds(prefix)? else {
            return Ok(None);
        };
        let segment = self.width * 2 + 6;
        let (mut low, mut high) = (0, (end - start) / segment + 1);
        while low < high {
            let middle = low + (high - low) / 2;
            let offset = start + middle * segment;
            let first = self.boundary(offset)?;
            let last = self.boundary(offset + self.width)?;
            if first > last {
                return Err(INVALID.into());
            }
            if value < first {
                high = middle;
            } else if value > last {
                low = middle + 1;
            } else {
                let Some(text) = self.region_text(offset)? else {
                    return Ok(None);
                };
                let fields: Vec<_> = text.split('|').collect();
                return Ok(Some(Region {
                    country: fields[0].into(),
                    province: fields[1].into(),
                    city: fields[2].into(),
                    isp: fields[3].into(),
                    iso: fields[4].into(),
                }));
            }
        }
        Ok(None)
    }
    fn vector_bounds(&self, prefix: u16) -> Result<Option<(usize, usize)>, String> {
        let vector = 256 + usize::from(prefix) * 8;
        let first = u32_at(&self.bytes, vector)?;
        let mut last = u32_at(&self.bytes, vector + 4)?;
        let segment = self.width * 2 + 6;
        // Both authorized installed v3 databases use an EOF sentinel in the FFFF bucket.
        // Header end remains inclusive. Accept only that observed tail form, not arbitrary overshoot.
        if prefix == u16::MAX && last == self.end + segment {
            last = self.end;
        }
        if first == 0 && last == 0 {
            return Ok(None);
        }
        if first < self.start
            || last > self.end
            || first > last
            || !(first - self.start).is_multiple_of(segment)
            || (last - first) % segment != 0
        {
            return Err(INVALID.into());
        }
        Ok(Some((first, last)))
    }
    fn region_text(&self, offset: usize) -> Result<Option<&str>, String> {
        let length = usize::from(u16_at(&self.bytes, offset + self.width * 2)?);
        if length == 0 {
            return Ok(None);
        }
        let pointer = u32_at(&self.bytes, offset + self.width * 2 + 2)?;
        if pointer < VECTOR_END {
            return Err(INVALID.into());
        }
        let raw = pointer
            .checked_add(length)
            .and_then(|end| self.bytes.get(pointer..end))
            .ok_or(INVALID)?;
        let text = std::str::from_utf8(raw).map_err(|_| "xdb 归属地不是 UTF-8")?;
        if text.split('|').count() != 5 {
            return Err("xdb 归属地字段不完整".into());
        }
        Ok(Some(text))
    }
    fn boundary(&self, offset: usize) -> Result<u128, String> {
        if self.width == 4 {
            Ok(u32_at(&self.bytes, offset)? as u128)
        } else {
            self.bytes
                .get(offset..offset + 16)
                .and_then(|value| value.try_into().ok())
                .map(u128::from_be_bytes)
                .ok_or_else(|| INVALID.into())
        }
    }
}
