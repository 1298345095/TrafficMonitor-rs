//! Offline connection metadata. No network requests or collector work belong here.
mod settings;
pub mod update;
mod worker;
pub mod xdb;
pub use settings::GeoSettings;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
pub use worker::GeoCache;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpFamily {
    V4,
    V6,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeoLanguage {
    Chinese,
    English,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialAddress {
    Local,
    Reserved,
}

#[must_use]
pub fn classify(address: IpAddr) -> Option<SpecialAddress> {
    let address = match address {
        IpAddr::V6(value) => value.to_ipv4_mapped().map_or(address, IpAddr::V4),
        IpAddr::V4(_) => address,
    };
    match address {
        IpAddr::V4(value) => {
            let value = u32::from(value);
            let inside = |(base, bits): (u32, u32)| value >> (32 - bits) == base >> (32 - bits);
            // Explicit baseline special ranges precede the broader local/multicast ranges.
            if [
                (0xc000_0000, 24),
                (0xc000_0200, 24),
                (0xc058_6300, 24),
                (0xc612_0000, 15),
                (0xc633_6400, 24),
                (0xcb00_7100, 24),
                (0xe9fc_0000, 24),
                (0xf000_0000, 4),
            ]
            .into_iter()
            .any(inside)
            {
                Some(SpecialAddress::Reserved)
            } else if [
                (0, 8),
                (0x0a00_0000, 8),
                (0x7f00_0000, 8),
                (0xa9fe_0000, 16),
                (0xac10_0000, 12),
                (0xc0a8_0000, 16),
                (0x6440_0000, 10),
                (0xe000_0000, 4),
            ]
            .into_iter()
            .any(inside)
            {
                Some(SpecialAddress::Local)
            } else {
                None
            }
        }
        IpAddr::V6(value) => {
            let value = u128::from(value);
            let inside = |(base, bits): (u128, u32)| value >> (128 - bits) == base >> (128 - bits);
            if value == 1
                || [
                    (0xfc00_0000_0000_0000_0000_0000_0000_0000, 7),
                    (0xfe80_0000_0000_0000_0000_0000_0000_0000, 10),
                ]
                .into_iter()
                .any(inside)
            {
                Some(SpecialAddress::Local)
            } else if value == 0
                || [
                    (0xff00_0000_0000_0000_0000_0000_0000_0000, 8),
                    (0x0100_0000_0000_0000_0000_0000_0000_0000, 64),
                    (0x0064_ff9b_0000_0000_0000_0000_0000_0000, 96),
                    (0x2001_0db8_0000_0000_0000_0000_0000_0000, 32),
                    (0x2001_0000_0000_0000_0000_0000_0000_0000, 32),
                    (0x2002_0000_0000_0000_0000_0000_0000_0000, 16),
                ]
                .into_iter()
                .any(inside)
            {
                Some(SpecialAddress::Reserved)
            } else {
                None
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub country: String,
    pub province: String,
    pub city: String,
    pub isp: String,
    pub iso: String,
}
impl Region {
    #[must_use]
    pub fn text(&self, language: GeoLanguage) -> String {
        if language == GeoLanguage::English && self.iso == "CN" {
            return "China".into();
        }
        let country = if language == GeoLanguage::Chinese {
            // The same finite ISO display names as the fixed ProcessNetMonitor baseline.
            include_str!("geolocation/countries.tsv")
                .lines()
                .filter_map(|line| line.split_once('\t'))
                .find_map(|(iso, name)| (iso == self.iso).then_some(name))
                .unwrap_or(&self.country)
        } else {
            &self.country
        };
        [country, &self.province, &self.city, &self.isp]
            .into_iter()
            .filter(|field| !field.is_empty() && *field != "0")
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeoResult {
    Disabled,
    Pending,
    Special(SpecialAddress),
    NoMatch,
    FamilyMissing(IpFamily),
    InvalidDatabase { family: IpFamily, error: String },
    Unavailable { error: String },
    Found(Region),
}
impl GeoResult {
    #[must_use]
    pub fn text(&self, language: GeoLanguage) -> String {
        let chinese = language == GeoLanguage::Chinese;
        match self {
            Self::Disabled => String::new(),
            Self::Pending => if chinese {
                "查询中…"
            } else {
                "Checking…"
            }
            .into(),
            Self::NoMatch => if chinese { "无匹配" } else { "No match" }.into(),
            Self::Special(SpecialAddress::Local) => "-".into(),
            Self::Special(SpecialAddress::Reserved) => if chinese {
                "保留地址"
            } else {
                "Reserved address"
            }
            .into(),
            Self::Found(region) => region.text(language),
            Self::FamilyMissing(family) => format!(
                "{} {}",
                family.name(),
                if chinese {
                    "数据库不可用"
                } else {
                    "database unavailable"
                }
            ),
            Self::InvalidDatabase { family, error } => format!(
                "{} {}：{error}",
                family.name(),
                if chinese {
                    "数据库无效"
                } else {
                    "invalid database"
                }
            ),
            Self::Unavailable { error } => format!(
                "{}：{error}",
                if chinese {
                    "归属地不可用"
                } else {
                    "Location unavailable"
                }
            ),
        }
    }
}
impl IpFamily {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::V4 => "IPv4",
            Self::V6 => "IPv6",
        }
    }
}

#[derive(Clone, Debug)]
pub struct GeoPaths {
    pub ipv4: PathBuf,
    pub ipv6: PathBuf,
}
impl GeoPaths {
    #[must_use]
    pub fn in_root(root: &Path) -> Self {
        Self {
            ipv4: root.join("geolocation/ip2region_v4.xdb"),
            ipv6: root.join("geolocation/ip2region_v6.xdb"),
        }
    }
}
pub struct GeoDatabase {
    ipv4: Result<xdb::Xdb, GeoResult>,
    ipv6: Result<xdb::Xdb, GeoResult>,
}
impl GeoDatabase {
    #[must_use]
    pub fn load(paths: &GeoPaths) -> Self {
        Self {
            ipv4: load_family(&paths.ipv4, IpFamily::V4),
            ipv6: load_family(&paths.ipv6, IpFamily::V6),
        }
    }
    #[must_use]
    pub fn lookup(&self, address: IpAddr) -> GeoResult {
        if let Some(special) = classify(address) {
            return GeoResult::Special(special);
        }
        let address = match address {
            IpAddr::V6(value) => value.to_ipv4_mapped().map_or(address, IpAddr::V4),
            IpAddr::V4(_) => address,
        };
        let (family, database) = if address.is_ipv4() {
            (IpFamily::V4, &self.ipv4)
        } else {
            (IpFamily::V6, &self.ipv6)
        };
        match database {
            Ok(database) => match database.lookup(address) {
                Ok(Some(region))
                    if [
                        &region.country,
                        &region.province,
                        &region.city,
                        &region.isp,
                        &region.iso,
                    ]
                    .into_iter()
                    .all(|field| field.is_empty() || field == "0") =>
                {
                    GeoResult::NoMatch
                }
                Ok(Some(region)) => GeoResult::Found(region),
                Ok(None) => GeoResult::NoMatch,
                Err(error) => GeoResult::InvalidDatabase { family, error },
            },
            Err(result) => result.clone(),
        }
    }
}

fn load_family(path: &Path, family: IpFamily) -> Result<xdb::Xdb, GeoResult> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            GeoResult::FamilyMissing(family)
        } else {
            GeoResult::Unavailable {
                error: format!("{}: {error}", path.display()),
            }
        }
    })?;
    let mut bytes = Vec::new();
    file.take(128 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| GeoResult::Unavailable {
            error: format!("{}: {error}", path.display()),
        })?;
    xdb::Xdb::from_bytes(bytes, family)
        .map_err(|error| GeoResult::InvalidDatabase { family, error })
}
