//! Current-user login preference and its explicit Windows Run registration.
#![allow(
    unsafe_code,
    reason = "owned current-user registry handles and copied UTF-16 values"
)]
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR},
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
            REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
            RegSetValueExW,
        },
    },
    core::{PCWSTR, w},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoginSettings {
    pub login_startup_enabled: bool,
    pub process_monitoring_enabled: bool,
}
impl LoginSettings {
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
                        "不支持的登录设置版本；原文件保留。",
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
            let value = serde_json::json!({"version":1,"login_startup_enabled":self.login_startup_enabled,"process_monitoring_enabled":self.process_monitoring_enabled});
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
            Self::Enabled => "实际登录启动项与当前程序匹配。",
            Self::Disabled => "实际登录启动项已关闭。",
            Self::PendingEnable => {
                "已保存希望登录自启的选择，但实际启动项未匹配当前程序；请在登录设置按“应用并保存”完成注册。"
            }
            Self::PendingDisable => {
                "已保存关闭登录自启的选择，但实际启动项仍存在；请在登录设置按“应用并保存”移除。"
            }
        })
    }
}
struct RegistryKey(HKEY);
impl Drop for RegistryKey {
    fn drop(&mut self) {
        // SAFETY: this wrapper exclusively owns a successfully opened registry handle.
        let _ = unsafe { RegCloseKey(self.0) };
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
            io::Error::other(crate::localization::text("启动路径不是有效 Unicode。"))
        })?;
        if !executable.is_absolute() || text.contains(['\0', '"']) {
            return Err(io::Error::other(crate::localization::text(
                "登录启动要求不含引号的完整程序路径。",
            )));
        }
        let command = format!("\"{text}\" --login-startup");
        // Run limits the full command text, not the executable path or REG_SZ storage size.
        // The terminating NUL is added only by set_command when writing the registry value.
        if command.encode_utf16().count() > 260 {
            return Err(io::Error::other(crate::localization::text(
                "登录启动命令超过 Windows Run 的 260 个 UTF-16 代码单元限制；请将程序移至更短的路径。",
            )));
        }
        Ok(command)
    }
    fn open(&self, write: bool) -> io::Result<Option<RegistryKey>> {
        let key: Vec<u16> = self.key.encode_utf16().chain(Some(0)).collect();
        let mut handle = HKEY::default();
        // SAFETY: borrowed key is terminated; output handle is writable and wrapped on success.
        let status = unsafe {
            if write {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    None,
                    None,
                    REG_OPTION_NON_VOLATILE,
                    KEY_QUERY_VALUE | KEY_SET_VALUE,
                    None,
                    &raw mut handle,
                    None,
                )
            } else {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    None,
                    KEY_QUERY_VALUE,
                    &raw mut handle,
                )
            }
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        registry_result(status)?;
        Ok(Some(RegistryKey(handle)))
    }
    /// # Errors
    /// Returns registry read or invalid-value errors. Merely reading never creates a key.
    pub fn command(&self) -> io::Result<Option<String>> {
        let Some(key) = self.open(false)? else {
            return Ok(None);
        };
        let mut kind = REG_SZ;
        let mut buffer = vec![0_u16; 32768];
        let mut bytes = 65536_u32;
        // SAFETY: live handle and aligned writable UTF-16 allocation of exactly bytes capacity.
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                w!("TrafficMonitor-rs"),
                None,
                Some(&raw mut kind),
                Some(buffer.as_mut_ptr().cast()),
                Some(&raw mut bytes),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        registry_result(status)?;
        if kind != REG_SZ || bytes % 2 != 0 {
            return Err(io::Error::other(crate::localization::text(
                "登录启动项不是 REG_SZ。",
            )));
        }
        buffer.truncate(usize::try_from(bytes / 2).map_err(io::Error::other)?);
        if buffer.last() == Some(&0) {
            buffer.pop();
        }
        String::from_utf16(&buffer)
            .map(Some)
            .map_err(io::Error::other)
    }
    /// Call only after an explicit user settings action, never from application startup.
    /// # Errors
    /// Registry failures leave the saved settings untouched.
    pub fn set_command(&self, command: Option<&str>) -> io::Result<()> {
        if command.is_some_and(|value| value.contains('\0')) {
            return Err(io::Error::other(crate::localization::text(
                "启动命令包含 NUL。",
            )));
        }
        let Some(key) = self.open(true)? else {
            return Ok(());
        };
        // SAFETY: live owned key; Windows copies the terminated command during the call.
        let status = unsafe {
            if let Some(command) = command {
                let bytes: Vec<u8> = command
                    .encode_utf16()
                    .chain(Some(0))
                    .flat_map(u16::to_le_bytes)
                    .collect();
                RegSetValueExW(key.0, w!("TrafficMonitor-rs"), None, REG_SZ, Some(&bytes))
            } else {
                RegDeleteValueW(key.0, w!("TrafficMonitor-rs"))
            }
        };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            registry_result(status)
        }
    }
}
fn registry_result(status: WIN32_ERROR) -> io::Result<()> {
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(i32::from_ne_bytes(
            status.0.to_ne_bytes(),
        )))
    }
}
