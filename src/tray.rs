//! Fixed Lite notification icon choices; preferences are independent from Shell availability.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub mod native;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraySettings {
    selected: u8,
    pub auto_adapt: bool,
    pub show: bool,
}
impl Default for TraySettings {
    fn default() -> Self {
        Self {
            selected: 0,
            auto_adapt: true,
            show: true,
        }
    }
}
impl TraySettings {
    /// # Errors
    /// Rejects indices outside the fixed host's six-item resource order.
    pub fn new(selected: u8, auto_adapt: bool, show: bool) -> io::Result<Self> {
        if selected > 5 {
            return Err(io::Error::other(crate::localization::text(
                "ui.invalid_tray_icon_index_must_be_0_5",
            )));
        }
        Ok(Self {
            selected,
            auto_adapt,
            show,
        })
    }
    #[must_use]
    pub fn selected(self) -> u8 {
        self.selected
    }
    #[must_use]
    pub fn effective_icon(self, system_light: bool) -> u8 {
        if !self.auto_adapt {
            return self.selected;
        }
        match (self.selected, system_light) {
            (0 | 4, true) => 4,
            (0 | 4, false) => 0,
            (1 | 5, true) => 5,
            (1 | 5, false) => 1,
            _ => self.selected,
        }
    }
    #[must_use]
    pub fn effective_visible(self, access: RecoveryAccess) -> bool {
        self.show || (!access.taskbar_operable && !access.floating_operable)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RecoveryAccess {
    pub taskbar_operable: bool,
    pub floating_operable: bool,
}

/// Notification-area API boundary. Success means Shell accepted this operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayOperation {
    Add(u8),
    Modify(u8),
    Delete,
    SetVersion,
}

#[derive(Clone, Copy, Default)]
pub struct TrayRegistration {
    icon: Option<u8>,
    version4: bool,
}
impl TrayRegistration {
    #[must_use]
    pub fn present(&self) -> bool {
        self.icon.is_some()
    }
    #[must_use]
    pub fn icon(&self) -> Option<u8> {
        self.icon
    }
    #[must_use]
    pub fn version4(&self) -> bool {
        self.version4
    }
    pub fn shell_recreated(&mut self) {
        self.icon = None;
        self.version4 = false;
    }
    /// # Errors
    /// Leaves each observation unchanged when its Shell request fails. A version failure after
    /// a successful add retains registration and retries only the version request next time.
    pub fn reconcile(
        &mut self,
        icon: u8,
        visible: bool,
        mut notify: impl FnMut(TrayOperation) -> Result<(), String>,
    ) -> Result<(), String> {
        if !visible {
            if self.present() {
                notify(TrayOperation::Delete)?;
                self.shell_recreated();
            }
            return Ok(());
        }
        if !self.present() {
            notify(TrayOperation::Add(icon))?;
            self.icon = Some(icon);
        } else if self.icon != Some(icon) {
            notify(TrayOperation::Modify(icon))?;
            self.icon = Some(icon);
        }
        if !self.version4 {
            notify(TrayOperation::SetVersion)?;
            self.version4 = true;
        }
        Ok(())
    }
}

pub struct TrayStore {
    path: PathBuf,
}
impl TrayStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("tray-settings.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Returns a malformed choice or read failure, preserving the original file.
    pub fn load(&self) -> io::Result<TraySettings> {
        let read = || -> io::Result<TraySettings> {
            let bytes = match fs::read(&self.path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(TraySettings::default()),
                Err(e) => return Err(e),
            };
            let value: serde_json::Value = serde_json::from_slice(&bytes)?;
            if value["version"] != 1 {
                return Err(io::Error::other(crate::localization::text(
                    "ui.invalid_tray_settings_version",
                )));
            }
            let settings: TraySettings = serde_json::from_value(value["settings"].clone())?;
            Self::validate(settings)
        };
        read().map_err(|e| io::Error::other(format!("{}: {e}", self.path.display())))
    }
    fn validate(s: TraySettings) -> io::Result<TraySettings> {
        TraySettings::new(s.selected, s.auto_adapt, s.show)
    }
    /// # Errors
    /// Failed durable writes preserve the previously saved choice.
    pub fn save(&self, settings: TraySettings) -> io::Result<()> {
        Self::validate(settings)?;
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut created = false;
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(
                &serde_json::json!({"version":1,"settings":settings}),
            )?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, &self.path)
        })();
        if created && result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result.map_err(|e| io::Error::other(format!("{}: {e}", self.path.display())))
    }
}
