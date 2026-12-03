#![allow(
    unsafe_code,
    reason = "native test fixture on an isolated, invisible desktop"
)]

use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    monitor::{BaseSnapshot, MemoryReading, NetworkSelection, Reading},
    taskbar::{
        TASKBAR_LAYOUT_MESSAGE, TASKBAR_MENU_MESSAGE, TASKBAR_OPEN_MESSAGE,
        TASKBAR_PROCESS_MESSAGE, TaskbarDisplay,
    },
};

#[test]
fn taskbar_choices_retain_missing_and_primary_device_selections_without_native_controls() {
    use traffic_monitor_rs::taskbar_target::{
        TaskbarTarget, TaskbarTargetPreference as Choice, choice_labels,
    };
    let requested = Choice::Device("device-B".into());
    let target = TaskbarTarget {
        device: "DEVICE-B".into(),
        label: "Display 2".into(),
    };
    let choices = choice_labels(std::slice::from_ref(&target), None, &requested);
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0].0, Choice::Primary);
    assert_eq!(choices[1].0, Choice::Device("DEVICE-B".into()));
    assert_eq!(
        choices
            .iter()
            .position(|(choice, _)| choice.same_target(&requested)),
        Some(1)
    );
    let choices = choice_labels(&[], Some(&target), &requested);
    assert_eq!(choices[1].0, requested);
    assert!(choices[1].1.contains("Display 2"));
    let other = TaskbarTarget {
        device: "device-A".into(),
        label: "Display 3".into(),
    };
    let choices = choice_labels(&[other], None, &requested);
    assert_eq!(choices.last().unwrap().0, requested);
    let choices = choice_labels(&[], None, &Choice::Primary);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].0, Choice::Primary);
}

fn memory_content(memory: MemoryReading) -> traffic_monitor_rs::display_settings::DisplayContent {
    memory_content_with_unit(memory, MemoryUnit::Percent)
}

fn memory_content_with_unit(
    memory: MemoryReading,
    unit: MemoryUnit,
) -> traffic_monitor_rs::display_settings::DisplayContent {
    let settings = DisplaySettings::new(
        vec![MonitorItem::Memory],
        NetworkUnit::Kibibytes,
        unit,
        1000,
    )
    .unwrap();
    settings.content(Some(&BaseSnapshot {
        measured_traffic: None,
        interface_session_traffic: vec![],
        network: Reading::Sampling,
        cpu_percent: Reading::Sampling,
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory,
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    }))
}

#[test]
fn automatic_rate_units_keep_the_same_taskbar_reservation_on_both_hosts() {
    use traffic_monitor_rs::{
        monitor::NetworkRate,
        taskbar_appearance::{Appearance, ThemeState},
    };
    on_host(|host| {
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            let appearance = Appearance::default();
            let settings = DisplaySettings::new(
                vec![MonitorItem::Upload, MonitorItem::Download],
                NetworkUnit::AutomaticBytes,
                MemoryUnit::Percent,
                1000,
            )
            .unwrap();
            let make_content = |rate: Option<f64>| {
                let snapshot = BaseSnapshot {
                    network: rate.map_or(Reading::Sampling, |rate| {
                        Reading::Available(NetworkRate {
                            upload_bytes_per_second: rate,
                            download_bytes_per_second: rate * 0.7,
                        })
                    }),
                    measured_traffic: None,
                    interface_session_traffic: vec![],
                    cpu_percent: Reading::Sampling,
                    gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
                    disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
                    cpu_frequency_ghz: Reading::Sampling,
                    memory: MemoryReading::Unavailable { error_code: 0 },
                    interfaces: vec![],
                    selection: NetworkSelection::Automatic,
                    effective_interfaces: vec![],
                    interval: None,
                };
                appearance.content(
                    settings.content(Some(&snapshot)),
                    Some(&snapshot),
                    1,
                    ThemeState::default(),
                )
            };
            let mut display = TaskbarDisplay::attach(host.root, make_content(None)).unwrap();
            let initial = display.status().unwrap().view;
            for rate in [
                0.0,
                311.9,
                1024.0 * 12.7,
                1_048_576.0 * 1.2,
                1_073_741_824.0,
                667.5,
                0.0,
            ] {
                display.update(make_content(Some(rate))).unwrap();
                display.reconcile().unwrap();
                let status = display.status().unwrap();
                assert_eq!(status.view, initial, "rate={rate}, text={}", status.text);
                assert_pointer_coverage(&display);
            }
            display.detach().unwrap();
        }
    });
}

fn rejects_vertical_numeric_clipping(native: bool) {
    use traffic_monitor_rs::taskbar::DetachOutcome;
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        // SAFETY: configure only this fixture's private vertical hierarchy.
        unsafe {
            let parent = GetParent(host.buttons).unwrap();
            SetWindowPos(
                host.root,
                None,
                -200,
                -200,
                200,
                1000,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            SetWindowPos(parent, None, 0, 40, 200, 800, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
            SetWindowPos(
                host.buttons,
                None,
                0,
                2,
                200,
                798,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        let surface = if native {
            host.native_bridge()
        } else {
            host.buttons
        };
        let original = window_rect(surface);
        let mut appearance = Appearance::default();
        appearance.font.points = 20;
        let memory = MemoryReading::Available {
            used_bytes: 131_072_000_000,
            total_bytes: 262_144_000_000,
        };
        let wide = appearance.content(
            memory_content_with_unit(memory, MemoryUnit::Mebibytes),
            None,
            1,
            ThemeState::default(),
        );
        assert!(wide.text().contains("125000/250000 MiB"));
        let failure = match TaskbarDisplay::attach(host.root, wide.clone()) {
            Ok(display) => {
                drop(display);
                panic!("wide numeric text must not be clipped after splitting");
            }
            Err(error) => error,
        };
        assert!(
            failure.contains("vertical taskbar thickness cannot fit the selected numeric value"),
            "{failure}"
        );
        assert_eq!(
            window_rect(surface),
            original,
            "unsupported thickness must be diagnosed before a foreign reservation"
        );
        let mut display = TaskbarDisplay::attach(
            host.root,
            appearance.content(
                memory_content_with_unit(memory, MemoryUnit::Percent),
                None,
                1,
                ThemeState::default(),
            ),
        )
        .unwrap();
        let before = display.status().unwrap();
        let reserved = window_rect(surface);
        display.update(wide).unwrap();
        assert!(
            display
                .reconcile()
                .unwrap_err()
                .contains("vertical taskbar thickness cannot fit the selected numeric value")
        );
        assert_eq!(display.status().unwrap().window, before.window);
        assert!(
            !display.status().unwrap().visible,
            "an unsupported reading must not remain displayed with clipped digits"
        );
        assert_eq!(
            window_rect(surface),
            reserved,
            "failed layout must not change the existing reservation"
        );
        assert_eq!(display.try_detach().unwrap(), DetachOutcome::Restored);
        assert_eq!(window_rect(surface), original);
        assert_eq!(appearance.font.points, 20);
    });
}

#[test]
fn classic_vertical_rejects_overwide_actual_mib_value_before_reserving() {
    rejects_vertical_numeric_clipping(false);
}

#[test]
fn native_vertical_rejects_overwide_actual_mib_value_before_reserving() {
    rejects_vertical_numeric_clipping(true);
}

#[test]
fn classic_ranking_entry_recovers_visibility_and_input_after_numeric_fit_returns() {
    use traffic_monitor_rs::taskbar::DetachOutcome;
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        // SAFETY: only this isolated fixture's classic hierarchy is changed.
        unsafe {
            let parent = GetParent(host.buttons).unwrap();
            SetWindowPos(
                host.root,
                None,
                -200,
                -200,
                200,
                1000,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            SetWindowPos(parent, None, 0, 40, 200, 800, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
            SetWindowPos(
                host.buttons,
                None,
                0,
                2,
                200,
                798,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        let original = host.buttons_rect();
        let mut appearance = Appearance::default();
        appearance.font.points = 20;
        let memory = MemoryReading::Available {
            used_bytes: 131_072_000_000,
            total_bytes: 262_144_000_000,
        };
        let narrow = appearance.content(
            memory_content_with_unit(memory, MemoryUnit::Percent).with_ranking_area(40),
            None,
            1,
            ThemeState::default(),
        );
        let wide = appearance.content(
            memory_content_with_unit(memory, MemoryUnit::Mebibytes).with_ranking_area(40),
            None,
            1,
            ThemeState::default(),
        );
        let mut display = TaskbarDisplay::attach(host.root, narrow.clone()).unwrap();
        let view = display.status().unwrap().window;
        let ranking = display.ranking_area().unwrap();
        let input = display.interaction_window();
        assert_eq!(input, view);
        assert!(unsafe { IsWindowVisible(ranking) }.as_bool());
        display.update(wide).unwrap();
        assert!(
            display
                .reconcile()
                .unwrap_err()
                .contains("vertical taskbar thickness cannot fit the selected numeric value")
        );
        assert!(!display.status().unwrap().visible);
        assert!(!unsafe { IsWindowVisible(ranking) }.as_bool());
        assert!(!unsafe { IsWindowVisible(input) }.as_bool());
        display.update(narrow).unwrap();
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().window, view);
        assert_eq!(display.ranking_area(), Some(ranking));
        assert!(display.status().unwrap().visible);
        assert_eq!(display.interaction_window(), input);
        assert_eq!(window_rect(input), display.status().unwrap().view);
        assert!(
            unsafe { IsWindowVisible(ranking) }.as_bool(),
            "the existing ranking entry must be shown with the recovered view"
        );
        // SAFETY: only the recovered fixture-owned ranking entry receives this scalar message.
        unsafe {
            SendMessageW(
                ranking,
                WM_LBUTTONUP,
                Some(WPARAM(0)),
                Some(LPARAM(1 | (1 << 16))),
            );
            let mut message = MSG::default();
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_PROCESS_MESSAGE,
                    TASKBAR_PROCESS_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            assert_eq!(message.wParam, WPARAM(2));
        }
        assert_eq!(display.detach().unwrap(), DetachOutcome::Restored);
        assert_eq!(host.buttons_rect(), original);
        assert!(!unsafe { IsWindow(Some(ranking)) }.as_bool());
    });
}

#[test]
fn secondary_target_switch_releases_old_classic_strip_before_new_reservation() {
    on_host(|host| {
        let secondary = secondary_host(host);
        let primary_original = host.buttons_rect();
        let secondary_original = secondary.buttons_rect();
        let mut display = TaskbarDisplay::attach_to(
            host.root,
            DisplaySettings::default().content(None),
            secondary.root,
        )
        .unwrap();
        assert_eq!(display.status().unwrap().root, secondary.root);
        assert_eq!(host.buttons_rect(), primary_original);
        assert!(secondary.buttons_rect().right < secondary_original.right);
        display.reconcile_to(host.root).unwrap();
        assert_eq!(secondary.buttons_rect(), secondary_original);
        assert_eq!(display.status().unwrap().root, host.root);
        assert!(host.buttons_rect().right < primary_original.right);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), primary_original);
    });
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one native target-switch scenario checks DPI and both original root leases"
)]
fn native_secondary_switch_preserves_target_dpi_and_restores_both_root_leases() {
    use traffic_monitor_rs::taskbar::ReconcileOutcome;
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    use windows::Win32::UI::HiDpi::{
        AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_UNAWARE, GetWindowDpiAwarenessContext,
        SetThreadDpiAwarenessContext,
    };
    fn target_rect(window: HWND, root: HWND) -> RECT {
        // SAFETY: compare only fixture-owned rectangles in the root's coordinate context.
        unsafe {
            let previous = SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(root));
            let bounds = window_rect(window);
            SetThreadDpiAwarenessContext(previous);
            bounds
        }
    }
    on_host(|host| {
        let primary_bridge = host.native_bridge();
        // SAFETY: change only this fixture thread while creating its secondary root. This
        // exercises distinct window contexts without assuming two physical monitor DPIs.
        let previous = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE) };
        let secondary = secondary_host(host);
        let secondary_bridge = secondary.native_bridge();
        unsafe {
            SetThreadDpiAwarenessContext(previous);
        }
        let primary_original = window_rect(primary_bridge);
        let secondary_original = target_rect(secondary_bridge, secondary.root);
        let content = Appearance::default().content(
            DisplaySettings::default()
                .content(None)
                .with_ranking_area(100),
            None,
            0,
            ThemeState::default(),
        );
        let mut display = TaskbarDisplay::attach_to(host.root, content, secondary.root).unwrap();
        let first = display.status().unwrap();
        let old_input = display.interaction_window();
        assert_eq!(old_input, first.window);
        assert_eq!(
            target_rect(old_input, secondary.root),
            target_rect(first.window, secondary.root)
        );
        assert_eq!(first.root, secondary.root);
        assert_eq!(first.parent, secondary.root);
        assert!(
            unsafe {
                AreDpiAwarenessContextsEqual(
                    GetWindowDpiAwarenessContext(first.window),
                    GetWindowDpiAwarenessContext(secondary.root),
                )
            }
            .as_bool()
        );
        assert!(first.view.left < 0 && first.view.top < 0);
        // SAFETY: metadata only for the fixture-owned target root and child.
        assert_eq!(first.dpi, unsafe {
            windows::Win32::UI::HiDpi::GetDpiForWindow(secondary.root)
        });
        let area = target_rect(display.ranking_area().unwrap(), secondary.root);
        assert_eq!(
            area.right - area.left,
            100 * i32::try_from(first.dpi).unwrap() / 96
        );
        assert_eq!(window_rect(primary_bridge), primary_original);
        assert_eq!(
            display.reconcile_to(secondary.root).unwrap(),
            ReconcileOutcome::Unchanged
        );
        assert_eq!(
            display.reconcile_to(host.root).unwrap(),
            ReconcileOutcome::Recovered
        );
        assert_eq!(
            target_rect(secondary_bridge, secondary.root),
            secondary_original
        );
        let next = display.status().unwrap();
        assert!(!unsafe { IsWindow(Some(old_input)).as_bool() });
        assert_eq!(display.interaction_window(), next.window);
        assert_eq!(
            target_rect(display.interaction_window(), host.root),
            target_rect(next.window, host.root)
        );
        assert_eq!(next.root, host.root);
        assert_eq!(next.parent, host.root);
        assert!(
            unsafe {
                AreDpiAwarenessContextsEqual(
                    GetWindowDpiAwarenessContext(next.window),
                    GetWindowDpiAwarenessContext(host.root),
                )
            }
            .as_bool()
        );
        assert_ne!(next.window, first.window);
        assert_eq!(next.dpi, unsafe {
            windows::Win32::UI::HiDpi::GetDpiForWindow(host.root)
        });
        display.detach().unwrap();
        assert_eq!(window_rect(primary_bridge), primary_original);
        assert_eq!(
            target_rect(secondary_bridge, secondary.root),
            secondary_original
        );
    });
}

