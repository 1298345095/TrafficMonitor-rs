//! Threshold reminders use existing daily totals and validated physical memory readings.
use crate::{history::LocalDate, monitor::MemoryReading};
use serde_json::json;
use std::{fs, io, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrafficUnit {
    Mb,
    Gb,
}
impl TrafficUnit {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mb => "MB",
            Self::Gb => "GB",
        }
    }
    const fn bytes(self) -> u64 {
        match self {
            Self::Mb => 1_048_576,
            Self::Gb => 1_073_741_824,
        }
    }
}

/// Public application boundary for both native settings and ticket 16's future import.
/// Keys match Lite's `notify_tip` section; MB and GB retain its binary multipliers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationSettings {
    pub traffic_tip_enable: bool,
    pub traffic_tip_value: u16,
    pub traffic_tip_unit: TrafficUnit,
    pub memory_usage_tip_enable: bool,
    pub memory_tip_value: u8,
}
impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            traffic_tip_enable: false,
            traffic_tip_value: 200,
            traffic_tip_unit: TrafficUnit::Mb,
            memory_usage_tip_enable: false,
            memory_tip_value: 80,
        }
    }
}
impl NotificationSettings {
    /// # Errors
    /// Rejects thresholds outside the Lite setting ranges, including disabled settings.
    pub fn validate(&self) -> io::Result<()> {
        if !(1..=32767).contains(&self.traffic_tip_value)
            || !(1..=100).contains(&self.memory_tip_value)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                crate::localization::text(
                    "ui.the_traffic_threshold_must_be_1_32767_and_the_memory_threshold_1_100",
                ),
            ));
        }
        Ok(())
    }
    #[must_use]
    pub fn traffic_threshold_bytes(&self) -> u64 {
        u64::from(self.traffic_tip_value) * self.traffic_tip_unit.bytes()
    }
    /// # Errors
    /// Reports malformed/unsupported settings without overwriting the source file.
    pub fn load(root: &Path) -> io::Result<Self> {
        let bytes = match fs::read(root.join("notifications.json")) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let v: serde_json::Value = serde_json::from_slice(&bytes)?;
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                crate::localization::text("ui.the_reminder_settings_format_or_version_is_invalid"),
            )
        };
        if v["version"] != 1 {
            return Err(invalid());
        }
        let value = Self {
            traffic_tip_enable: v["traffic_tip_enable"].as_bool().ok_or_else(invalid)?,
            traffic_tip_value: v["traffic_tip_value"]
                .as_u64()
                .and_then(|v| u16::try_from(v).ok())
                .ok_or_else(invalid)?,
            traffic_tip_unit: match v["traffic_tip_unit"].as_u64() {
                Some(0) => TrafficUnit::Mb,
                Some(1) => TrafficUnit::Gb,
                _ => return Err(invalid()),
            },
            memory_usage_tip_enable: v["memory_usage_tip_enable"].as_bool().ok_or_else(invalid)?,
            memory_tip_value: v["memory_tip_value"]
                .as_u64()
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(invalid)?,
        };
        value.validate()?;
        Ok(value)
    }
    /// # Errors
    /// Validation or atomic save failure leaves the prior saved settings in place.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(
            &json!({"version":1,"traffic_tip_enable":self.traffic_tip_enable,"traffic_tip_value":self.traffic_tip_value,"traffic_tip_unit":u8::from(self.traffic_tip_unit == TrafficUnit::Gb),"memory_usage_tip_enable":self.memory_usage_tip_enable,"memory_tip_value":self.memory_tip_value}),
        )?;
        let temporary = root.join(format!("notifications.{}.tmp", std::process::id()));
        fs::write(&temporary, bytes)?;
        fs::rename(temporary, root.join("notifications.json"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub title: String,
    pub message: String,
}

/// Submits to the caller's existing tray icon. A successful submission does not
/// promise a visible banner: Windows may suppress or defer it under user policy.
/// # Errors
/// Returns the actual last-error value when supplied by Shell, otherwise an
/// explicit error without a fabricated or stale Windows code.
#[allow(unsafe_code, reason = "audited tray notification boundary")]
pub fn submit_to_tray(
    window: windows::Win32::Foundation::HWND,
    icon_id: u32,
    notification: &Notification,
) -> io::Result<()> {
    use windows::Win32::{
        Foundation::{GetLastError, SetLastError, WIN32_ERROR},
        UI::Shell::{NIF_INFO, NIIF_INFO, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW},
    };
    let mut data = NOTIFYICONDATAW {
        cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).map_err(io::Error::other)?,
        hWnd: window,
        uID: icon_id,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    for (to, from) in data
        .szInfoTitle
        .iter_mut()
        .take(63)
        .zip(notification.title.encode_utf16())
    {
        *to = from;
    }
    for (to, from) in data
        .szInfo
        .iter_mut()
        .take(255)
        .zip(notification.message.encode_utf16())
    {
        *to = from;
    }
    // SAFETY: Shell copies the initialized inline buffers synchronously. Invalid or
    // absent registered icon handles are rejected by Shell without dereferencing Rust memory.
    let (success, code) = unsafe {
        SetLastError(WIN32_ERROR(0));
        let success = Shell_NotifyIconW(NIM_MODIFY, &raw const data).as_bool();
        (success, GetLastError().0)
    };
    if success {
        Ok(())
    } else if code != 0 {
        Err(io::Error::from_raw_os_error(i32::from_ne_bytes(
            code.to_ne_bytes(),
        )))
    } else {
        Err(io::Error::other(
            "Shell_NotifyIconW returned false without an extended error code",
        ))
    }
}

/// One reminder per continuously exceeded threshold. Unavailable observations retain
/// the latch. A real below-threshold value rearms it. Only daily traffic rearms on
/// a local date change; restarting or changing that reminder's settings starts fresh.
pub struct NotificationEngine {
    settings: NotificationSettings,
    date: Option<LocalDate>,
    traffic_exceeded: bool,
    memory_exceeded: bool,
}
impl NotificationEngine {
    /// # Errors
    /// Rejects invalid thresholds.
    pub fn new(settings: NotificationSettings) -> io::Result<Self> {
        settings.validate()?;
        Ok(Self {
            settings,
            date: None,
            traffic_exceeded: false,
            memory_exceeded: false,
        })
    }
    /// Applies already parsed native or imported preferences immediately.
    /// # Errors
    /// Invalid preferences leave the active settings and latches unchanged.
    pub fn apply_settings(&mut self, settings: NotificationSettings) -> io::Result<()> {
        settings.validate()?;
        if (
            settings.traffic_tip_enable,
            settings.traffic_tip_value,
            settings.traffic_tip_unit,
        ) != (
            self.settings.traffic_tip_enable,
            self.settings.traffic_tip_value,
            self.settings.traffic_tip_unit,
        ) {
            self.traffic_exceeded = false;
        }
        if (settings.memory_usage_tip_enable, settings.memory_tip_value)
            != (
                self.settings.memory_usage_tip_enable,
                self.settings.memory_tip_value,
            )
        {
            self.memory_exceeded = false;
        }
        self.settings = settings;
        Ok(())
    }
    #[must_use]
    pub const fn settings(&self) -> &NotificationSettings {
        &self.settings
    }
    /// `today_bytes` is the existing history's total, including directionless imports.
    /// None means unavailable, never zero. This method performs no I/O or OS delivery.
    #[must_use]
    pub fn evaluate(
        &mut self,
        date: LocalDate,
        today_bytes: Option<u64>,
        memory: MemoryReading,
    ) -> Vec<Notification> {
        if self.date != Some(date) {
            self.date = Some(date);
            self.traffic_exceeded = false;
        }
        let mut messages = Vec::new();
        if self.settings.traffic_tip_enable {
            if let Some(bytes) = today_bytes {
                let exceeded = bytes >= self.settings.traffic_threshold_bytes();
                if exceeded && !self.traffic_exceeded {
                    messages.push(Notification { title: crate::localization::text("ui.trafficmonitor_today_s_traffic_reminder").into(), message: crate::localization::format("ui.today_s_traffic_reached_bytes_meeting_the_configured_threshold_1_mb_1024_bytes_1_gb_1024", &[&bytes.to_string(), &self.settings.traffic_tip_value.to_string(), self.settings.traffic_tip_unit.label()]) });
                }
                self.traffic_exceeded = exceeded;
            }
        }
        if self.settings.memory_usage_tip_enable {
            if let MemoryReading::Available {
                used_bytes,
                total_bytes,
            } = memory
            {
                if total_bytes > 0 && used_bytes <= total_bytes {
                    let percent = u128::from(used_bytes) * 100 / u128::from(total_bytes);
                    let exceeded = percent >= u128::from(self.settings.memory_tip_value);
                    if exceeded && !self.memory_exceeded {
                        messages.push(Notification {
                            title: crate::localization::text(
                                "ui.trafficmonitor_memory_usage_reminder",
                            )
                            .into(),
                            message: crate::localization::format(
                                "ui.memory_usage_reached_meeting_the_configured_threshold",
                                &[
                                    &percent.to_string(),
                                    &self.settings.memory_tip_value.to_string(),
                                ],
                            ),
                        });
                    }
                    self.memory_exceeded = exceeded;
                }
            }
        }
        messages
    }
}
