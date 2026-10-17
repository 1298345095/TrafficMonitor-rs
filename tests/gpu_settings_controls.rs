//! Invisible native-control regression for saved and explicit-session GPU choices.
#![allow(
    unsafe_code,
    reason = "owned hidden native fixture and synchronous combo messages"
)]
#[path = "../src/settings_controls.rs"]
#[allow(dead_code, reason = "disk controls have their own native fixture")]
mod settings_controls;

use settings_controls::SettingsControls;
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, SettingsStore},
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    monitor::{GpuCounters, GpuDevice, GpuEngineCounter, Reading},
    user_data::UserData,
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
        // SAFETY: the creating test thread owns this hidden parent and all its controls.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

fn hidden_window() -> HiddenWindow {
    // SAFETY: built-in class, no user pointers, no visible style; all controls remain invisible.
    HiddenWindow(
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("GPU private fixture"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                1120,
                850,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap(),
    )
}

fn counters() -> GpuCounters {
    GpuCounters {
        devices: vec![
            GpuDevice {
                id: "A".into(),
                key: "same-descriptor".into(),
                name: "Identical GPU".into(),
            },
            GpuDevice {
                id: "B".into(),
                key: "same-descriptor".into(),
                name: "Identical GPU".into(),
            },
        ],
        engines: Reading::Available(vec![
            GpuEngineCounter {
                device_id: "A".into(),
                engine_type: "3D".into(),
                percent: Reading::Available(35.0),
            },
            GpuEngineCounter {
                device_id: "B".into(),
                engine_type: "3D".into(),
                percent: Reading::Available(50.0),
            },
        ]),
    }
}

#[test]
fn native_gpu_choice_survives_empty_inventory_until_explicit_reselection() {
    let parent = hidden_window();
    let settings = DisplaySettings::default().with_gpu_device(Some("same-descriptor".into()));
    let controls = SettingsControls::create(parent.0, &settings, "private test").unwrap();
    controls.status("验证 GPU 选择");
    let mut counters = counters();
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(
        controls.read().unwrap().gpu_device(),
        Some("same-descriptor")
    );
    assert_eq!(
        controls.gpu_current_luid(),
        None,
        "saved ambiguous descriptor cannot pick an arbitrary identical GPU"
    );
    // SAFETY: control ID belongs to this hidden parent and index-only messages retain no pointers.
    let combo = unsafe { GetDlgItem(Some(parent.0), 2601) }.unwrap();
    unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(1)), None) };
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(controls.gpu_current_luid().as_deref(), Some("A"));
    assert_eq!(
        counters
            .snapshot_for_device(
                controls.read().unwrap().gpu_device(),
                controls.gpu_current_luid().as_deref()
            )
            .percent,
        Reading::Available(35.0)
    );
    // SAFETY: same owned combo, selecting the second physical entry explicitly.
    unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(2)), None) };
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(controls.gpu_current_luid().as_deref(), Some("B"));
    assert_eq!(
        counters
            .snapshot_for_device(
                controls.read().unwrap().gpu_device(),
                controls.gpu_current_luid().as_deref()
            )
            .percent,
        Reading::Available(50.0)
    );
    let remaining = counters.devices[0].clone();
    counters.devices.retain(|device| device.id == "B");
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(
        controls.gpu_current_luid().as_deref(),
        Some("B"),
        "a surviving explicit adapter must retain its session identity after its identical peer disappears"
    );
    counters.devices.clear();
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(
        controls.gpu_current_luid().as_deref(),
        Some("B"),
        "empty inventory must preserve the explicit session selection"
    );
    counters.devices.push(remaining);
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(
        controls.gpu_current_luid().as_deref(),
        Some("B"),
        "removed explicit duplicate selection must not jump to the remaining identical card"
    );
    assert!(matches!(
        counters
            .snapshot_for_device(
                controls.read().unwrap().gpu_device(),
                controls.gpu_current_luid().as_deref()
            )
            .percent,
        Reading::Unavailable(_)
    ));
    // Applying the controls above must remain unavailable. Only an explicit user
    // selection may adopt A after B -> empty inventory -> A.
    // SAFETY: index-only selection of A in this test's owned native combo.
    unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(1)), None) };
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(
        counters
            .snapshot_for_device(
                controls.read().unwrap().gpu_device(),
                controls.gpu_current_luid().as_deref()
            )
            .percent,
        Reading::Available(35.0)
    );
}

#[test]
fn importing_other_preferences_preserves_saved_and_current_native_gpu_selection() {
    let parent = hidden_window();
    let controls =
        SettingsControls::create(parent.0, &DisplaySettings::default(), "private import test")
            .unwrap();
    let counters = counters();
    controls.update_gpu(&counters.snapshot(None));
    // SAFETY: index-only choice of B in this test's hidden GPU combo.
    let combo = unsafe { GetDlgItem(Some(parent.0), 2601) }.unwrap();
    unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(2)), None) };
    controls.update_gpu(&counters.snapshot(None));
    assert_eq!(controls.gpu_current_luid().as_deref(), Some("B"));
    let root = std::env::temp_dir().join(format!("gpu-native-import-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    SettingsStore::new(&data)
        .save(&controls.read().unwrap())
        .unwrap();
    let source = root.join("source-config.ini");
    let original = b"[general]\nmonitor_time_span=750\n";
    std::fs::write(&source, original).unwrap();
    let imported = HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert!(!imported.has_failures);
    assert_eq!(
        imported.display.unwrap().gpu_device(),
        Some("same-descriptor")
    );
    let reopened = SettingsStore::new(&UserData::open_at(&root).unwrap())
        .load()
        .unwrap()
        .settings;
    assert_eq!(reopened.refresh_ms(), 750);
    assert_eq!(reopened.gpu_device(), Some("same-descriptor"));
    controls.set_settings(&reopened);
    assert_eq!(
        controls.read().unwrap().gpu_device(),
        Some("same-descriptor")
    );
    assert_eq!(controls.gpu_current_luid().as_deref(), Some("B"));
    assert_eq!(
        counters
            .snapshot_for_device(
                reopened.gpu_device(),
                controls.gpu_current_luid().as_deref()
            )
            .percent,
        Reading::Available(50.0)
    );
    assert_eq!(std::fs::read(&source).unwrap(), original);
    std::fs::remove_dir_all(root).unwrap();
}
