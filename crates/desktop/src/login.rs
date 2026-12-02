//! Current-user login preference and its explicit Windows Run registration.
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
use windows_registry::{Key, Type};

const STARTUP_VALUE_NAME: &str = "TrafficMonitor-rs";
const MAX_COMMAND_VALUE_BYTES: usize = 65_536;
const ERROR_MORE_DATA: i32 = 234;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoginSettings {
    pub login_startup_enabled: bool,
    pub process_monitoring_enabled: bool,
    pub silent_startup: bool,
}
impl LoginSettings {
    /// Explicit login launches and the saved preference both hide settings, provided
    /// the user has a working monitoring/tray entry from which to reopen them.
    #[must_use]
    pub const fn show_settings_on_start(self, login_launch: bool, has_entry: bool) -> bool {
        !(login_launch || self.silent_startup) || !has_entry
    }

    /// Saves only the silent-start choice, preserving current login and collection preferences.
    /// # Errors
    /// Reports read/save errors without changing Windows startup registration.
    pub fn save_silent_startup(root: &Path, enabled: bool) -> io::Result<Self> {
        let mut settings = Self::load(root)?;
        settings.silent_startup = enabled;
        settings.save(root)?;
        Ok(settings)
    }
    /// Saves an explicit native settings action and applies current-user login registration.
    /// # Errors
    /// Reports load, registry or save errors. Failed saves restore the previous Run value.
    pub fn apply(&self, root: &Path, startup: &LoginStartup, executable: &Path) -> io::Result<()> {
        Self::load(root)?;
        let previous = startup.command()?;
        let command = self
            .login_startup_enabled
            .then(|| LoginStartup::executable_command(executable))
            .transpose()?;
        startup.set_command(command.as_deref())?;
        if let Err(error) = self.save(root) {
            return match startup.set_command(previous.as_deref()) {
                Ok(()) => Err(error),
                Err(rollback) => Err(io::Error::other(format!(
                    "保存失败：{error}；恢复登录启动项失败：{rollback}"
                ))),
            };
        }
        Ok(())
    }
    /// # Errors
    /// Invalid or unreadable saved preferences are reported without modifying them.
    pub fn load(root: &Path) -> io::Result<Self> {
        match fs::read(root.join("login-settings.json")) {
            Ok(bytes) => {
                let value: serde_json::Value = serde_json::from_slice(&bytes)?;
                if value["version"].as_u64() != Some(1) {
                    return Err(io::Error::other(crate::localization::text(
                        "ui.unsupported_sign_in_settings_version_the_original_file_is_retained",
                    )));
                }
                serde_json::from_value(value).map_err(io::Error::other)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }
    /// # Errors
    /// Reports persistence errors; does not change Windows login registration.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        use std::io::Write as _;
        let path = root.join("login-settings.json");
        // Refuse replacing an unreadable/newer document, matching imported-settings preservation.
        Self::load(root)?;
        let temporary = root.join(format!("login-settings.{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let result = (|| {
            let value = serde_json::json!({"version":1,"login_startup_enabled":self.login_startup_enabled,"process_monitoring_enabled":self.process_monitoring_enabled,"silent_startup":self.silent_startup});
            file.write_all(&serde_json::to_vec_pretty(&value)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

pub struct LoginStartup {
    key: String,
}
#[derive(Debug, PartialEq, Eq)]
pub enum LoginRegistrationStatus {
    Enabled,
    Disabled,
    PendingEnable,
    PendingDisable,
}
impl LoginRegistrationStatus {
    #[must_use]
    pub fn description(&self) -> &'static str {
        crate::localization::text(match self {
            Self::Enabled => "ui.the_actual_sign_in_entry_matches_this_program",
            Self::Disabled => "ui.the_actual_sign_in_entry_is_disabled",
            Self::PendingEnable => {
                "ui.the_requested_sign_in_choice_was_saved_but_the_actual_entry_does_not_match_this_program"
            }
            Self::PendingDisable => {
                "ui.the_disabled_sign_in_choice_was_saved_but_an_actual_entry_remains_use_apply_and_save_in"
            }
        })
    }
}
impl Default for LoginStartup {
    fn default() -> Self {
        Self::at_user_key(r"Software\Microsoft\Windows\CurrentVersion\Run")
    }
}
impl LoginStartup {
    /// Reads actual registration independently of the desired saved setting.
    /// # Errors
    /// Reports registry reads or invalid executable paths; never changes registration.
    pub fn status(
        &self,
        settings: LoginSettings,
        executable: &Path,
    ) -> io::Result<LoginRegistrationStatus> {
        let actual = self.command()?;
        if settings.login_startup_enabled {
            Ok(
                if actual.as_deref() == Some(LoginStartup::executable_command(executable)?.as_str())
                {
                    LoginRegistrationStatus::Enabled
                } else {
                    LoginRegistrationStatus::PendingEnable
                },
            )
        } else {
            Ok(if actual.is_none() {
                LoginRegistrationStatus::Disabled
            } else {
                LoginRegistrationStatus::PendingDisable
            })
        }
    }
    /// Explicit key seam permits real registry tests without using a startup location.
    #[must_use]
    pub fn at_user_key(key: &str) -> Self {
        Self { key: key.into() }
    }
    /// # Errors
    /// Reports invalid paths or generated Run commands longer than 260 UTF-16 code units.
    pub fn executable_command(executable: &Path) -> io::Result<String> {
        let text = executable.to_str().ok_or_else(|| {
            io::Error::other(crate::localization::text(
                "ui.the_startup_path_is_not_valid_unicode",
            ))
        })?;
        if !executable.is_absolute() || text.contains(['\0', '"']) {
            return Err(io::Error::other(crate::localization::text(
                "ui.sign_in_startup_requires_a_full_executable_path_without_quotes",
            )));
        }
        let command = format!("\"{text}\" --login-startup");
        // Run limits the full command text, not the executable path or REG_SZ storage size.
        // The terminating NUL is added only by set_command when writing the registry value.
        if command.encode_utf16().count() > 260 {
            return Err(io::Error::other(crate::localization::text(
                "ui.the_sign_in_command_exceeds_the_windows_run_limit_of_260_utf_16_code_units_move_the_prog",
            )));
        }
        Ok(command)
    }
    fn open(&self, write: bool) -> io::Result<Option<Key>> {
        match crate::registry::open_current_user(&self.key, write).map_err(io::Error::from) {
            Ok(key) => Ok(Some(key)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
    /// # Errors
    /// Returns registry read or invalid-value errors. Merely reading never creates a key.
    pub fn command(&self) -> io::Result<Option<String>> {
        let Some(key) = self.open(false)? else {
            return Ok(None);
        };
        let value = match key.get_value(STARTUP_VALUE_NAME).map_err(io::Error::from) {
            Ok(value) => value,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        if value.len() > MAX_COMMAND_VALUE_BYTES {
            return Err(io::Error::from_raw_os_error(ERROR_MORE_DATA));
        }
        // get_string also accepts REG_EXPAND_SZ and trims every trailing NUL.
        // Run registration retains the original strict type, UTF-16 and terminator policy.
        if value.ty() != Type::String || !value.len().is_multiple_of(size_of::<u16>()) {
            return Err(io::Error::other(crate::localization::text(
                "ui.the_sign_in_entry_is_not_reg_sz",
            )));
        }
        let wide = value.as_wide();
        let wide = wide.strip_suffix(&[0]).unwrap_or(wide);
        String::from_utf16(wide).map(Some).map_err(io::Error::other)
    }
    /// Call only after an explicit user settings action, never from application startup.
    /// # Errors
    /// Registry failures leave the saved settings untouched.
    pub fn set_command(&self, command: Option<&str>) -> io::Result<()> {
        if command.is_some_and(|value| value.contains('\0')) {
            return Err(io::Error::other(crate::localization::text(
                "ui.the_startup_command_contains_nul",
            )));
        }
        let Some(key) = self.open(true)? else {
            return Ok(());
        };
        let result = if let Some(command) = command {
            key.set_string(STARTUP_VALUE_NAME, command)
        } else {
            key.remove_value(STARTUP_VALUE_NAME)
        };
        match result.map_err(io::Error::from) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}