#[test]
fn secondary_attach_failure_keeps_old_strip_released_and_retry_owns_one_view() {
    on_host(|host| {
        let secondary = secondary_host(host);
        let original = host.buttons_rect();
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        // SAFETY: a competing toolbar is simulated using only the private fixture's child windows.
        let occupant = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("other toolbar"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                30,
                30,
                Some(GetParent(secondary.buttons).unwrap()),
                None,
                None,
                None,
            )
        }
        .unwrap();
        assert!(display.reconcile_to(secondary.root).is_err());
        assert_eq!(host.buttons_rect(), original);
        assert!(display.status().is_err());
        unsafe {
            DestroyWindow(occupant).unwrap();
        }
        display.reconcile_to(secondary.root).unwrap();
        assert_eq!(display.status().unwrap().root, secondary.root);
        assert_eq!(host.buttons_rect(), original);
        display.detach().unwrap();
    });
}

#[test]
fn classic_retarget_retries_the_old_release_before_attaching_the_new_root() {
    on_host(|host| {
        let secondary = secondary_host(host);
        let old_original = host.buttons_rect();
        let new_original = secondary.buttons_rect();
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let view = display.status().unwrap().window;
        let old_applied = host.buttons_rect();
        VETO_POSITION_WINDOW.set(host.buttons.0 as isize);
        let first = display.reconcile_to(secondary.root);
        let second = display.reconcile_to(secondary.root);
        assert!(
            first.is_err(),
            "the first failed old release must refuse the new root"
        );
        assert!(
            second.is_err(),
            "a failed old release must remain pending across retries"
        );
        assert_eq!(host.buttons_rect(), old_applied);
        assert_eq!(secondary.buttons_rect(), new_original);
        assert_eq!(
            display.status().unwrap().window,
            view,
            "retain the original witness while retrying release"
        );
        VETO_POSITION_WINDOW.set(0);
        display.reconcile_to(secondary.root).unwrap();
        assert_eq!(host.buttons_rect(), old_original);
        assert_eq!(display.status().unwrap().root, secondary.root);
        display.detach().unwrap();
        assert_eq!(secondary.buttons_rect(), new_original);
    });
}

#[test]
fn native_retarget_release_veto_keeps_witness_until_release_or_real_host_takeover() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let secondary = secondary_host(host);
        let original = window_rect(bridge);
        let new_original = secondary.buttons_rect();
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let view = display.status().unwrap().window;
        let applied = window_rect(bridge);
        VETO_POSITION_WINDOW.set(bridge.0 as isize);
        let first = display.reconcile_to(secondary.root);
        let second = display.reconcile_to(secondary.root);
        assert!(
            first.is_err(),
            "the first failed old release must refuse the new root"
        );
        assert!(
            second.is_err(),
            "the second attempt must retry the old release"
        );
        assert_eq!(window_rect(bridge), applied);
        assert_eq!(secondary.buttons_rect(), new_original);
        assert_eq!(display.status().unwrap().window, view);
        // SAFETY: destroy only the fixture-owned view. Witness loss alone is not host takeover.
        unsafe {
            DestroyWindow(view).unwrap();
        }
        assert!(display.reconcile_to(secondary.root).is_err());
        assert_eq!(window_rect(bridge), applied);
        assert_eq!(secondary.buttons_rect(), new_original);
        VETO_POSITION_WINDOW.set(0);
        // SAFETY: simulate a real host layout reset using only the private root's bridge.
        unsafe {
            SetWindowPos(
                bridge,
                None,
                0,
                0,
                original.right - original.left,
                original.bottom - original.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        display.reconcile_to(secondary.root).unwrap();
        assert_eq!(window_rect(bridge), original);
        assert_eq!(display.status().unwrap().root, secondary.root);
        display.detach().unwrap();
    });
}

#[test]
fn failed_release_drop_destroys_its_live_witness_before_freeing_callback_state() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let secondary = secondary_host(host);
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let view = display.status().unwrap().window;
        VETO_POSITION_WINDOW.set(bridge.0 as isize);
        assert!(display.reconcile_to(secondary.root).is_err());
        drop(display);
        // SAFETY: metadata read for the fixture-owned child, after final cleanup.
        assert!(!unsafe { IsWindow(Some(view)) }.as_bool());
        VETO_POSITION_WINDOW.set(0);
    });
}

#[test]
fn retryable_hide_keeps_the_old_owner_available_before_a_later_target_change() {
    on_host(|host| {
        let secondary = secondary_host(host);
        let original = host.buttons_rect();
        let new_original = secondary.buttons_rect();
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let view = display.status().unwrap().window;
        VETO_POSITION_WINDOW.set(host.buttons.0 as isize);
        assert!(display.try_detach().is_err());
        assert!(display.reconcile_to(secondary.root).is_err());
        assert_eq!(display.status().unwrap().window, view);
        assert_eq!(secondary.buttons_rect(), new_original);
        VETO_POSITION_WINDOW.set(0);
        display.try_detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
        assert!(display.status().is_err());
        display.reconcile_to(secondary.root).unwrap();
        assert_eq!(display.status().unwrap().root, secondary.root);
        display.detach().unwrap();
    });
}

fn secondary_host(primary: &Host) -> Host {
    // SAFETY: every window belongs to the existing fixture's non-input desktop.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
        for name in [w!("Shell_SecondaryTrayWnd"), w!("WorkerW")] {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(fixture_proc),
                hInstance: instance,
                lpszClassName: name,
                ..Default::default()
            });
        }
        let root = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("Shell_SecondaryTrayWnd"),
            w!("secondary fixture"),
            WS_POPUP | WS_VISIBLE,
            -1400,
            -200,
            1200,
            60,
            None,
            None,
            Some(instance),
            None,
        )
        .unwrap();
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("WorkerW"),
            w!("secondary fixture"),
            WS_CHILD | WS_VISIBLE,
            20,
            0,
            1160,
            60,
            Some(root),
            None,
            Some(instance),
            None,
        )
        .unwrap();
        let buttons = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("MSTaskSwWClass"),
            w!("secondary fixture"),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            1160,
            60,
            Some(parent),
            None,
            Some(instance),
            None,
        )
        .unwrap();
        Host {
            desktop: primary.desktop,
            root,
            buttons,
        }
    }
}

#[test]
fn native_bridge_reserves_measured_content_and_ranking_at_root_left_edge() {
    on_host(|host| {
        let legacy = host.buttons_rect();
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let settings = DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let display =
            TaskbarDisplay::attach(host.root, settings.content(None).with_ranking_area(100))
                .unwrap();
        let status = display.status().unwrap();
        assert_eq!(
            status.parent, host.root,
            "hidden legacy list must select the native bridge"
        );
        assert_eq!(status.view.left, original.left);
        assert_eq!(status.view.top, original.top);
        assert_eq!(status.view.bottom, original.bottom);
        assert!(status.visible && status.is_child);
        let ranking = window_rect(display.ranking_area().unwrap());
        assert_eq!(ranking.left, status.view.right);
        assert_eq!(
            ranking.right - ranking.left,
            100 * i32::try_from(status.dpi).unwrap() / 96
        );
        let reserved = window_rect(bridge);
        eprintln!(
            "private_native_fixture=true; dpi={}; root={original:?}; view={:?}; ranking={ranking:?}; bridge={reserved:?}",
            status.dpi, status.view
        );
        assert_eq!(reserved.left, ranking.right);
        assert_eq!(reserved.right, original.right);
        assert_eq!(
            host.buttons_rect(),
            legacy,
            "native path must leave hidden legacy geometry alone"
        );
        // SAFETY: native menu/ranking messages target only fixture-owned HWNDs.
        unsafe {
            SendMessageW(
                status.window,
                WM_CONTEXTMENU,
                Some(WPARAM(0)),
                Some(LPARAM(123)),
            );
            let mut message = MSG::default();
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_MENU_MESSAGE,
                    TASKBAR_MENU_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            assert_eq!(message.lParam, LPARAM(123));
            SendMessageW(
                display.ranking_area().unwrap(),
                WM_LBUTTONUP,
                Some(WPARAM(0)),
                Some(LPARAM(1)),
            );
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_PROCESS_MESSAGE,
                    TASKBAR_PROCESS_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            assert_eq!(message.wParam, WPARAM(2));
        }
        display.detach().unwrap();
        assert_eq!(window_rect(bridge), original);
    });
}

fn window_rect(window: HWND) -> RECT {
    let mut value = RECT::default();
    // SAFETY: tests pass only their own private-desktop windows.
    unsafe { GetWindowRect(window, &raw mut value).unwrap() };
    value
}

