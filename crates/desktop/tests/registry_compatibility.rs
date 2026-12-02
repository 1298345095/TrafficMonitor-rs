#![allow(
    unsafe_code,
    reason = "malformed registry fixtures use private non-startup keys"
)]
use traffic_monitor_rs::login::LoginStartup;
use windows::Win32::System::Registry::{HKEY, REG_SZ, RegSetValueExW};
use windows_registry::{CURRENT_USER, Key};
use windows_strings::w;

struct Fixture {
    path: String,
    key: Key,
    startup: LoginStartup,
}
impl Fixture {
    fn new(label: &str) -> Self {
        let path = format!(
            r"Software\TrafficMonitor-rs\Tests\FocusedRegistry-{label}-{}",
            std::process::id()
        );
        Self {
            key: CURRENT_USER.create(&path).unwrap(),
            startup: LoginStartup::at_user_key(&path),
            path,
        }
    }
    fn write_raw_string(&self, bytes: &[u8]) {
        // SAFETY: the owned test key and byte slice live through this synchronous copy.
        unsafe {
            RegSetValueExW(
                HKEY(self.key.as_raw()),
                w!("TrafficMonitor-rs"),
                None,
                REG_SZ,
                Some(bytes),
            )
            .ok()
            .unwrap();
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        CURRENT_USER.remove_tree(&self.path).unwrap();
    }
}

#[test]
fn startup_values_require_reg_sz_and_preserve_unicode_and_missing_value_behavior() {
    let fixture = Fixture::new("types");
    assert_eq!(fixture.startup.command().unwrap(), None);
    fixture
        .key
        .set_expand_string("TrafficMonitor-rs", "%TEMP%\\app.exe")
        .unwrap();
    assert!(fixture.startup.command().is_err());
    fixture.key.set_u32("TrafficMonitor-rs", 1).unwrap();
    assert!(fixture.startup.command().is_err());
    let command = r#""C:\应用\网络监控.exe" --login-startup"#;
    fixture.startup.set_command(Some(command)).unwrap();
    assert_eq!(
        fixture.key.get_string("TrafficMonitor-rs").unwrap(),
        command
    );
    assert_eq!(fixture.startup.command().unwrap().as_deref(), Some(command));
    fixture.startup.set_command(None).unwrap();
    fixture.startup.set_command(None).unwrap();
    assert_eq!(fixture.startup.command().unwrap(), None);
}

#[test]
fn startup_reads_preserve_raw_utf16_validation_size_limit_and_one_trailing_nul() {
    let fixture = Fixture::new("encoding");
    for bytes in [&[b'a', 0, 0][..], &[0, 0xd8, 0, 0][..]] {
        fixture.write_raw_string(bytes);
        assert!(fixture.startup.command().is_err());
        assert_eq!(
            fixture.key.get_value("TrafficMonitor-rs").unwrap().as_ref(),
            bytes
        );
    }
    fixture.write_raw_string(&vec![0; 65_538]);
    assert_eq!(
        fixture.startup.command().unwrap_err().raw_os_error(),
        Some(234)
    );
    fixture.write_raw_string(&[b'a', 0, 0, 0, 0, 0]);
    assert_eq!(fixture.startup.command().unwrap().as_deref(), Some("a\0"));
    fixture.write_raw_string(&[b'a', 0]);
    assert_eq!(fixture.startup.command().unwrap().as_deref(), Some("a"));
}
