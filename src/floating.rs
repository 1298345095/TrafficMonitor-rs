//! Floating window preferences and its UI-thread-owned native view.
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
mod native;
mod skin;
pub use native::{FloatingWindow, foreground_covers_monitor};

pub const SHOW_FLOATING: u16 = 41400;
pub const TOPMOST_FLOATING: u16 = 41401;
pub const LOCK_FLOATING: u16 = 41402;
pub const MOUSE_THROUGH_FLOATING: u16 = 41403;
pub const FULLSCREEN_FLOATING: u16 = 41404;
pub const RECOVER_FLOATING: u16 = 41405;
pub const SHOW_TASKBAR: u16 = 41406;
/// WPARAM=1 identifies an explicit user drag; zero denotes DPI/environment bookkeeping.
pub const FLOATING_CHANGED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 24;

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent persisted user preferences, matching Lite's controls"
)]
pub struct FloatingSettings {
    pub visible: bool,
    pub always_on_top: bool,
    pub locked: bool,
    pub click_through: bool,
    pub hide_fullscreen: bool,
    pub taskbar_visible: bool,
    pub position: Option<(i32, i32)>,
    pub dpi: u32,
}
impl Default for FloatingSettings {
    fn default() -> Self {
        Self {
            visible: true,
            always_on_top: true,
            locked: false,
            click_through: false,
            hide_fullscreen: true,
            taskbar_visible: true,
            position: None,
            dpi: 96,
        }
    }
}

pub struct FloatingSettingsStore {
    path: PathBuf,
}
impl FloatingSettingsStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("floating-settings.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Returns malformed configuration or filesystem failures; leaves the source untouched.
    pub fn load(&self) -> io::Result<FloatingSettings> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(FloatingSettings::default()),
            Err(e) => return Err(e),
        };
        let v: Value = serde_json::from_slice(&bytes)?;
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                crate::localization::text("无效的悬浮窗设置"),
            )
        };
        if v["version"].as_u64() != Some(1) {
            return Err(invalid());
        }
        let boolean = |key: &str| v[key].as_bool().ok_or_else(invalid);
        let position = if v["position"].is_null() {
            None
        } else {
            Some((
                v["position"][0]
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(invalid)?,
                v["position"][1]
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(invalid)?,
            ))
        };
        let dpi = v["dpi"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| (48..=960).contains(n))
            .ok_or_else(invalid)?;
        Ok(FloatingSettings {
            visible: boolean("visible")?,
            always_on_top: boolean("always_on_top")?,
            locked: boolean("locked")?,
            click_through: boolean("click_through")?,
            hide_fullscreen: boolean("hide_fullscreen")?,
            taskbar_visible: boolean("taskbar_visible")?,
            position,
            dpi,
        })
    }
    /// # Errors
    /// Reports write failures; the old settings survive an incomplete write.
    pub fn save(&self, s: &FloatingSettings) -> io::Result<()> {
        let value = json!({"version":1,"visible":s.visible,"always_on_top":s.always_on_top,
            "locked":s.locked,"click_through":s.click_through,"hide_fullscreen":s.hide_fullscreen,
            "taskbar_visible":s.taskbar_visible,"position":s.position,"dpi":s.dpi});
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec_pretty(&value)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }
}

/// Fits the whole floating window inside the nearest monitor's usable work area.
#[must_use]
pub fn fit_position(
    position: (i32, i32),
    size: (i32, i32),
    work: (i32, i32, i32, i32),
) -> (i32, i32) {
    (
        position
            .0
            .clamp(work.0, work.2.saturating_sub(size.0).max(work.0)),
        position
            .1
            .clamp(work.1, work.3.saturating_sub(size.1).max(work.1)),
    )
}