#[test]
fn native_autohide_translation_retains_the_witness_and_restores_at_the_current_origin() {
    use traffic_monitor_rs::taskbar::{DetachOutcome, ReconcileOutcome};
    on_host(|host| {
        let bridge = host.native_bridge();
        let mut display = TaskbarDisplay::attach(
            host.root,
            DisplaySettings::default()
                .content(None)
                .with_ranking_area(80),
        )
        .unwrap();
        let original = window_rect(host.root);
        let witness = display.status().unwrap().window;
        let applied = window_rect(bridge);
        // SAFETY: translate only the private desktop's fixture, without changing its client size.
        unsafe {
            SetWindowPos(
                host.root,
                None,
                -4000,
                -3000,
                original.right - original.left,
                original.bottom - original.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Unchanged);
        assert_eq!(display.status().unwrap().window, witness);
        let hidden = window_rect(host.root);
        assert_eq!(
            window_rect(bridge).left - hidden.left,
            applied.left - original.left
        );
        assert_eq!(display.try_detach().unwrap(), DetachOutcome::Restored);
        assert_eq!(window_rect(bridge), hidden);
    });
}

#[test]
fn classic_autohide_detach_restores_the_current_parent_before_destroying_the_witness() {
    use traffic_monitor_rs::taskbar::DetachOutcome;
    on_host(|host| {
        let original = host.buttons_rect();
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let root = window_rect(host.root);
        // SAFETY: only the private fixture is translated and hidden; no input desktop is changed.
        unsafe {
            SetWindowPos(
                host.root,
                None,
                -4000,
                -3000,
                root.right - root.left,
                root.bottom - root.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            let _ = ShowWindow(host.root, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
        }
        assert_eq!(display.try_detach().unwrap(), DetachOutcome::Restored);
        let restored = host.buttons_rect();
        assert_eq!(restored.left, original.left - 4100);
        assert_eq!(restored.right, original.right - 4100);
        assert_eq!(restored.top, original.top - 3200);
        assert_eq!(restored.bottom, original.bottom - 3200);
    });
}

#[test]
fn classic_vertical_stacks_process_items_and_reserves_height_with_ranking_below() {
    use traffic_monitor_rs::taskbar::DetachOutcome;
    on_host(|host| {
        // SAFETY: rearrange only this fixture's known classic hierarchy into a left-edge shape.
        unsafe {
            let parent = GetParent(host.buttons).unwrap();
            SetWindowPos(
                host.root,
                None,
                -160,
                -200,
                160,
                1000,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            SetWindowPos(parent, None, 0, 40, 160, 800, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
            SetWindowPos(
                host.buttons,
                None,
                0,
                2,
                160,
                798,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        let original = host.buttons_rect();
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let display =
            TaskbarDisplay::attach(host.root, settings.content(None).with_ranking_area(40))
                .unwrap();
        let status = display.status().unwrap();
        let ranking = window_rect(display.ranking_area().unwrap());
        assert_eq!(host.buttons_rect().bottom, status.view.top);
        assert_eq!(host.buttons_rect().right, original.right);
        assert_eq!(status.view.left, original.left);
        assert_eq!(status.view.right, original.right);
        assert_eq!(ranking.top, status.view.bottom);
        assert_eq!(ranking.bottom, original.bottom);
        let height = status.view.bottom - status.view.top;
        // SAFETY: send scalar mouse messages only to this fixture's owned child.
        unsafe {
            for (direction, y) in [(0, height / 4), (1, height * 3 / 4)] {
                SendMessageW(
                    status.window,
                    WM_LBUTTONUP,
                    Some(WPARAM(0)),
                    Some(LPARAM(5 | ((y as isize) << 16))),
                );
                let mut message = MSG::default();
                assert!(
                    PeekMessageW(
                        &raw mut message,
                        Some(host.root),
                        TASKBAR_PROCESS_MESSAGE,
                        TASKBAR_PROCESS_MESSAGE,
                        PM_REMOVE
                    )
                    .as_bool()
                );
                assert_eq!(message.wParam, WPARAM(direction));
            }
        }
        assert_eq!(display.detach().unwrap(), DetachOutcome::Restored);
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn native_vertical_known_full_bridge_reserves_top_and_restores_after_hidden_relayout() {
    use traffic_monitor_rs::taskbar::{DetachOutcome, ReconcileOutcome};
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        // SAFETY: this private full-root bridge fixture is a geometry contract, not an Explorer compatibility claim.
        unsafe {
            SetWindowPos(
                host.root,
                None,
                -120,
                -200,
                120,
                1000,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let settings = DisplaySettings::default();
        let mut appearance = Appearance::default();
        let mut display = TaskbarDisplay::attach(
            host.root,
            appearance.content(
                settings.content(None).with_ranking_area(40),
                None,
                1,
                ThemeState::default(),
            ),
        )
        .unwrap();
        let first = display.status().unwrap();
        let ranking = window_rect(display.ranking_area().unwrap());
        assert_eq!(first.view.top, original.top);
        assert_eq!(first.view.left, original.left);
        assert_eq!(first.view.right, original.right);
        assert_eq!(ranking.top, first.view.bottom);
        assert_eq!(window_rect(bridge).top, ranking.bottom);
        assert_eq!(window_rect(bridge).bottom, original.bottom);
        // Hide the parent and change content size. The child must stay parented, ready for reveal.
        unsafe {
            let _ = ShowWindow(host.root, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
        }
        appearance.font.points = 14;
        appearance.layout.horizontal = true;
        display
            .update(appearance.content(
                settings.content(None).with_ranking_area(40),
                None,
                1,
                ThemeState::default(),
            ))
            .unwrap();
        assert_eq!(
            display.reconcile().unwrap(),
            ReconcileOutcome::LayoutChanged
        );
        assert_eq!(display.status().unwrap().window, first.window);
        assert!(!display.status().unwrap().visible);
        unsafe {
            let _ = ShowWindow(host.root, SW_SHOWNOACTIVATE);
        }
        display.reconcile().unwrap();
        assert!(display.status().unwrap().visible);
        assert_eq!(display.detach().unwrap(), DetachOutcome::Restored);
        assert_eq!(window_rect(bridge), original);
    });
}

#[test]
fn orientation_switch_keeps_the_saved_content_arrangement_for_return_to_horizontal() {
    use traffic_monitor_rs::taskbar::ReconcileOutcome;
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        let settings = DisplaySettings::new(
            vec![MonitorItem::Cpu, MonitorItem::Memory],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut appearance = Appearance::default();
        let mut display = TaskbarDisplay::attach(
            host.root,
            appearance.content(settings.content(None), None, 1, ThemeState::default()),
        )
        .unwrap();
        let paired = display.status().unwrap().view;
        let parent = unsafe { GetParent(host.buttons).unwrap() };
        // SAFETY: simulate shell reset on docking changes only on the invisible fixture desktop.
        unsafe {
            SetWindowPos(
                host.root,
                None,
                1920,
                -100,
                120,
                1000,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            SetWindowPos(parent, None, 0, 40, 120, 800, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
            SetWindowPos(
                host.buttons,
                None,
                0,
                2,
                120,
                798,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Recovered);
        let vertical = display.status().unwrap();
        appearance.layout.horizontal = true;
        display
            .update(appearance.content(settings.content(None), None, 1, ThemeState::default()))
            .unwrap();
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().window, vertical.window);
        assert_eq!(
            display.status().unwrap().view,
            vertical.view,
            "content arrangement must not change shell docking"
        );
        unsafe {
            SetWindowPos(
                host.root,
                None,
                100,
                200,
                1000,
                60,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            SetWindowPos(parent, None, 40, 0, 800, 60, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
            SetWindowPos(
                host.buttons,
                None,
                2,
                0,
                798,
                60,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Recovered);
        let single_row = display.status().unwrap().view;
        assert!(
            single_row.right - single_row.left > paired.right - paired.left,
            "saved horizontal content arrangement must resume after returning to horizontal shell"
        );
        display.detach().unwrap();
    });
}

#[test]
fn native_bridge_reflows_absolutely_and_recovers_only_its_owned_view() {
    use traffic_monitor_rs::{
        taskbar::ReconcileOutcome,
        taskbar_appearance::{Appearance, ThemeState},
    };
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let settings = DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut appearance = Appearance::default();
        let narrow = appearance.content(settings.content(None), None, 1, ThemeState::default());
        let mut display = TaskbarDisplay::attach(host.root, narrow.clone()).unwrap();
        let small = display.status().unwrap().view;
        assert_pointer_coverage(&display);
        appearance.font.points = 20;
        display
            .update(appearance.content(
                settings.content(None).with_ranking_area(80),
                None,
                1,
                ThemeState::default(),
            ))
            .unwrap();
        assert_eq!(
            display.reconcile().unwrap(),
            ReconcileOutcome::LayoutChanged
        );
        let wide = display.status().unwrap().view;
        assert_pointer_coverage(&display);
        assert!(wide.right - wide.left > small.right - small.left);
        let area = window_rect(display.ranking_area().unwrap());
        assert_eq!(window_rect(bridge).left, area.right);
        assert_eq!(window_rect(bridge).right, original.right);
        let applied = window_rect(bridge);
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Unchanged);
        assert_eq!(window_rect(bridge), applied);
        // SAFETY: only fixture-owned HWNDs on its non-input desktop are mutated.
        unsafe {
            DestroyWindow(display.status().unwrap().window).unwrap();
        }
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Recovered);
        assert_pointer_coverage(&display);
        assert_eq!(
            window_rect(bridge),
            applied,
            "lost child must not reserve twice"
        );
        display.update(narrow).unwrap();
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().view, small);
        assert_pointer_coverage(&display);
        assert!(display.ranking_area().is_none());
        assert_eq!(window_rect(bridge).left, small.right);
        display.detach().unwrap();
        assert_eq!(window_rect(bridge), original);
    });
}

#[test]
fn native_bridge_reacquires_a_full_reset_but_preserves_a_third_party_rectangle() {
    use traffic_monitor_rs::taskbar::{DetachOutcome, ReconcileOutcome};
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let applied = window_rect(bridge);
        // SAFETY: simulate only this private fixture host's layout decisions.
        unsafe {
            SetWindowPos(
                bridge,
                None,
                0,
                0,
                original.right - original.left,
                original.bottom - original.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Recovered);
        assert_eq!(window_rect(bridge), applied);
        unsafe {
            SetWindowPos(
                bridge,
                None,
                applied.left - original.left + 7,
                0,
                applied.right - applied.left - 7,
                applied.bottom - applied.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        let foreign = window_rect(bridge);
        assert!(display.reconcile().is_err());
        assert_eq!(window_rect(bridge), foreign);
        assert_eq!(display.detach().unwrap(), DetachOutcome::LayoutChanged);
        assert_eq!(window_rect(bridge), foreign);
    });
}

#[test]
fn native_bridge_rebuilds_for_a_new_root_generation() {
    use traffic_monitor_rs::taskbar::ReconcileOutcome;
    on_host(|host| {
        host.native_bridge();
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        // SAFETY: destroy and reconstruct only fixture-owned shell-shaped windows.
        unsafe {
            DestroyWindow(host.root).unwrap();
        }
        let (root, buttons) = rebuilt_windows();
        let next = Host {
            desktop: host.desktop,
            root,
            buttons,
        };
        let bridge = next.native_bridge();
        let original = window_rect(bridge);
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Recovered);
        assert_eq!(display.status().unwrap().root, root);
        assert_eq!(display.status().unwrap().parent, root);
        display.detach().unwrap();
        assert_eq!(window_rect(bridge), original);
    });
}

#[test]
fn native_bridge_root_layout_and_bridge_replacement_require_fresh_discovery() {
    use traffic_monitor_rs::taskbar::ReconcileOutcome;
    on_host(|host| {
        let bridge = host.native_bridge();
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        // SAFETY: simulate geometry and HWND generation changes only in the private fixture.
        unsafe {
            SetWindowPos(
                host.root,
                None,
                100,
                200,
                1200,
                72,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            SetWindowPos(bridge, None, 0, 0, 1200, 72, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
        }
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Recovered);
        let resized = display.status().unwrap().view;
        assert_eq!(resized.left, 100);
        assert_eq!(resized.bottom, 272);
        assert_eq!(window_rect(bridge).left, resized.right);
        assert_eq!(window_rect(bridge).right, 1300);
        unsafe {
            DestroyWindow(bridge).unwrap();
        }
        assert!(
            display.reconcile().is_err(),
            "hidden legacy skeleton cannot replace a missing bridge"
        );
        let replacement = host.native_bridge();
        let original = window_rect(replacement);
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Recovered);
        assert_eq!(
            window_rect(replacement).left,
            display.status().unwrap().view.right
        );
        display.detach().unwrap();
        assert_eq!(window_rect(replacement), original);
    });
}

#[test]
fn native_bridge_presence_keeps_a_visible_classic_surface_on_the_classic_path() {
    on_host(|host| {
        let original = host.buttons_rect();
        let bridge = host.native_bridge();
        let bridge_original = window_rect(bridge);
        // SAFETY: make this fixture's legacy task-list surface actually usable.
        unsafe {
            let list =
                FindWindowExW(Some(host.buttons), None, w!("MSTaskListWClass"), None).unwrap();
            let _ = ShowWindow(list, SW_SHOWNOACTIVATE);
        }
        let display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        assert_ne!(display.status().unwrap().parent, host.root);
        assert!(host.buttons_rect().right < original.right);
        assert_eq!(window_rect(bridge), bridge_original);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn native_bridge_with_a_legacy_container_but_no_list_is_ambiguous_without_writes() {
    on_host(|host| {
        let legacy = host.buttons_rect();
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        // SAFETY: remove only this fixture's inner task-list surface.
        unsafe {
            DestroyWindow(
                FindWindowExW(Some(host.buttons), None, w!("MSTaskListWClass"), None).unwrap(),
            )
            .unwrap();
        }
        assert!(
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).is_err()
        );
        assert_eq!(host.buttons_rect(), legacy);
        assert_eq!(window_rect(bridge), original);
    });
}

#[test]
fn native_bridge_placeholder_with_zero_width_and_height_allows_measured_attachment() {
    use traffic_monitor_rs::taskbar::ReconcileOutcome;
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let legacy = host.buttons_rect();
        let placeholder = host.native_placeholder(0, 0);
        let empty = window_rect(placeholder);
        assert_eq!((empty.right - empty.left, empty.bottom - empty.top), (0, 0));
        let mut display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let status = display.status().unwrap();
        assert_eq!(status.parent, host.root);
        assert!(status.visible && status.is_child);
        assert_eq!(window_rect(bridge).left, status.view.right);
        assert_eq!(window_rect(bridge).right, original.right);
        assert_eq!(display.reconcile().unwrap(), ReconcileOutcome::Unchanged);
        display.detach().unwrap();
        assert_eq!(window_rect(bridge), original);
        assert_eq!(host.buttons_rect(), legacy);
        assert_eq!(window_rect(placeholder), empty);
    });
}

#[test]
fn native_bridge_placeholder_with_any_nonzero_extent_is_rejected_without_writes() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let legacy = host.buttons_rect();
        for (width, height) in [(20, 20), (0, 20), (20, 0)] {
            let placeholder = host.native_placeholder(width, height);
            assert!(
                TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None))
                    .is_err()
            );
            assert_eq!(window_rect(bridge), original);
            assert_eq!(host.buttons_rect(), legacy);
            // SAFETY: destroy only this fixture-owned placeholder before the next case.
            unsafe {
                DestroyWindow(placeholder).unwrap();
            }
        }
    });
}

#[test]
fn native_bridge_placeholder_exception_does_not_allow_unknown_zero_extent_children() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let legacy = host.buttons_rect();
        // SAFETY: only a fixture-owned, unrelated zero-size child is created on its private desktop.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("unknown empty control"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                0,
                0,
                Some(host.root),
                None,
                None,
                None,
            )
            .unwrap();
        }
        assert!(
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).is_err()
        );
        assert_eq!(window_rect(bridge), original);
        assert_eq!(host.buttons_rect(), legacy);
    });
}

