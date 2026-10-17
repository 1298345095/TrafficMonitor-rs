//! Owned invisible native fixture; it never touches the live desktop or user settings.
#![allow(
    unsafe_code,
    reason = "owned hidden native fixture and synchronous combo messages"
)]
#[path = "../src/settings_controls.rs"]
#[allow(dead_code, reason = "GPU controls have their own native fixture")]
mod settings_controls;
use settings_controls::SettingsControls;
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    monitor::{DiskCounters, DiskDevice, DiskIdleCounter, Reading},
};
use windows::{
    Win32::{
        Foundation::{HWND, WPARAM},
        UI::WindowsAndMessaging::{
            CB_SETCURSEL, CreateWindowExW, DestroyWindow, GetDlgItem, SendMessageW,
            WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
        },
    },
    core::w,
};
struct HiddenWindow(HWND);
impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: this test thread owns the hidden parent and children.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}
#[test]
fn native_disk_choice_keeps_missing_hardware_until_explicit_reselection() {
    // SAFETY: built-in class and no visible style or user pointers.
    let parent = HiddenWindow(
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("disk private fixture"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                1120,
                1080,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap(),
    );
    let settings = DisplaySettings::default().with_disk_device(Some("serial-A".into()));
    let controls = SettingsControls::create(parent.0, &settings, "test").unwrap();
    let mut counters = DiskCounters {
        devices: vec![DiskDevice {
            instance: "0 C:".into(),
            key: Some("serial-A".into()),
            identity_error: None,
        }],
        idle: Reading::Available(vec![DiskIdleCounter {
            instance: "0 C:".into(),
            idle_percent: Reading::Available(40.0),
        }]),
    };
    controls.update_disk(&counters.snapshot(settings.disk_device()));
    assert_eq!(controls.read().unwrap().disk_device(), Some("serial-A"));
    counters.devices[0].key = Some("serial-B".into());
    controls.update_disk(&counters.snapshot(settings.disk_device()));
    assert_eq!(controls.read().unwrap().disk_device(), Some("serial-A"));
    assert!(matches!(
        counters
            .snapshot(controls.read().unwrap().disk_device())
            .percent,
        Reading::Unavailable(_)
    ));
    // SAFETY: the owned combo has Total, B, then the retained unavailable A choice.
    let combo = unsafe { GetDlgItem(Some(parent.0), 3301) }.unwrap();
    unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(1)), None) };
    controls.update_disk(&counters.snapshot(None));
    assert_eq!(controls.read().unwrap().disk_device(), Some("serial-B"));
    controls.set_settings(&DisplaySettings::default().with_disk_device(Some("serial-A".into())));
    assert_eq!(controls.read().unwrap().disk_device(), Some("serial-A"));
}
