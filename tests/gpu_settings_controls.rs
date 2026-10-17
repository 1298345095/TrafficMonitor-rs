//! Invisible native-control regression for saved and explicit-session GPU choices.
#![allow(
    unsafe_code,
    reason = "owned hidden native fixture and synchronous combo messages"
)]
#[path = "../src/settings_controls.rs"]
mod settings_controls;

use settings_controls::SettingsControls;
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    monitor::{GpuCounters, GpuDevice, GpuEngineCounter, Reading},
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