#[test]
fn native_bridge_refuses_preexisting_shift_and_unknown_visible_root_occupants() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        // SAFETY: all geometry/children belong to the fixture.
        unsafe {
            SetWindowPos(
                bridge,
                None,
                40,
                0,
                original.right - original.left - 40,
                original.bottom - original.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        let shifted = window_rect(bridge);
        assert!(
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).is_err()
        );
        assert_eq!(window_rect(bridge), shifted);
        unsafe {
            SetWindowPos(
                bridge,
                None,
                0,
                0,
                original.right - original.left,
                original.bottom - original.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("competing toolbar"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                30,
                30,
                Some(host.root),
                None,
                None,
                None,
            )
            .unwrap();
        }
        assert!(
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).is_err()
        );
        assert_eq!(window_rect(bridge), original);
    });
}

#[test]
fn native_bridge_attach_failure_restores_before_destroying_its_witness() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        FAIL_NATIVE_ATTACH.set(true);
        TRACE_NATIVE_RESTORE.set(true);
        assert!(
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).is_err()
        );
        assert_eq!(window_rect(bridge), original);
        assert!(
            NATIVE_RESTORE_SAW_VIEW.get(),
            "rollback must retain the owned view witness"
        );
        // SAFETY: query only fixture root's owned child class.
        unsafe {
            assert!(
                FindWindowExW(
                    Some(host.root),
                    None,
                    w!("TrafficMonitorRs.Taskbar.v1"),
                    None
                )
                .is_err()
            );
        }
    });
}

#[test]
fn native_bridge_detach_without_owned_witness_never_restores_foreign_geometry() {
    use traffic_monitor_rs::taskbar::DetachOutcome;
    on_host(|host| {
        let bridge = host.native_bridge();
        let display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let applied = window_rect(bridge);
        // SAFETY: destroy only this fixture's monitor child.
        unsafe {
            DestroyWindow(display.status().unwrap().window).unwrap();
        }
        assert_eq!(display.detach().unwrap(), DetachOutcome::LayoutChanged);
        assert_eq!(window_rect(bridge), applied);
    });
}

#[test]
fn native_bridge_restore_rejects_a_root_layout_change_during_the_write() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let display =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        RESIZE_ROOT_ON_NATIVE_RESTORE.set(true);
        assert!(
            display.detach().is_err(),
            "a matching bridge rectangle cannot verify a changed root generation/layout"
        );
        assert_eq!(window_rect(bridge), original);
        assert_eq!(window_rect(host.root).right, original.right + 100);
        // SAFETY: only the fixture root is queried; error cleanup still removes its owned view.
        unsafe {
            assert!(
                FindWindowExW(
                    Some(host.root),
                    None,
                    w!("TrafficMonitorRs.Taskbar.v1"),
                    None
                )
                .is_err()
            );
        }
    });
}

thread_local! {
    static VETO_POSITION_WINDOW: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static FAIL_NATIVE_ATTACH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TRACE_NATIVE_RESTORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static NATIVE_RESTORE_SAW_VIEW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static RESIZE_ROOT_ON_NATIVE_RESTORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[test]
fn process_rows_and_ranking_area_double_clicks_never_post_a_host_shortcut() {
    on_host(|host| {
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let display =
            TaskbarDisplay::attach(host.root, settings.content(None).with_ranking_area(100))
                .unwrap();
        let status = display.status().unwrap();
        // SAFETY: these messages target only fixture-owned windows on the invisible desktop.
        unsafe {
            for view in [status.window, display.ranking_area().unwrap()] {
                SendMessageW(
                    view,
                    WM_LBUTTONDBLCLK,
                    Some(WPARAM(0)),
                    Some(LPARAM(1 | (1 << 16))),
                );
                let mut message = MSG::default();
                assert!(
                    !PeekMessageW(
                        &raw mut message,
                        Some(host.root),
                        TASKBAR_OPEN_MESSAGE,
                        TASKBAR_OPEN_MESSAGE,
                        PM_REMOVE
                    )
                    .as_bool()
                );
            }
        }
        display.detach().unwrap();
    });
}

#[test]
fn all_monitor_items_fit_without_panicking_when_frequency_adds_a_third_column() {
    on_host(|host| {
        let original = host.buttons_rect();
        let four =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let four_bounds = four.status().unwrap().view;
        four.detach().unwrap();
        let settings = DisplaySettings::new(
            vec![
                MonitorItem::Upload,
                MonitorItem::Download,
                MonitorItem::Cpu,
                MonitorItem::Memory,
                MonitorItem::CpuFrequency,
            ],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let display = TaskbarDisplay::attach(host.root, settings.content(None)).unwrap();
        let status = display.status().unwrap();
        assert_eq!(
            status.text,
            "上传 采样中    下载 采样中    CPU 采样中    内存 不可用    CPU频率 采样中"
        );
        assert!(status.view.left >= original.left);
        assert!(status.view.right - status.view.left > four_bounds.right - four_bounds.left + 80);
        assert_eq!(status.view.right, original.right);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn appearance_font_is_used_for_native_measurement_update_and_recovery() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        let original = host.buttons_rect();
        let settings = DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut appearance = Appearance::default();
        appearance.font.face = "Consolas".into();
        let small = appearance.content(settings.content(None), None, 1, ThemeState::default());
        let mut display = TaskbarDisplay::attach(host.root, small.clone()).unwrap();
        let small_width =
            display.status().unwrap().view.right - display.status().unwrap().view.left;
        appearance.font.points = 18;
        display
            .update(appearance.content(settings.content(None), None, 1, ThemeState::default()))
            .unwrap();
        display.reconcile().unwrap();
        let large = display.status().unwrap();
        assert!(
            large.view.right - large.view.left > small_width + 30,
            "same-DPI font changes must use the new font when measuring the reservation"
        );
        // SAFETY: destroy only the fixture's own monitor child, never Explorer.
        unsafe {
            DestroyWindow(large.window).unwrap();
        }
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().view, large.view);
        display.update(small).unwrap();
        display.reconcile().unwrap();
        assert_eq!(
            display.status().unwrap().view.right - display.status().unwrap().view.left,
            small_width
        );
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn appearance_reflows_long_labels_and_digits_without_reserving_runtime_process_names() {
    use traffic_monitor_rs::{
        process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        process_ranking::ProcessRanking,
        taskbar_appearance::{Appearance, ThemeState},
    };
    on_host(|host| {
        let original = host.buttons_rect();
        let settings = DisplaySettings::new(
            vec![MonitorItem::Cpu, MonitorItem::Memory],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut appearance = Appearance::default();
        let mut display = TaskbarDisplay::attach(
            host.root,
            appearance.content(settings.content(None), None, 1, ThemeState::default()),
        )
        .unwrap();
        let first = display.status().unwrap().view;
        appearance.item_mut(MonitorItem::Cpu).label = Some("long custom CPU label: ".repeat(2));
        appearance.layout.horizontal = true;
        appearance.layout.digits = 7;
        display
            .update(appearance.content(settings.content(None), None, 1, ThemeState::default()))
            .unwrap();
        display.reconcile().unwrap();
        let wide = display.status().unwrap().view;
        let text = display.status().unwrap().text;
        assert!(wide.right - wide.left > first.right - first.left + 100);
        assert_eq!(
            display.reconcile().unwrap(),
            traffic_monitor_rs::taskbar::ReconcileOutcome::Unchanged
        );
        appearance.layout.digits = 3;
        display
            .update(appearance.content(settings.content(None), None, 1, ThemeState::default()))
            .unwrap();
        display.reconcile().unwrap();
        let narrow = display.status().unwrap().view;
        assert!(narrow.right - narrow.left <= wide.right - wide.left);
        assert_eq!(display.status().unwrap().text, text);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let appearance = Appearance::default();
        let mut ranking = ProcessRanking::default();
        let mut snapshot = ProcessSnapshot {
            session_id: 320,
            sequence: 1,
            interval_ns: 1_000_000_000,
            state: CaptureState::Available,
            processes: vec![ProcessTraffic {
                identity: ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(100),
                    name: "short.exe".into(),
                },
                upload_bytes: 1024,
                download_bytes: 0,
            }],
            ..ProcessSnapshot::idle()
        };
        ranking.observe(Some(&snapshot));
        let mut display = TaskbarDisplay::attach(
            host.root,
            appearance.content(
                settings.content_with_processes(None, &ranking, true),
                None,
                2,
                ThemeState::default(),
            ),
        )
        .unwrap();
        let before = display.status().unwrap().view;
        snapshot.sequence = 2;
        snapshot.processes[0].identity.name = "long-runtime-name-without-spaces-".repeat(20);
        ranking.observe(Some(&snapshot));
        display
            .update(appearance.content(
                settings.content_with_processes(None, &ranking, true),
                None,
                3,
                ThemeState::default(),
            ))
            .unwrap();
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().view, before);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn total_and_today_reach_both_native_views_without_sampling_or_owning_history() {
    use traffic_monitor_rs::{
        floating::{FloatingSettings, FloatingWindow},
        monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
        taskbar_appearance::{Appearance, ThemeState},
    };
    on_host(|host| {
        let original = host.buttons_rect();
        let settings = DisplaySettings::new(
            vec![MonitorItem::TotalSpeed, MonitorItem::TodayTraffic],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut snapshot = BaseSnapshot {
            network: Reading::Available(NetworkRate {
                upload_bytes_per_second: 1024.0,
                download_bytes_per_second: 3072.0,
            }),
            measured_traffic: None,
            interface_session_traffic: vec![],
            cpu_percent: Reading::Sampling,
            gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
            disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
            cpu_frequency_ghz: Reading::Sampling,
            memory: MemoryReading::Unavailable { error_code: 0 },
            interfaces: vec![],
            selection: NetworkSelection::Automatic,
            effective_interfaces: vec![],
            interval: None,
        };
        let content = Appearance::default().content(
            settings
                .content(Some(&snapshot))
                .with_today_traffic(Some(1_048_576)),
            Some(&snapshot),
            1,
            ThemeState::default(),
        );
        let expected = content.text();
        let taskbar = TaskbarDisplay::attach(host.root, content.clone()).unwrap();
        let floating =
            FloatingWindow::create(host.root, FloatingSettings::default(), content).unwrap();
        let window_text = |hwnd| {
            let mut buffer = [0u16; 512];
            // SAFETY: the fixture owns this live HWND on this thread and supplies an
            // initialized, bounded UTF-16 buffer for the synchronous copy.
            let length = unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut buffer)
            };
            String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap()])
        };
        assert_eq!(taskbar.status().unwrap().text, expected);
        assert_eq!(window_text(floating.hwnd()), expected);
        snapshot.network = Reading::Unavailable("fixture gap".into());
        let gap = settings.content(Some(&snapshot)).with_today_traffic(None);
        taskbar.update(gap.clone()).unwrap();
        floating.update(gap).unwrap();
        assert_eq!(
            taskbar.status().unwrap().text,
            "总网速 不可用    今日流量 不可用"
        );
        assert_eq!(
            window_text(floating.hwnd()),
            "总网速 不可用    今日流量 不可用"
        );
        taskbar.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
        drop(floating);
    });
}

#[test]
fn taskbar_uses_composition_without_a_color_key_on_both_hosts() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, Colors, ThemeState};
    fn check(display: &TaskbarDisplay, _colors: &Colors) {
        let window = display.status().unwrap().window;
        // SAFETY: only style metadata of this private-desktop owned child is inspected.
        unsafe {
            let style = GetWindowLongW(window, GWL_EXSTYLE).cast_unsigned();
            assert_ne!(style & WS_EX_NOREDIRECTIONBITMAP.0, 0);
            assert_eq!(style & WS_EX_LAYERED.0, 0);
            assert!(GetLayeredWindowAttributes(window, None, None, None).is_err());
        }
    }
    on_host(|host| {
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            let mut appearance = Appearance::default();
            let colors = appearance.resolved_colors(ThemeState::default());
            assert!(colors.is_background_transparent());
            let content = |appearance: &Appearance| {
                appearance.content(
                    DisplaySettings::default().content(None),
                    None,
                    1,
                    ThemeState::default(),
                )
            };
            let mut display = TaskbarDisplay::attach(host.root, content(&appearance)).unwrap();
            check(&display, &colors);
            for transparent in [false, true] {
                appearance.colors.set_background_transparent(transparent);
                appearance.colors.set_background(0x12_34_56);
                display.update(content(&appearance)).unwrap();
                check(&display, &appearance.colors);
                // SAFETY: destroy only our fixture's owned child to exercise production recovery.
                unsafe { DestroyWindow(display.status().unwrap().window).unwrap() };
                display.reconcile().unwrap();
                check(&display, &appearance.colors);
            }
            display.detach().unwrap();
        }
    });
}

