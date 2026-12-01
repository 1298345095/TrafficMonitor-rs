//! Unit and precision preferences, independent of any captured snapshot.
use crate::display_settings::NetworkUnit;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeedUnit {
    AutoBytes,
    KiBBytes,
    MiBBytes,
    AutoBits1024,
    KiBBits,
    MiBBits,
    AutoBits1000,
}
impl SpeedUnit {
    pub const ALL: [Self; 7] = [
        Self::AutoBytes,
        Self::KiBBytes,
        Self::MiBBytes,
        Self::AutoBits1024,
        Self::KiBBits,
        Self::MiBBits,
        Self::AutoBits1000,
    ];
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent user formatting checkboxes can be combined"
)]
pub struct FormatSettings {
    pub speed: Option<SpeedUnit>,
    pub short: bool,
    pub hide_unit: bool,
    pub hide_percent: bool,
    pub space: bool,
    pub memory: MemoryFormat,
}
impl Default for FormatSettings {
    fn default() -> Self {
        Self {
            speed: None,
            short: false,
            hide_unit: false,
            hide_percent: false,
            space: true,
            memory: MemoryFormat::Inherit,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryFormat {
    #[default]
    Inherit,
    Percent,
    Used,
    Available,
}
#[allow(
    clippy::cast_precision_loss,
    reason = "memory sizes are approximate display values"
)]
pub(crate) fn size_value(bytes: u64, space: bool) -> String {
    let (divisor, unit, digits) = if bytes < 10_240 {
        (1024.0, "KB", 2)
    } else if bytes < 1_048_576 {
        (1024.0, "KB", 1)
    } else if bytes < 1_073_741_824 {
        (1_048_576.0, "MB", 2)
    } else if bytes < 1_099_511_627_776 {
        (1_073_741_824.0, "GB", 2)
    } else {
        (1_099_511_627_776.0, "TB", 2)
    };
    format!(
        "{:.*}{}{unit}",
        digits,
        bytes as f64 / divisor,
        if space { " " } else { "" }
    )
}
impl FormatSettings {
    #[must_use]
    pub fn native_network_value(&self, unit: NetworkUnit, bytes: f64) -> String {
        let formatted = unit.format(bytes);
        let (number, suffix) = formatted.split_once(' ').unwrap_or((&formatted, ""));
        let number = if self.short {
            number.parse::<f64>().map_or_else(
                |_| number.to_owned(),
                |number| {
                    if number >= 10.0 {
                        format!("{number:.0}")
                    } else {
                        format!("{number:.1}")
                    }
                },
            )
        } else {
            number.to_owned()
        };
        if self.hide_unit && matches!(unit, NetworkUnit::Kibibytes | NetworkUnit::Mibibytes) {
            return number;
        }
        format!("{number}{}{suffix}", if self.space { " " } else { "" })
    }
    #[must_use]
    pub fn network_value(&self, unit: SpeedUnit, bytes: f64) -> String {
        if unit == SpeedUnit::AutoBits1000 {
            return self.native_network_value(NetworkUnit::AutomaticBits, bytes);
        }
        let bits = matches!(
            unit,
            SpeedUnit::AutoBits1024 | SpeedUnit::KiBBits | SpeedUnit::MiBBits
        );
        let value = if bits { bytes * 8.0 } else { bytes };
        let fixed = !matches!(unit, SpeedUnit::AutoBytes | SpeedUnit::AutoBits1024);
        let (divisor, prefix, decimals) =
            if matches!(unit, SpeedUnit::MiBBytes | SpeedUnit::MiBBits) {
                (1_048_576.0, "M", if self.short { 1 } else { 2 })
            } else if fixed || value < 1_024_000.0 {
                (
                    1024.0,
                    "K",
                    if value < 10_240.0 {
                        if self.short { 1 } else { 2 }
                    } else {
                        usize::from(!self.short)
                    },
                )
            } else if value < 1_048_576_000.0 {
                (1_048_576.0, "M", if self.short { 1 } else { 2 })
            } else {
                (1_073_741_824.0, "G", 2)
            };
        let number = format!("{:.*}", decimals, value / divisor);
        if fixed && self.hide_unit {
            return number;
        }
        let suffix = if self.short && !bits {
            ""
        } else if bits {
            "b"
        } else {
            "B"
        };
        format!(
            "{number}{}{prefix}{suffix}/s",
            if self.space && !self.hide_unit {
                " "
            } else {
                ""
            }
        )
    }
}