#[test]
fn repeated_presets_keep_one_live_composition_view_on_both_taskbar_hosts() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            let mut appearance = Appearance::default();
            let content = |appearance: &Appearance| {
                appearance.content(
                    memory_content(MemoryReading::Available {
                        used_bytes: 40,
                        total_bytes: 100,
                    }),
                    None,
                    1,
                    ThemeState::default(),
                )
            };
            let mut display = TaskbarDisplay::attach(host.root, content(&appearance)).unwrap();
            for index in [0, 1, 2, 3, 2, 1, 0, 3] {
                appearance.apply_preset(index).unwrap();
                display.update(content(&appearance)).unwrap();
                display.reconcile().unwrap();
                let window = display.status().unwrap().window;
                // SAFETY: finish painting only our private fixture's owned child.
                unsafe {
                    windows::Win32::Graphics::Gdi::UpdateWindow(window)
                        .ok()
                        .unwrap();
                }
                // RGB/Alpha are checked through actual GPU readback in taskbar::paint::tests.
                assert_eq!(display.status().unwrap().text, content(&appearance).text());
                assert_eq!(display.interaction_window(), window);
                assert_pointer_coverage(&display);
            }
            display.detach().unwrap();
        }
    });
}

#[test]
fn transparent_entry_reserves_configured_width_and_remains_clickable_without_process_rows() {
    on_host(|host| {
        let content = DisplaySettings::default().content(None);
        let display = TaskbarDisplay::attach(host.root, content.clone()).unwrap();
        let before = display.status().unwrap().view;
        display.detach().unwrap();
        let display = TaskbarDisplay::attach(host.root, content.with_ranking_area(100)).unwrap();
        let status = display.status().unwrap();
        let area = display.ranking_area().unwrap();
        let mut bounds = RECT::default();
        // SAFETY: both windows belong to this private desktop's fixture.
        unsafe {
            GetWindowRect(area, &raw mut bounds).unwrap();
        }
        assert_eq!(
            bounds.right - bounds.left,
            i32::try_from(status.dpi).unwrap() * 100 / 96
        );
        assert_eq!(bounds.left, status.view.right);
        assert_eq!(bounds.right, before.right);
        assert_eq!(host.buttons_rect().right, status.view.left);
        // A non-layered composition child is visually transparent and retains rectangular input.
        unsafe {
            assert!(GetLayeredWindowAttributes(area, None, None, None).is_err());
            assert_ne!(
                GetWindowLongW(area, GWL_EXSTYLE).cast_unsigned() & WS_EX_NOREDIRECTIONBITMAP.0,
                0
            );
            SendMessageW(area, WM_LBUTTONUP, None, Some(LPARAM(1)));
        }
        let mut message = MSG::default();
        assert!(
            unsafe {
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_PROCESS_MESSAGE,
                    TASKBAR_PROCESS_MESSAGE,
                    PM_REMOVE,
                )
            }
            .as_bool()
        );
        assert_eq!(message.wParam.0, 2);
        display.detach().unwrap();
        assert!(!unsafe { IsWindow(Some(area)) }.as_bool());
    });
}

#[test]
fn chosen_content_changes_reserved_width_once_and_survives_child_recovery() {
    on_host(|host| {
        let original = host.buttons_rect();
        let cpu = DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut display = TaskbarDisplay::attach(host.root, cpu.content(None)).unwrap();
        let narrow = display.status().unwrap().view;
        let all = DisplaySettings::default();
        display.update(all.content(None)).unwrap();
        display.reconcile().unwrap();
        let wide = display.status().unwrap();
        assert!(wide.view.right - wide.view.left > narrow.right - narrow.left);
        assert_eq!(host.buttons_rect().right, wide.view.left);
        assert_eq!(wide.view.right, original.right);
        // SAFETY: this fixture owns the child window on its own invisible desktop.
        unsafe {
            DestroyWindow(wide.window).unwrap();
        }
        assert!(display.update(cpu.content(None)).is_err());
        display.reconcile().unwrap();
        let recovered = display.status().unwrap();
        assert_eq!(recovered.text, "CPU 采样中");
        assert_eq!(recovered.view, narrow);
        assert_eq!(host.buttons_rect().right, narrow.left);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        StationsAndDesktops::{
            CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop,
        },
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::*,
};
use windows_strings::{PCWSTR, w};

struct Host {
    desktop: HDESK,
    root: HWND,
    buttons: HWND,
}

#[test]
fn shell_layout_events_hide_stale_views_and_request_layout_without_a_timer() {
    shell_layout_events(0);
}

#[test]
fn shell_layout_events_also_hide_and_reposition_the_transparent_ranking_area() {
    shell_layout_events(60);
}

#[test]
fn native_shell_layout_events_rearm_after_rebuilding_the_owned_view() {
    on_host(|host| {
        let bridge = host.native_bridge();
        let original = window_rect(bridge);
        let mut display = TaskbarDisplay::attach(
            host.root,
            DisplaySettings::default()
                .content(None)
                .with_ranking_area(60),
        )
        .unwrap();
        for _ in 0..3 {
            let previous = display.interaction_window();
            // SAFETY: emulate the Shell resetting this fixture's native bridge to full width.
            unsafe {
                SetWindowPos(
                    bridge,
                    None,
                    0,
                    0,
                    original.right - original.left,
                    original.bottom - original.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
                .unwrap();
            }
            wait_for_shell_layout_request(host.root, &display);
            assert!(!display.status().unwrap().visible);
            display.reconcile().unwrap();
            let current = display.status().unwrap();
            assert!(current.visible);
            assert_ne!(current.window, previous);
            assert_eq!(
                window_rect(bridge).left,
                window_rect(display.ranking_area().unwrap()).right
            );
            assert_pointer_coverage(&display);
        }
        display.detach().unwrap();
        assert_eq!(window_rect(bridge), original);
    });
}

fn wait_for_shell_layout_request(controller: HWND, display: &TaskbarDisplay) {
    // No taskbar timer exists in this fixture. Only a real host event may request layout.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while std::time::Instant::now() < deadline {
        let mut message = MSG::default();
        if unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if message.hwnd == controller && message.message == TASKBAR_LAYOUT_MESSAGE {
                assert_eq!(message.wParam.0, display.interaction_window().0 as usize);
                return;
            }
            unsafe {
                DispatchMessageW(&raw const message);
            }
        } else {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    panic!("host resize must request layout without waiting for polling");
}

fn shell_layout_events(ranking_width: u16) {
    on_host(|host| {
        let parent = unsafe { GetParent(host.buttons).unwrap() };
        let initial = window_rect(parent);
        let mut display = TaskbarDisplay::attach(
            host.root,
            DisplaySettings::default()
                .content(None)
                .with_ranking_area(ranking_width),
        )
        .unwrap();
        // Match notification icons returning one at a time, then a shell button-layout reset.
        for step in 1..=4 {
            unsafe {
                let mut origin = windows::Win32::Foundation::POINT {
                    x: initial.left,
                    y: initial.top,
                };
                windows::Win32::Graphics::Gdi::ScreenToClient(host.root, &raw mut origin)
                    .ok()
                    .unwrap();
                SetWindowPos(
                    parent,
                    None,
                    origin.x,
                    origin.y,
                    initial.right - initial.left - step * 36,
                    initial.bottom - initial.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
                .unwrap();
                SetWindowPos(
                    host.buttons,
                    None,
                    2,
                    0,
                    initial.right - initial.left - step * 36 - 2,
                    initial.bottom - initial.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
                .unwrap();
            }
            wait_for_shell_layout_request(host.root, &display);
            assert!(
                !display.status().unwrap().visible,
                "stale view must be hidden before controller reconciliation"
            );
            if let Some(area) = display.ranking_area() {
                assert!(!unsafe { IsWindowVisible(area) }.as_bool());
            }
            display.reconcile().unwrap();
            let status = display.status().unwrap();
            assert!(status.visible);
            let right = display.ranking_area().map_or(status.view.right, |area| {
                assert!(unsafe { IsWindowVisible(area) }.as_bool());
                let bounds = window_rect(area);
                assert_eq!(bounds.left, status.view.right);
                bounds.right
            });
            assert_eq!(right, window_rect(parent).right);
            assert_eq!(host.buttons_rect().right, status.view.left);
            assert_pointer_coverage(&display);
            // Drain the events generated by our own SetWindowPos calls. They must not cause
            // another hide/reconcile loop after the final geometry has been published.
            let stable_until = std::time::Instant::now() + std::time::Duration::from_millis(30);
            while std::time::Instant::now() < stable_until {
                let mut message = MSG::default();
                if unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    assert_ne!(
                        message.message, TASKBAR_LAYOUT_MESSAGE,
                        "stable layout must not self-trigger"
                    );
                    unsafe {
                        DispatchMessageW(&raw const message);
                    }
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
            assert!(display.status().unwrap().visible);
        }
    });
}

unsafe extern "system" fn fixture_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if message == WM_WINDOWPOSCHANGING && VETO_POSITION_WINDOW.get() == hwnd.0 as isize {
        // SAFETY: Windows supplies this synchronous WINDOWPOS; the fixture vetoes only its own window.
        unsafe {
            (*(lp.0 as *mut WINDOWPOS)).flags |= SWP_NOMOVE | SWP_NOSIZE;
        }
    }
    if message == WM_WINDOWPOSCHANGED {
        // SAFETY: only fixture class callbacks enter here; owned child receives synchronous paint
        // to cover reentrancy during foreign layout, without any physical desktop interaction.
        unsafe {
            if let Ok(root) = GetParent(hwnd)
                && let Ok(view) =
                    FindWindowExW(Some(root), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
            {
                SendMessageW(view, WM_PAINT, None, None);
                if FAIL_NATIVE_ATTACH.replace(false) {
                    let bounds = window_rect(view);
                    SetWindowPos(
                        view,
                        None,
                        0,
                        0,
                        bounds.right - bounds.left + 1,
                        bounds.bottom - bounds.top,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                    .unwrap();
                } else if window_rect(hwnd).left == window_rect(root).left {
                    if TRACE_NATIVE_RESTORE.get() {
                        NATIVE_RESTORE_SAW_VIEW.set(true);
                    }
                    if RESIZE_ROOT_ON_NATIVE_RESTORE.replace(false) {
                        let bounds = window_rect(root);
                        SetWindowPos(
                            root,
                            None,
                            bounds.left,
                            bounds.top,
                            bounds.right - bounds.left + 100,
                            bounds.bottom - bounds.top,
                            SWP_NOACTIVATE | SWP_NOZORDER,
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
    // SAFETY: forward the OS-supplied arguments unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

impl Host {
    fn native_placeholder(&self, width: i32, height: i32) -> HWND {
        // SAFETY: create only a same-process direct child on this fixture's non-input desktop.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(fixture_proc),
                hInstance: instance,
                lpszClassName: w!("TrayDummySearchControl"),
                ..Default::default()
            };
            RegisterClassW(&raw const class);
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("TrayDummySearchControl"),
                w!("empty shell placeholder"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                width,
                height,
                Some(self.root),
                None,
                Some(instance),
                None,
            )
            .unwrap()
        }
    }

    fn native_bridge(&self) -> HWND {
        // SAFETY: register/create only fixture windows on this thread's non-input desktop.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
            for name in [
                w!("Windows.UI.Composition.DesktopWindowContentBridge"),
                w!("MSTaskListWClass"),
            ] {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(fixture_proc),
                    hInstance: instance,
                    lpszClassName: name,
                    ..Default::default()
                };
                RegisterClassW(&raw const class);
            }
            let mut bounds = RECT::default();
            GetClientRect(self.root, &raw mut bounds).unwrap();
            let bridge = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Windows.UI.Composition.DesktopWindowContentBridge"),
                w!("native bridge fixture"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                bounds.right,
                bounds.bottom,
                Some(self.root),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("MSTaskListWClass"),
                w!("hidden legacy list"),
                WS_CHILD,
                0,
                0,
                798,
                60,
                Some(self.buttons),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            bridge
        }
    }

    fn new() -> Self {
        // SAFETY: test threads have no windows before switching to their own desktop.
        // No SwitchDesktop call is made; the user's input desktop remains untouched.
        unsafe {
            let name: Vec<u16> = format!(
                "TrafficMonitorRs.Test.{}.{}",
                std::process::id(),
                GetCurrentThreadId()
            )
            .encode_utf16()
            .chain(Some(0))
            .collect();
            let desktop = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                0x01ff,
                None,
            )
            .unwrap();
            SetThreadDesktop(desktop).unwrap();
            if std::thread::current()
                .name()
                .is_some_and(|name| name.starts_with("native_"))
            {
                windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                    windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                );
            }
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
            for name in [
                w!("Shell_TrayWnd"),
                w!("ReBarWindow32"),
                w!("MSTaskSwWClass"),
            ] {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(fixture_proc),
                    hInstance: instance,
                    lpszClassName: name,
                    ..Default::default()
                };
                RegisterClassW(&raw const class);
            }
            let root = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Shell_TrayWnd"),
                w!("fixture"),
                WS_POPUP | WS_VISIBLE,
                100,
                200,
                1000,
                60,
                None,
                None,
                Some(instance),
                None,
            )
            .unwrap();
            let rebar = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("ReBarWindow32"),
                w!("fixture"),
                WS_CHILD | WS_VISIBLE,
                40,
                0,
                800,
                60,
                Some(root),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            let buttons = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("MSTaskSwWClass"),
                w!("fixture"),
                WS_CHILD | WS_VISIBLE,
                2,
                0,
                798,
                60,
                Some(rebar),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            Self {
                desktop,
                root,
                buttons,
            }
        }
    }

    fn buttons_rect(&self) -> RECT {
        let mut rect = RECT::default();
        // SAFETY: the fixture owns this live child window and the output rectangle.
        unsafe {
            GetWindowRect(self.buttons, &raw mut rect).unwrap();
        }
        rect
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // SAFETY: every fixture-owned window is destroyed here. The one-test child process then
        // exits; do not switch its thread back while native controls may retain helper windows.
        unsafe {
            if IsWindow(Some(self.root)).as_bool() {
                DestroyWindow(self.root).unwrap();
            }
        }
    }
}

fn on_host(test: impl FnOnce(&Host)) {
    // Desktop association and registered classes are process-wide Win32 resources. Each behavior
    // runs in its own process so the Rust test runner's other threads cannot retain the fixture.
    if std::env::var_os("TM_TASKBAR_FIXTURE_CHILD").is_none() {
        let current = std::thread::current();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                current.name().unwrap(),
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_TASKBAR_FIXTURE_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let host = Host::new();
    let desktop = host.desktop;
    test(&host);
    drop(host);
    // SAFETY: our windows are gone; if the test runner still holds a desktop association, process
    // termination immediately after this single test releases that last reference as well.
    let _ = unsafe { CloseDesktop(desktop) };
}

fn rebuilt_windows() -> (HWND, HWND) {
    // SAFETY: these classes were registered by Host; all windows stay on its invisible desktop.
    unsafe {
        let root = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("Shell_TrayWnd"),
            w!("rebuilt"),
            WS_POPUP | WS_VISIBLE,
            100,
            200,
            1000,
            60,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("ReBarWindow32"),
            w!("rebuilt"),
            WS_CHILD | WS_VISIBLE,
            40,
            0,
            800,
            60,
            Some(root),
            None,
            None,
            None,
        )
        .unwrap();
        let buttons = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("MSTaskSwWClass"),
            w!("rebuilt"),
            WS_CHILD | WS_VISIBLE,
            2,
            0,
            798,
            60,
            Some(parent),
            None,
            None,
            None,
        )
        .unwrap();
        (root, buttons)
    }
}

#[test]
fn live_memory_is_a_child_inside_the_taskbar_reserved_region() {
    on_host(|host| {
        let before = host.buttons_rect();
        let display = TaskbarDisplay::attach(
            host.root,
            memory_content(MemoryReading::Available {
                used_bytes: 40,
                total_bytes: 100,
            }),
        )
        .unwrap();
        let status = display.status().unwrap();
        assert_eq!(status.text, "内存 40%");
        assert_eq!(status.view.top, before.top);
        assert_eq!(status.view.bottom, before.bottom);
        assert_eq!(status.view.right, before.right);
        assert!(status.view.left > before.left);
        assert_eq!(host.buttons_rect().right, status.view.left);
        assert!(status.is_child);
    });
}

#[test]
fn updated_memory_and_unavailability_replace_content_without_another_reservation() {
    on_host(|host| {
        let display = TaskbarDisplay::attach(
            host.root,
            memory_content(MemoryReading::Available {
                used_bytes: 40,
                total_bytes: 100,
            }),
        )
        .unwrap();
        let reserved = host.buttons_rect();
        let original_view = display.status().unwrap().view;
        display
            .update(memory_content(MemoryReading::Available {
                used_bytes: 63,
                total_bytes: 100,
            }))
            .unwrap();
        assert_eq!(display.status().unwrap().text, "内存 63%");
        display
            .update(memory_content(MemoryReading::Unavailable { error_code: 5 }))
            .unwrap();
        assert_eq!(display.status().unwrap().text, "内存 不可用");
        assert_eq!(host.buttons_rect(), reserved);
        assert_eq!(display.status().unwrap().view, original_view);
    });
}

#[test]
fn repeated_taskbar_frames_skip_native_updates_and_failed_updates_retry() {
    use std::cell::Cell;
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    use windows::Win32::{
        Foundation::{ERROR_ACCESS_DENIED, SetLastError},
        UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    };
    thread_local! {
        static TEXT_UPDATES: Cell<usize> = const { Cell::new(0) };
        static REJECT_UPDATE: Cell<bool> = const { Cell::new(false) };
    }
    unsafe extern "system" fn observe_text(
        hwnd: HWND,
        message: u32,
        wp: WPARAM,
        lp: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        if message == WM_SETTEXT {
            TEXT_UPDATES.set(TEXT_UPDATES.get() + 1);
            if REJECT_UPDATE.replace(false) {
                // SAFETY: set only this fixture thread's error for the rejected native call.
                unsafe { SetLastError(ERROR_ACCESS_DENIED) };
                return LRESULT(0);
            }
        }
        // SAFETY: forward the same-thread callback's unmodified native arguments.
        unsafe { DefSubclassProc(hwnd, message, wp, lp) }
    }
    on_host(|host| {
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            TEXT_UPDATES.set(0);
            REJECT_UPDATE.set(false);
            let mut appearance = Appearance::default();
            let content = |appearance: &Appearance, observation| {
                appearance.content(
                    memory_content(MemoryReading::Available {
                        used_bytes: 40,
                        total_bytes: 100,
                    }),
                    None,
                    observation,
                    ThemeState::default(),
                )
            };
            let mut display = TaskbarDisplay::attach(host.root, content(&appearance, 1)).unwrap();
            let window = display.status().unwrap().window;
            // SAFETY: the subclass lives on this fixture's owned child and retains no pointers.
            assert!(unsafe { SetWindowSubclass(window, Some(observe_text), 37, 0) }.as_bool());
            display.update(content(&appearance, 1)).unwrap();
            display.update(content(&appearance, 1)).unwrap();
            assert_eq!(TEXT_UPDATES.get(), 0);

            display.update(content(&appearance, 2)).unwrap();
            assert_eq!(TEXT_UPDATES.get(), 1, "new observations must reach the graph");
            appearance.colors.graph ^= 0x00_00_ff;
            display.update(content(&appearance, 2)).unwrap();
            assert_eq!(TEXT_UPDATES.get(), 2, "appearance changes must be presented");

            REJECT_UPDATE.set(true);
            assert!(display.update(content(&appearance, 3)).is_err());
            assert_eq!(TEXT_UPDATES.get(), 3);
            display.update(content(&appearance, 3)).unwrap();
            assert_eq!(TEXT_UPDATES.get(), 4, "a failed equal frame must retry");
            display.update(content(&appearance, 3)).unwrap();
            assert_eq!(TEXT_UPDATES.get(), 4);
            // SAFETY: remove our subclass and destroy only this fixture's child window.
            unsafe {
                assert!(RemoveWindowSubclass(window, Some(observe_text), 37).as_bool());
                DestroyWindow(window).unwrap();
            }
            assert!(display.update(content(&appearance, 3)).is_err());
            display.reconcile().unwrap();
            assert_eq!(display.status().unwrap().text, content(&appearance, 3).text());
            display.detach().unwrap();
        }
    });
}

// The old GetDC/BitBlt pixel sampler observed GDI redirection memory. GPU color,
// alpha, stable-label and changing-digit checks now use composition texture readback in
// src/taskbar/paint/tests.rs. Native pointer/lifecycle checks remain on this private desktop.

#[test]
fn transparent_composition_children_allow_the_shell_backdrop_to_repaint_without_losing_input() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{GetDC, PtVisible, ReleaseDC, ScreenToClient},
    };
    on_host(|host| {
        // This is specifically the classic GDI backdrop seam. The native-bridge fixture has
        // other opaque legacy skeleton children and does not paint its backdrop through this DC.
        // SAFETY: the fixture retains this owned task-button child and its parent for the test.
        let parent = unsafe { GetParent(host.buttons).unwrap() };
        // SAFETY: change only this fixture parent's child clipping policy to match the real shell.
        unsafe {
            let style = GetWindowLongW(parent, GWL_STYLE);
            SetWindowLongW(parent, GWL_STYLE, style | WS_CLIPCHILDREN.0.cast_signed());
        }
        let content = Appearance::default().content(
            memory_content(MemoryReading::sample()).with_ranking_area(80),
            None,
            1,
            ThemeState::default(),
        );
        let display = TaskbarDisplay::attach(host.root, content).unwrap();
        for window in [
            display.status().unwrap().window,
            display.ranking_area().unwrap(),
        ] {
            let bounds = window_rect(window);
            let mut point = POINT {
                x: i32::midpoint(bounds.left, bounds.right),
                y: i32::midpoint(bounds.top, bounds.bottom),
            };
            // SAFETY: the parent/DC belong to this private fixture. Release the DC before asserting.
            let backdrop_can_paint = unsafe {
                ScreenToClient(parent, &raw mut point).ok().unwrap();
                let dc = GetDC(Some(parent));
                assert!(!dc.is_invalid());
                let visible = PtVisible(dc, point.x, point.y).as_bool();
                ReleaseDC(Some(parent), dc);
                visible
            };
            assert!(
                backdrop_can_paint,
                "transparent GPU child prevents its GDI shell parent from repainting underneath"
            );
        }
        assert_pointer_coverage(&display);
        display.detach().unwrap();
    });
}

#[test]
fn transparent_background_retains_native_pointer_hit_testing_across_the_monitor() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            let mut appearance = Appearance::default();
            let content = |appearance: &Appearance, sequence| {
                appearance.content(
                    memory_content(MemoryReading::sample()).with_ranking_area(80),
                    None,
                    sequence,
                    ThemeState::default(),
                )
            };
            let mut display = TaskbarDisplay::attach(host.root, content(&appearance, 0)).unwrap();
            let original = display.status().unwrap().view;
            for (sequence, transparent) in [false, true, true, false, true].into_iter().enumerate()
            {
                appearance.colors.set_background_transparent(transparent);
                display
                    .update(content(&appearance, sequence as u64))
                    .unwrap();
                display.reconcile().unwrap();
                assert_eq!(display.status().unwrap().view, original);
                assert_pointer_coverage(&display);
                let visual = display.status().unwrap().window;
                assert_eq!(display.interaction_window(), visual);
                let input = display.interaction_window();
                display.reconcile().unwrap();
                assert_eq!(
                    display.interaction_window(),
                    input,
                    "stable updates retain the anchor"
                );
            }
            let visual = display.status().unwrap().window;
            let input = display.interaction_window();
            let area = display.ranking_area().unwrap();
            display.detach().unwrap();
            for window in [visual, input, area] {
                assert!(!unsafe { IsWindow(Some(window)).as_bool() });
            }
        }
    });
}

struct BusyCursorParent {
    cursor: std::cell::Cell<HCURSOR>,
    forwarded: std::cell::Cell<usize>,
}

unsafe extern "system" fn busy_parent_cursor(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: the fixture installs this on its own parent, retaining the stack state until removal.
    unsafe {
        if message == WM_SETCURSOR {
            let state = &*(data as *const BusyCursorParent);
            state.forwarded.set(state.forwarded.get() + 1);
            SetCursor(Some(state.cursor.get()));
            return LRESULT(1);
        }
        windows::Win32::UI::Shell::DefSubclassProc(hwnd, message, wp, lp)
    }
}

#[test]
fn monitor_pointer_targets_do_not_inherit_the_shell_startup_busy_cursor() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    use windows::Win32::UI::Shell::{RemoveWindowSubclass, SetWindowSubclass};
    const CURSOR_SUBCLASS: usize = 36;
    on_host(|host| {
        // SAFETY: this child owns an invisible, non-input desktop. No input desktop or pointer position changes.
        unsafe {
            let original_cursor = GetCursor();
            let arrow = LoadCursorW(None, IDC_ARROW).unwrap();
            for native in [false, true] {
                if native {
                    host.native_bridge();
                }
                for transparent in [false, true] {
                    let mut appearance = Appearance::default();
                    appearance.colors.set_background_transparent(transparent);
                    let content = appearance.content(
                        memory_content(MemoryReading::sample()).with_ranking_area(80),
                        None,
                        1,
                        ThemeState::default(),
                    );
                    let display = TaskbarDisplay::attach(host.root, content).unwrap();
                    let view = display.status().unwrap().window;
                    let parent = GetParent(view).unwrap();
                    let state = BusyCursorParent {
                        cursor: std::cell::Cell::new(arrow),
                        forwarded: std::cell::Cell::new(0),
                    };
                    assert!(
                        SetWindowSubclass(
                            parent,
                            Some(busy_parent_cursor),
                            CURSOR_SUBCLASS,
                            (&raw const state) as usize
                        )
                        .as_bool()
                    );
                    for busy in [IDC_WAIT, IDC_APPSTARTING] {
                        let busy = LoadCursorW(None, busy).unwrap();
                        state.cursor.set(busy);
                        for (surface, target) in [
                            ("visual", view),
                            ("input", display.interaction_window()),
                            ("ranking", display.ranking_area().unwrap()),
                        ] {
                            SetCursor(Some(busy));
                            SendMessageW(
                                target,
                                WM_SETCURSOR,
                                Some(WPARAM(target.0 as usize)),
                                Some(LPARAM(
                                    isize::try_from((WM_MOUSEMOVE << 16) | HTCLIENT).unwrap(),
                                )),
                            );
                            assert_eq!(
                                GetCursor(),
                                arrow,
                                "taskbar client inherited busy cursor: native={native} transparent={transparent} surface={surface} target={target:?}; forwarded={}",
                                state.forwarded.get()
                            );
                        }
                    }
                    assert_eq!(
                        state.forwarded.get(),
                        0,
                        "owned client cursor decisions must not be delegated to Explorer"
                    );
                    SendMessageW(
                        view,
                        WM_SETCURSOR,
                        Some(WPARAM(view.0 as usize)),
                        Some(LPARAM(
                            isize::try_from((WM_MOUSEMOVE << 16) | HTCAPTION).unwrap(),
                        )),
                    );
                    assert_eq!(
                        state.forwarded.get(),
                        1,
                        "non-client cursor handling remains with the parent"
                    );
                    assert_eq!(GetCursor(), state.cursor.get());
                    assert!(
                        RemoveWindowSubclass(parent, Some(busy_parent_cursor), CURSOR_SUBCLASS)
                            .as_bool()
                    );
                    display.detach().unwrap();
                }
            }
            SetCursor(Some(original_cursor));
        }
    });
}

fn assert_pointer_coverage(display: &TaskbarDisplay) {
    use traffic_monitor_rs::ranking_interactions::{
        PointerRegion, RankingAction, RankingInteraction, RankingTarget,
    };
    use windows::Win32::Foundation::POINT;
    let status = display.status().unwrap();
    let input = display.interaction_window();
    // SAFETY: owned private-desktop windows only. USER performs native hit selection; no real
    // cursor is moved and no input is injected onto the user's desktop.
    unsafe {
        windows::Win32::Graphics::Gdi::UpdateWindow(status.window)
            .ok()
            .unwrap();
        windows::Win32::Graphics::Gdi::UpdateWindow(input)
            .ok()
            .unwrap();
        assert_eq!(window_rect(input), status.view);
        let width = status.view.right - status.view.left;
        let height = status.view.bottom - status.view.top;
        let mut hover = RankingInteraction::default();
        let mut now = 0;
        let mut shows = 0;
        for x in [0, 2, width / 4, width / 2, width - 3, width - 1] {
            for y in [0, 2, height / 4, height / 2, height - 3, height - 1] {
                let point = POINT {
                    x: status.view.left + x,
                    y: status.view.top + y,
                };
                let hit = WindowFromPoint(point);
                assert_eq!(hit, input, "monitor hit at {point:?}");
                // Match observe_anchors' native hit classification, then exercise its hover model.
                // Private desktops cannot read a live cursor; these points are explicit samples.
                let region = if IsWindowVisible(input).as_bool()
                    && (hit == input || IsChild(input, hit).as_bool())
                {
                    PointerRegion::Anchor(RankingTarget::Taskbar)
                } else {
                    PointerRegion::Elsewhere
                };
                match hover.tick(now, region, false, true) {
                    Some(RankingAction::Show(RankingTarget::Taskbar)) => shows += 1,
                    None => {}
                    action => panic!("unexpected taskbar hover action {action:?}"),
                }
                now += 100;
            }
        }
        assert_eq!(
            shows, 1,
            "hover must open once across glyphs and blank pixels"
        );
        assert!(
            hover.visible(),
            "moving within the monitor must retain the popup"
        );
        for point in [
            POINT {
                x: status.view.left - 1,
                y: status.view.top + 2,
            },
            POINT {
                x: status.view.right,
                y: status.view.top + 2,
            },
            POINT {
                x: status.view.left + 2,
                y: status.view.top - 1,
            },
            POINT {
                x: status.view.left + 2,
                y: status.view.bottom,
            },
        ] {
            assert_ne!(
                WindowFromPoint(point),
                input,
                "outside monitor at {point:?}"
            );
        }
        if let Some(area) = display.ranking_area() {
            let bounds = window_rect(area);
            assert_eq!(
                WindowFromPoint(POINT {
                    x: bounds.left + 2,
                    y: bounds.top + 2
                }),
                area
            );
        }
    }
}

#[test]
fn transparent_composition_view_recovers_its_pointer_target_on_both_hosts() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            let content = Appearance::default().content(
                memory_content(MemoryReading::sample()),
                None,
                0,
                ThemeState::default(),
            );
            let mut display = TaskbarDisplay::attach(host.root, content).unwrap();
            assert_pointer_coverage(&display);
            // SAFETY: destroy/reparent only owned test windows, leaving the user's Explorer alone.
            unsafe {
                DestroyWindow(display.interaction_window()).unwrap();
            }
            display.reconcile().unwrap();
            assert_pointer_coverage(&display);
            unsafe {
                SetParent(display.interaction_window(), Some(host.buttons)).unwrap();
            }
            display.reconcile().unwrap();
            assert_pointer_coverage(&display);
            let input = display.interaction_window();
            unsafe {
                DestroyWindow(display.status().unwrap().window).unwrap();
            }
            assert!(
                !unsafe { IsWindowVisible(input).as_bool() },
                "no orphan input strip"
            );
            display.reconcile().unwrap();
            assert_pointer_coverage(&display);
            unsafe {
                SetParent(display.status().unwrap().window, Some(host.buttons)).unwrap();
            }
            display.reconcile().unwrap();
            assert_pointer_coverage(&display);
            display.detach().unwrap();
        }
    });
}

#[test]
fn native_pointer_selected_right_click_and_double_click_reach_the_controller() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    use windows::Win32::Foundation::POINT;
    on_host(|host| {
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            for transparent in [false, true] {
                let mut appearance = Appearance::default();
                appearance.colors.set_background_transparent(transparent);
                let display = TaskbarDisplay::attach(
                    host.root,
                    appearance.content(
                        memory_content(MemoryReading::sample()),
                        None,
                        0,
                        ThemeState::default(),
                    ),
                )
                .unwrap();
                assert_pointer_coverage(&display);
                let bounds = display.status().unwrap().view;
                let point = POINT {
                    x: bounds.left + 2,
                    y: bounds.top + 2,
                };
                // SAFETY: select the target through USER first, then dispatch the native button
                // sequence on this non-input desktop, without sending WM_CONTEXTMENU directly.
                unsafe {
                    let target = WindowFromPoint(point);
                    let position = LPARAM(2 << 16 | 2);
                    SendMessageW(target, WM_RBUTTONDOWN, Some(WPARAM(2)), Some(position));
                    SendMessageW(target, WM_RBUTTONUP, Some(WPARAM(0)), Some(position));
                    let mut message = MSG::default();
                    assert!(
                        PeekMessageW(
                            &raw mut message,
                            Some(host.root),
                            TASKBAR_MENU_MESSAGE,
                            TASKBAR_MENU_MESSAGE,
                            PM_REMOVE
                        )
                        .as_bool(),
                        "right-click must reach controller"
                    );
                    assert_eq!(
                        message.lParam.0,
                        ((point.y << 16) | (point.x & 0xffff)) as isize
                    );
                    SendMessageW(target, WM_LBUTTONDBLCLK, None, Some(position));
                    assert!(
                        PeekMessageW(
                            &raw mut message,
                            Some(host.root),
                            TASKBAR_OPEN_MESSAGE,
                            TASKBAR_OPEN_MESSAGE,
                            PM_REMOVE
                        )
                        .as_bool()
                    );
                }
                display.detach().unwrap();
            }
        }
    });
}

#[test]
fn pointer_selected_process_rows_and_gap_preserve_ranking_actions() {
    use traffic_monitor_rs::{
        process_ranking::ProcessRanking,
        taskbar_appearance::{Appearance, ThemeState},
    };
    use windows::Win32::Foundation::POINT;
    on_host(|host| {
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        for native in [false, true] {
            if native {
                host.native_bridge();
            }
            for transparent in [false, true] {
                let mut appearance = Appearance::default();
                appearance.colors.set_background_transparent(transparent);
                let content = settings
                    .content_with_processes(None, &ProcessRanking::default(), true)
                    .with_ranking_area(80);
                let display = TaskbarDisplay::attach(
                    host.root,
                    appearance.content(content, None, 0, ThemeState::default()),
                )
                .unwrap();
                assert_pointer_coverage(&display);
                let bounds = display.status().unwrap().view;
                let gap = window_rect(display.ranking_area().unwrap());
                for (point, direction) in [
                    (
                        POINT {
                            x: bounds.left + 1,
                            y: bounds.top + 1,
                        },
                        0,
                    ),
                    (
                        POINT {
                            x: bounds.left + 1,
                            y: bounds.top + (bounds.bottom - bounds.top) / 2 + 1,
                        },
                        1,
                    ),
                    (
                        POINT {
                            x: gap.left + 1,
                            y: gap.top + 1,
                        },
                        2,
                    ),
                ] {
                    // SAFETY: native selection and message dispatch stay on the private desktop.
                    unsafe {
                        let target = WindowFromPoint(point);
                        let target_bounds = window_rect(target);
                        let position = LPARAM(
                            (((point.y - target_bounds.top) << 16) | (point.x - target_bounds.left))
                                as isize,
                        );
                        SendMessageW(target, WM_LBUTTONUP, None, Some(position));
                        let mut message = MSG::default();
                        assert!(
                            PeekMessageW(
                                &raw mut message,
                                Some(host.root),
                                TASKBAR_PROCESS_MESSAGE,
                                TASKBAR_PROCESS_MESSAGE,
                                PM_REMOVE
                            )
                            .as_bool()
                        );
                        assert_eq!(message.wParam.0, direction);
                        SendMessageW(target, WM_LBUTTONDBLCLK, None, Some(position));
                        assert!(
                            !PeekMessageW(
                                &raw mut message,
                                Some(host.root),
                                TASKBAR_OPEN_MESSAGE,
                                TASKBAR_OPEN_MESSAGE,
                                PM_REMOVE
                            )
                            .as_bool(),
                            "ranking clicks must not run host shortcuts"
                        );
                    }
                }
                display.detach().unwrap();
            }
        }
    });
}

#[test]
fn taskbar_mouse_actions_reach_the_existing_desktop_controller() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let view = display.status().unwrap().window;
        // SAFETY: both windows belong to this fixture thread. The test exercises native message dispatch.
        unsafe {
            SendMessageW(view, WM_LBUTTONDBLCLK, Some(WPARAM(0)), Some(LPARAM(0)));
            let mut message = MSG::default();
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_OPEN_MESSAGE,
                    TASKBAR_OPEN_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            SendMessageW(
                view,
                WM_CONTEXTMENU,
                Some(WPARAM(0)),
                Some(LPARAM(0x0010_0020)),
            );
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_MENU_MESSAGE,
                    TASKBAR_MENU_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            assert_eq!(message.lParam.0, 0x0010_0020);
        }
    });
}

#[test]
fn process_rows_keep_width_for_long_names_and_post_the_clicked_direction() {
    use traffic_monitor_rs::{
        process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        process_ranking::ProcessRanking,
    };
    on_host(|host| {
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut ranking = ProcessRanking::default();
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.session_id = 1;
        snapshot.sequence = 1;
        snapshot.interval_ns = 1_000_000_000;
        snapshot.state = CaptureState::Available;
        snapshot.processes.push(ProcessTraffic {
            identity: ProcessIdentity {
                pid: 10,
                started_at_100ns: Some(1),
                name: "short.exe".into(),
            },
            upload_bytes: 4096,
            download_bytes: 8192,
        });
        ranking.observe(Some(&snapshot));
        let mut display = TaskbarDisplay::attach(
            host.root,
            settings.content_with_processes(None, &ranking, true),
        )
        .unwrap();
        let before = display.status().unwrap();
        snapshot.sequence = 2;
        snapshot.processes[0].identity.name =
            "非常长的进程名称-long-name-with-no-spaces-".repeat(15);
        ranking.observe(Some(&snapshot));
        display
            .update(settings.content_with_processes(None, &ranking, true))
            .unwrap();
        display.reconcile().unwrap();
        let after = display.status().unwrap();
        assert_eq!(
            before.view, after.view,
            "process names must not resize the taskbar"
        );
        // SAFETY: private desktop windows and stack message storage belong to this thread.
        unsafe {
            for (y, direction) in [(1, 0), ((after.view.bottom - after.view.top) / 2 + 1, 1)] {
                SendMessageW(
                    after.window,
                    WM_LBUTTONUP,
                    Some(WPARAM(0)),
                    Some(LPARAM((y << 16 | 1) as isize)),
                );
                let mut message = MSG::default();
                assert!(
                    PeekMessageW(
                        &raw mut message,
                        Some(host.root),
                        TASKBAR_PROCESS_MESSAGE,
                        TASKBAR_PROCESS_MESSAGE,
                        PM_REMOVE
                    )
                    .as_bool()
                );
                assert_eq!(message.wParam.0, direction);
            }
        }
    });
}

#[test]
fn another_visible_taskbar_occupant_prevents_a_competing_reservation() {
    on_host(|host| {
        let before = host.buttons_rect();
        // SAFETY: the sibling is created under our fixture parent, never under real Explorer.
        unsafe {
            let parent = GetParent(host.buttons).unwrap();
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("another monitor"),
                WS_CHILD | WS_VISIBLE,
                600,
                0,
                200,
                60,
                Some(parent),
                None,
                None,
                None,
            )
            .unwrap();
        }
        let result = TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample()));
        assert!(
            result
                .as_ref()
                .err()
                .is_some_and(|error| error.contains("occupied"))
        );
        assert_eq!(host.buttons_rect(), before);
    });
}

#[test]
fn normal_detach_removes_its_child_and_restores_the_original_task_button_area() {
    on_host(|host| {
        let before = host.buttons_rect();
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let view = display.status().unwrap().window;
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), before);
        // SAFETY: IsWindow only queries existence of the handle formerly owned by the display.
        assert!(!unsafe { IsWindow(Some(view)).as_bool() });
    });
}

#[test]
fn layout_changes_keep_one_visible_region_without_repeated_width_loss() {
    on_host(|host| {
        let mut display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let initial = display.status().unwrap();
        // SAFETY: only the invisible fixture's parent and button windows are resized.
        unsafe {
            SetWindowPos(initial.parent, None, 40, 0, 600, 60, SWP_NOZORDER).unwrap();
            SetWindowPos(host.buttons, None, 2, 0, 598, 60, SWP_NOZORDER).unwrap();
        }
        display.reconcile().unwrap();
        let resized = display.status().unwrap();
        assert_eq!(resized.window, initial.window);
        assert_eq!(resized.view.right, 740);
        assert_eq!(host.buttons_rect().right, resized.view.left);
        for _ in 0..10 {
            display.reconcile().unwrap();
        }
        assert_eq!(display.status().unwrap().view, resized.view);
        // SAFETY: emulate a host move and notification-area shrink, with the button host still
        // carrying the previous reservation. Reconciliation must use the new parent bounds.
        unsafe {
            SetWindowPos(host.root, None, 500, 300, 1200, 60, SWP_NOZORDER).unwrap();
            SetWindowPos(initial.parent, None, 40, 0, 1000, 60, SWP_NOZORDER).unwrap();
        }
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().view.right, 1540);
        assert_eq!(display.status().unwrap().view.top, 300);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect().right, 1540);
    });
}

#[test]
fn repeated_taskbar_reconstruction_recovers_latest_contents_and_mouse_actions_once() {
    on_host(|host| {
        // SAFETY: a persistent controller, independent of the disposable shell hierarchy.
        let controller = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("controller"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        let mut display =
            TaskbarDisplay::attach(controller, memory_content(MemoryReading::sample())).unwrap();
        let mut root = host.root;
        for (used, expected) in [(73, "内存 73%"), (42, "内存 42%"), (18, "内存 18%")] {
            // SAFETY: this destroys the isolated fixture hierarchy, including the owned child view.
            unsafe { DestroyWindow(root).unwrap() };
            assert!(display.reconcile().is_err());
            assert!(
                display
                    .update(memory_content(MemoryReading::Available {
                        used_bytes: used,
                        total_bytes: 100,
                    }))
                    .is_err()
            );
            let (rebuilt, buttons) = rebuilt_windows();
            display.reconcile().unwrap();
            let status = display.status().unwrap();
            assert_eq!(status.text, expected);
            assert_eq!(status.root, rebuilt);
            let mut reserved = RECT::default();
            // SAFETY: this is the new fixture-owned button window.
            unsafe { GetWindowRect(buttons, &raw mut reserved).unwrap() };
            for _ in 0..10 {
                display.reconcile().unwrap();
            }
            assert_eq!(display.status().unwrap().window, status.window);
            assert_eq!(display.status().unwrap().view.left, reserved.right);
            let mut views = 0;
            // SAFETY: enumerate only this fixture's real native children to detect duplicate views.
            unsafe {
                let mut child = GetWindow(status.parent, GW_CHILD).ok();
                while let Some(window) = child {
                    let mut name = [0_u16; 128];
                    let count = usize::try_from(GetClassNameW(window, &mut name)).unwrap();
                    if String::from_utf16_lossy(&name[..count]) == "TrafficMonitorRs.Taskbar.v1" {
                        views += 1;
                    }
                    child = GetWindow(window, GW_HWNDNEXT).ok();
                }
            }
            assert_eq!(views, 1);
            // SAFETY: the recovered child posts its native action to the still-live controller.
            unsafe {
                SendMessageW(
                    status.window,
                    WM_CONTEXTMENU,
                    Some(WPARAM(0)),
                    Some(LPARAM(0x0010_0020)),
                );
                let mut message = MSG::default();
                assert!(
                    PeekMessageW(
                        &raw mut message,
                        Some(controller),
                        TASKBAR_MENU_MESSAGE,
                        TASKBAR_MENU_MESSAGE,
                        PM_REMOVE
                    )
                    .as_bool()
                );
                assert_eq!(message.lParam.0, 0x0010_0020);
            }
            root = rebuilt;
        }
        display.detach().unwrap();
        // SAFETY: the display has released its controller reference and this fixture owns it.
        unsafe { DestroyWindow(controller).unwrap() };
        // SAFETY: only the reconstructed fixture hierarchy is destroyed.
        unsafe { DestroyWindow(root).unwrap() };
    });
}

#[test]
fn cleanup_does_not_restore_a_reservation_after_its_child_was_destroyed() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let status = display.status().unwrap();
        let reserved = host.buttons_rect();
        // SAFETY: emulate external destruction of just the owned view in the isolated fixture.
        unsafe { DestroyWindow(status.window).unwrap() };
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), reserved);
    });
}

#[test]
fn destroyed_view_reuses_the_existing_strip_and_latest_snapshot() {
    on_host(|host| {
        let before = host.buttons_rect();
        let mut display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let view = display.status().unwrap().window;
        let reserved = host.buttons_rect();
        // SAFETY: destroy only this display's native child; its shell fixture stays alive.
        unsafe { DestroyWindow(view).unwrap() };
        assert!(
            display
                .update(memory_content(MemoryReading::Available {
                    used_bytes: 81,
                    total_bytes: 100,
                }))
                .is_err()
        );
        display.reconcile().unwrap();
        assert_eq!(host.buttons_rect(), reserved);
        assert_eq!(display.status().unwrap().text, "内存 81%");
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), before);
    });
}

#[test]
fn stale_generation_cleanup_leaves_a_rebuilt_hosts_buttons_untouched() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        // SAFETY: only the invisible fixture hierarchy is destroyed and rebuilt.
        unsafe { DestroyWindow(host.root).unwrap() };
        let (rebuilt, buttons) = rebuilt_windows();
        display.detach().unwrap();
        let mut actual = RECT::default();
        // SAFETY: read the newly created fixture's button host, then destroy that hierarchy.
        unsafe {
            GetWindowRect(buttons, &raw mut actual).unwrap();
            DestroyWindow(rebuilt).unwrap();
        }
        assert_eq!(actual.left, 142);
        assert_eq!(actual.right, 940);
    });
}

#[test]
fn reparented_owned_child_is_destroyed_without_restoring_its_previous_host() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let view = display.status().unwrap().window;
        let reserved = host.buttons_rect();
        // SAFETY: both parents are on this fixture desktop; no real Explorer state is changed.
        unsafe { SetParent(view, Some(host.root)).unwrap() };
        display.detach().unwrap();
        // SAFETY: query existence only, without dispatching messages to the former child.
        assert!(!unsafe { IsWindow(Some(view)).as_bool() });
        assert_eq!(host.buttons_rect(), reserved);
    });
}
