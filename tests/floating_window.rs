use traffic_monitor_rs::floating::{FloatingSettings, FloatingSettingsStore, fit_position};

#[test]
fn opacity_and_bounds_choices_survive_bookkeeping_and_reopen() {
    let root = std::env::temp_dir().join(format!("tm-floating-opacity-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = FloatingSettingsStore::new(&root);
    store.save(&FloatingSettings::default()).unwrap();
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(store.path()).unwrap()).unwrap();
    value["opacity"] = 80.into();
    value["allow_outside"] = true.into();
    std::fs::write(store.path(), serde_json::to_vec(&value).unwrap()).unwrap();
    let mut loaded = store.load().unwrap();
    loaded.dpi = 144;
    loaded.position = Some((-500, -400));
    store.save(&loaded).unwrap();
    let reopened: serde_json::Value =
        serde_json::from_slice(&std::fs::read(store.path()).unwrap()).unwrap();
    assert_eq!(reopened["opacity"], 80);
    assert_eq!(reopened["allow_outside"], true);
    let previous = std::fs::read(store.path()).unwrap();
    loaded.opacity = Some(50);
    assert!(
        store
            .save(&loaded)
            .unwrap_err()
            .to_string()
            .contains("100、80、60")
    );
    assert_eq!(std::fs::read(store.path()).unwrap(), previous);
    value["opacity"] = 50.into();
    std::fs::write(store.path(), serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(store.load().is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn floating_preferences_survive_restart_and_removed_monitor_positions_are_reachable() {
    let root = std::env::temp_dir().join(format!("tm-floating-settings-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = FloatingSettingsStore::new(&root);
    let settings = FloatingSettings {
        visible: false,
        locked: true,
        click_through: true,
        hide_fullscreen: true,
        position: Some((9000, -4000)),
        ..Default::default()
    };
    store.save(&settings).unwrap();
    assert_eq!(store.load().unwrap(), settings);
    assert_eq!(
        fit_position((9000, -4000), (300, 100), (0, 0, 1920, 1040)),
        (1620, 0)
    );
    assert_eq!(
        fit_position((-1800, 500), (300, 100), (-1920, 0, 0, 1040)),
        (-1800, 500)
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[allow(
    unsafe_code,
    clippy::too_many_lines,
    reason = "private invisible desktop exercises the native user boundary"
)]
fn native_floating_view_preserves_content_and_recovers_from_hidden_and_mouse_through() {
    use traffic_monitor_rs::{display_settings::DisplaySettings, floating::FloatingWindow};
    use windows::{
        Win32::{
            Foundation::{LPARAM, WPARAM},
            System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
            UI::{
                HiDpi::{
                    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DPI_AWARENESS_PER_MONITOR_AWARE,
                    GetAwarenessFromDpiAwarenessContext, GetThreadDpiAwarenessContext,
                    GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext,
                },
                WindowsAndMessaging::*,
            },
        },
        core::{PCWSTR, w},
    };
    if std::env::var_os("TM_FLOATING_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_floating_view_preserves_content_and_recovers_from_hidden_and_mouse_through",
                "--test-threads=1",
            ])
            .env("TM_FLOATING_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        eprintln!("{}", String::from_utf8_lossy(&result.stderr));
        return;
    }
    // SAFETY: the fresh child has no windows, and never switches the input desktop.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.Floating.Test.{}", std::process::id())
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
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("floating fixture"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let content = DisplaySettings::default().content(None);
        let caller = GetThreadDpiAwarenessContext();
        let view =
            FloatingWindow::create(parent, FloatingSettings::default(), content.clone()).unwrap();
        // The desktop can still be restoring settings before it starts pumping messages.
        // The first visible frame must be committed without pumping messages in the test.
        {
            use windows::Win32::Graphics::Gdi::GetUpdateRect;
            assert!(IsWindowVisible(view.hwnd()).as_bool());
            assert!(
                !GetUpdateRect(view.hwnd(), None, false).as_bool(),
                "visible floating window still needs its first WM_PAINT before startup message pumping"
            );
        }
        assert_eq!(GetThreadDpiAwarenessContext(), caller);
        assert_eq!(
            GetAwarenessFromDpiAwarenessContext(caller),
            windows::Win32::UI::HiDpi::DPI_AWARENESS_UNAWARE
        );
        assert_eq!(
            GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(view.hwnd())),
            DPI_AWARENESS_PER_MONITOR_AWARE
        );
        view.environment_changed().unwrap();
        view.update(content.clone()).unwrap();
        let physical_bounds = view.bounds().unwrap();
        assert_eq!(GetThreadDpiAwarenessContext(), caller);
        // The remaining external geometry calls use physical pixels; this does not alter OS DPI.
        let previous_dpi = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut native_bounds = windows::Win32::Foundation::RECT::default();
        GetWindowRect(view.hwnd(), &raw mut native_bounds).unwrap();
        assert_eq!(
            (
                physical_bounds.left,
                physical_bounds.top,
                physical_bounds.right,
                physical_bounds.bottom
            ),
            (
                native_bounds.left,
                native_bounds.top,
                native_bounds.right,
                native_bounds.bottom
            )
        );
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        {
            use std::cell::Cell;
            use windows::Win32::{
                Foundation::{HWND, LRESULT},
                Graphics::Gdi::UpdateWindow,
            };
            thread_local! {
                static PREVIOUS: Cell<isize> = const { Cell::new(0) };
                static MESSAGES: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
            }
            unsafe extern "system" fn count(
                hwnd: HWND,
                message: u32,
                wp: WPARAM,
                lp: LPARAM,
            ) -> LRESULT {
                MESSAGES.with(|messages| {
                    let (erase, paint) = messages.get();
                    messages.set((
                        erase + usize::from(message == WM_ERASEBKGND),
                        paint + usize::from(message == WM_PAINT),
                    ));
                });
                // SAFETY: saved live same-thread window procedure; fixture storage outlives HWND.
                unsafe {
                    CallWindowProcW(
                        std::mem::transmute::<isize, WNDPROC>(PREVIOUS.with(Cell::get)),
                        hwnd,
                        message,
                        wp,
                        lp,
                    )
                }
            }
            UpdateWindow(view.hwnd()).ok().unwrap();
            PREVIOUS.with(|previous| {
                previous.set(SetWindowLongPtrW(
                    view.hwnd(),
                    GWLP_WNDPROC,
                    count as *const () as isize,
                ));
            });
            let settings = DisplaySettings::default()
                .with_items(vec![
                    traffic_monitor_rs::display_settings::MonitorItem::TodayTraffic,
                ])
                .unwrap();
            let first = settings.content(None).with_today_traffic(Some(1024 * 1024));
            view.update(first.clone()).unwrap();
            UpdateWindow(view.hwnd()).ok().unwrap();
            MESSAGES.with(|messages| messages.set((0, 0)));
            view.update(first).unwrap();
            UpdateWindow(view.hwnd()).ok().unwrap();
            assert_eq!(
                MESSAGES.with(Cell::get),
                (0, 0),
                "identical floating content must not paint"
            );
            let second = settings
                .content(None)
                .with_today_traffic(Some(2 * 1024 * 1024));
            let bounds = view.bounds().unwrap();
            view.update(second.clone()).unwrap();
            UpdateWindow(view.hwnd()).ok().unwrap();
            assert_eq!(
                view.bounds().unwrap(),
                bounds,
                "equal-width metric updates preserve geometry"
            );
            let mut output = [0; 256];
            let length = GetWindowTextW(view.hwnd(), &mut output);
            assert_eq!(
                String::from_utf16_lossy(&output[..usize::try_from(length).unwrap()]),
                second.text()
            );
            assert_eq!(
                MESSAGES.with(Cell::get),
                (0, 1),
                "changed floating content paints without a separate background erase"
            );
            SetWindowLongPtrW(view.hwnd(), GWLP_WNDPROC, PREVIOUS.with(Cell::get));
            view.update(content.clone()).unwrap();
        }
        let mut settings = view.settings();
        settings.opacity = Some(80);
        settings.allow_outside = Some(true);
        settings.position = Some((-9000, -4000));
        view.apply(settings).unwrap();
        let mut alpha = 0;
        assert!(GetLayeredWindowAttributes(view.hwnd(), None, Some(&raw mut alpha), None).is_err());
        assert_ne!(
            GetWindowLongW(view.hwnd(), GWL_EXSTYLE).cast_unsigned() & WS_EX_NOREDIRECTIONBITMAP.0,
            0
        );
        assert_eq!(view.settings().alpha(), 204);
        assert_eq!(view.bounds().unwrap().left, -9000);
        view.environment_changed().unwrap();
        assert_eq!(view.bounds().unwrap().left, -9000);
        view.recover().unwrap();
        assert!(view.bounds().unwrap().left > -9000);
        let mut moving = windows::Win32::Foundation::RECT {
            left: -9000,
            top: -4000,
            right: -8640,
            bottom: -3936,
        };
        SendMessageW(
            view.hwnd(),
            WM_MOVING,
            None,
            Some(LPARAM((&raw mut moving) as isize)),
        );
        assert_eq!(moving.left, -9000);
        for (percent, expected) in [(100, 255), (80, 204), (60, 153), (40, 102)] {
            let mut settings = view.settings();
            settings.opacity = Some(percent);
            view.apply(settings).unwrap();
            // apply() has submitted the GPU frame and committed composition opacity successfully.
            assert!(
                GetLayeredWindowAttributes(view.hwnd(), None, Some(&raw mut alpha), None).is_err()
            );
            assert_eq!(view.settings().alpha(), expected);
        }
        assert_eq!(view.settings().allow_outside, Some(true));
        let mut settings = view.settings();
        settings.allow_outside = Some(false);
        settings.position = Some((-9000, -4000));
        view.apply(settings).unwrap();
        assert!(view.bounds().unwrap().left > -9000);
        SendMessageW(
            view.hwnd(),
            WM_MOVING,
            None,
            Some(LPARAM((&raw mut moving) as isize)),
        );
        assert!(moving.left > -9000 && moving.top >= 0);
        // An original BMP mask uses mean RGB > 128, with a rectangular fallback for empty masks.
        {
            use traffic_monitor_rs::skins::{LegacySkin, SkinSettings};
            use windows::Win32::Graphics::Gdi::{
                CreateRectRgn, DeleteObject, GetWindowRgn, PtInRegion,
            };
            let root = std::env::temp_dir().join(format!("tm-skin-mask-{}", std::process::id()));
            std::fs::create_dir_all(&root).unwrap();
            for name in ["skin.ini", "background.bmp", "background_l.bmp"] {
                std::fs::copy(
                    std::path::Path::new("tests/fixtures/skins/legacy11").join(name),
                    root.join(name),
                )
                .unwrap();
            }
            // 2x1 24-bit BMP: black at left, white at right; nearest-neighbor stretch to layout.
            let mut mask = vec![0u8; 62];
            mask[..2].copy_from_slice(b"BM");
            mask[2..6].copy_from_slice(&62u32.to_le_bytes());
            mask[10..14].copy_from_slice(&54u32.to_le_bytes());
            mask[14..18].copy_from_slice(&40u32.to_le_bytes());
            mask[18..22].copy_from_slice(&2i32.to_le_bytes());
            mask[22..26].copy_from_slice(&1i32.to_le_bytes());
            mask[26..28].copy_from_slice(&1u16.to_le_bytes());
            mask[28..30].copy_from_slice(&24u16.to_le_bytes());
            mask[57..60].fill(255);
            std::fs::write(root.join("background_mask.bmp"), mask).unwrap();
            view.set_skin(
                Some(LegacySkin::read(&root).unwrap()),
                SkinSettings {
                    directory: Some(root.clone()),
                    ..Default::default()
                },
            )
            .unwrap();
            for (percent, expected) in [(100, 255), (80, 204), (60, 153), (40, 102)] {
                let mut settings = view.settings();
                settings.opacity = Some(percent);
                view.apply(settings).unwrap();
                assert!(
                    GetLayeredWindowAttributes(view.hwnd(), None, Some(&raw mut alpha), None)
                        .is_err()
                );
                assert_eq!(view.settings().alpha(), expected);
                assert!(IsWindowVisible(view.hwnd()).as_bool());
            }
            let region = CreateRectRgn(0, 0, 0, 0);
            assert!(GetWindowRgn(view.hwnd(), region).0 > 0);
            assert!(!PtInRegion(region, 2, 10).as_bool());
            assert!(PtInRegion(region, 80, 10).as_bool());
            let _ = DeleteObject(region.into());
            let previous_bounds = view.bounds().unwrap();
            let previous_settings = view.settings();
            let mut invalid = LegacySkin::read(&root).unwrap();
            invalid.small.width = 0;
            assert!(
                view.set_skin(Some(invalid), SkinSettings::default())
                    .is_err()
            );
            assert_eq!(view.bounds().unwrap(), previous_bounds);
            assert_eq!(view.settings(), previous_settings);
            assert!(view.has_skin());
            // Force the synchronous repaint that native style changes can cause before layout.
            // Ordinary-view geometry must already be valid when leaving a skin.
            {
                use std::cell::Cell;
                use windows::Win32::{
                    Foundation::{HWND, LRESULT},
                    Graphics::Gdi::{InvalidateRect, UpdateWindow},
                };
                thread_local! {
                    static PREVIOUS: Cell<isize> = const { Cell::new(0) };
                    static TRANSITION_PAINTS: Cell<u32> = const { Cell::new(0) };
                }
                unsafe extern "system" fn paint_during_placement(
                    hwnd: HWND,
                    message: u32,
                    wp: WPARAM,
                    lp: LPARAM,
                ) -> LRESULT {
                    // SAFETY: the saved original procedure belongs to this same live fixture HWND.
                    unsafe {
                        let result = CallWindowProcW(
                            std::mem::transmute::<isize, WNDPROC>(PREVIOUS.with(Cell::get)),
                            hwnd,
                            message,
                            wp,
                            lp,
                        );
                        if message == WM_WINDOWPOSCHANGED {
                            InvalidateRect(Some(hwnd), None, false).ok().unwrap();
                            UpdateWindow(hwnd).ok().unwrap();
                            TRANSITION_PAINTS.with(|count| count.set(count.get() + 1));
                        }
                        result
                    }
                }
                PREVIOUS.with(|previous| {
                    previous.set(SetWindowLongPtrW(
                        view.hwnd(),
                        GWLP_WNDPROC,
                        paint_during_placement as *const () as isize,
                    ))
                });
                view.set_skin(None, SkinSettings::default()).unwrap();
                SetWindowLongPtrW(view.hwnd(), GWLP_WNDPROC, PREVIOUS.with(Cell::get));
                assert!(TRANSITION_PAINTS.with(Cell::get) > 0);
            }
            std::fs::remove_dir_all(root).unwrap();
        }
        {
            use traffic_monitor_rs::skins::{LegacySkin, SkinSettings};
            let directory = std::path::Path::new("tests/fixtures/skins/xml_test");
            let skin = LegacySkin::read(directory).unwrap();
            let settings = SkinSettings::default();
            let frame = skin.render_png(&content, &settings, 96).unwrap();
            // The original source's independent pixel is RGBA(18,33,47,204).
            assert_eq!(frame.pixels[(20 * 232 + 220) * 4 + 3], 204);
            view.set_skin(Some(skin), settings).unwrap();
            for percent in [100, 80, 60, 40] {
                let mut settings = view.settings();
                settings.opacity = Some(percent);
                view.apply(settings).unwrap();
                assert!(IsWindowVisible(view.hwnd()).as_bool());
                assert!(view.has_skin());
                assert_eq!(view.settings().opacity, Some(percent));
                eprintln!(
                    "ticket50 native PNG UpdateLayeredWindow succeeded: opacity={percent} dpi={} source-alpha=204",
                    view.settings().dpi
                );
            }
            // Return through BMP and default modes: no SetLayeredWindowAttributes/ULW conflict.
            let skin =
                LegacySkin::read(std::path::Path::new("tests/fixtures/skins/legacy11")).unwrap();
            view.set_skin(Some(skin), SkinSettings::default()).unwrap();
            assert!(
                GetLayeredWindowAttributes(view.hwnd(), None, Some(&raw mut alpha), None).is_err()
            );
            assert_eq!(view.settings().alpha(), 102);
            view.set_skin(None, SkinSettings::default()).unwrap();
        }
        let mut text = [0u16; 512];
        let count = GetWindowTextW(view.hwnd(), &mut text);
        assert_eq!(
            String::from_utf16_lossy(&text[..usize::try_from(count).unwrap()]),
            content.text()
        );
        assert_eq!(
            SendMessageW(view.hwnd(), WM_NCHITTEST, None, None).0,
            isize::try_from(HTCAPTION).unwrap()
        );
        let mut settings = view.settings();
        settings.locked = true;
        settings.click_through = true;
        settings.hide_fullscreen = true;
        view.apply(settings).unwrap();
        assert_eq!(
            SendMessageW(view.hwnd(), WM_NCHITTEST, None, None).0,
            isize::try_from(HTTRANSPARENT).unwrap()
        );
        assert_ne!(
            u32::from_ne_bytes(GetWindowLongW(view.hwnd(), GWL_EXSTYLE).to_ne_bytes())
                & WS_EX_TRANSPARENT.0,
            0,
            "actual extended style={:#x}",
            GetWindowLongW(view.hwnd(), GWL_EXSTYLE)
        );
        {
            use windows::Win32::{Foundation::POINT, UI::Input::KeyboardAndMouse::IsWindowEnabled};
            assert!(IsWindowEnabled(view.hwnd()).as_bool());
            assert_ne!(
                GetWindowLongW(view.hwnd(), GWL_EXSTYLE).cast_unsigned() & WS_EX_LAYERED.0,
                0
            );
            GetLayeredWindowAttributes(view.hwnd(), None, Some(&raw mut alpha), None).unwrap();
            assert_eq!(alpha, view.settings().alpha());
            let bounds = view.bounds().unwrap();
            let underneath = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("BUTTON"),
                w!("mouse-through target"),
                WS_POPUP | WS_VISIBLE,
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let hit = WindowFromPoint(POINT {
                x: bounds.left + 5,
                y: bounds.top + 5,
            });
            let mut hit_class = [0u16; 256];
            let hit_length = GetClassNameW(hit, &mut hit_class);
            assert_eq!(
                hit,
                underneath,
                "mouse-through composition view must let native hit testing reach the window underneath; class={}, view={:?}, bounds={bounds:?}",
                String::from_utf16_lossy(&hit_class[..usize::try_from(hit_length).unwrap_or(0)]),
                view.hwnd()
            );
            let today = DisplaySettings::default()
                .with_items(vec![
                    traffic_monitor_rs::display_settings::MonitorItem::TodayTraffic,
                ])
                .unwrap();
            for bytes in [1024 * 1024, 2 * 1024 * 1024] {
                view.update(today.content(None).with_today_traffic(Some(bytes)))
                    .unwrap();
                windows::Win32::Graphics::Dwm::DwmFlush().unwrap();
                assert_eq!(
                    WindowFromPoint(POINT {
                        x: bounds.left + 5,
                        y: bounds.top + 5
                    }),
                    underneath,
                    "GPU content submission must preserve native mouse-through routing"
                );
            }
            view.update(content.clone()).unwrap();
            DestroyWindow(underneath).unwrap();
        }
        view.observe_fullscreen(true);
        assert!(!IsWindowVisible(view.hwnd()).as_bool());
        view.recover().unwrap();
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        assert!(
            windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(view.hwnd()).as_bool()
        );
        view.observe_fullscreen(false);
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        let mut settings = view.settings();
        settings.visible = false;
        view.apply(settings).unwrap();
        view.observe_fullscreen(false);
        assert!(!IsWindowVisible(view.hwnd()).as_bool());
        view.recover().unwrap();
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        assert!(!view.settings().click_through);
        assert!(!view.settings().locked);
        SetWindowPos(
            view.hwnd(),
            None,
            180,
            240,
            0,
            0,
            SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .unwrap();
        SendMessageW(view.hwnd(), WM_EXITSIZEMOVE, None, None);
        assert_eq!(view.settings().position, Some((180, 240)));
        let mut s = view.settings();
        s.always_on_top = false;
        view.apply(s).unwrap();
        view.observe_fullscreen(true);
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        assert_eq!(
            u32::from_ne_bytes(GetWindowLongW(view.hwnd(), GWL_EXSTYLE).to_ne_bytes())
                & WS_EX_TOPMOST.0,
            0
        );
        assert_eq!(
            SendMessageW(view.hwnd(), WM_NCHITTEST, None, None).0,
            isize::try_from(HTCAPTION).unwrap()
        );
        let suggested = windows::Win32::Foundation::RECT {
            left: 90000,
            top: -90000,
            right: 90500,
            bottom: -89700,
        };
        SendMessageW(
            view.hwnd(),
            WM_DPICHANGED,
            Some(WPARAM(144)),
            Some(LPARAM((&raw const suggested) as isize)),
        );
        assert_eq!(view.settings().dpi, 144);
        let mut rect = windows::Win32::Foundation::RECT::default();
        GetWindowRect(view.hwnd(), &raw mut rect).unwrap();
        assert!(rect.left < 90000 && rect.top >= 0);
        SendMessageW(view.hwnd(), WM_CLOSE, None, None);
        assert!(IsWindow(view.hwnd().into()).as_bool());
        assert!(IsWindow(parent.into()).as_bool());
        let previous_settings = view.settings();
        let mut invalid = previous_settings.clone();
        invalid.opacity = Some(50);
        assert!(view.apply(invalid).is_err());
        assert_eq!(view.settings(), previous_settings);
        DestroyWindow(view.hwnd()).unwrap();
        let mut unavailable = previous_settings.clone();
        unavailable.opacity = Some(100);
        assert!(view.apply(unavailable).is_err());
        assert_eq!(view.settings(), previous_settings);
        drop(view);
        SetThreadDpiAwarenessContext(previous_dpi);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap();
        CloseDesktop(desktop).unwrap();
    }
}

#[test]
fn maximized_work_area_and_other_monitor_do_not_count_as_fullscreen() {
    use traffic_monitor_rs::floating::foreground_covers_monitor;
    use windows::Win32::Foundation::RECT;
    let monitor = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    assert!(foreground_covers_monitor(monitor, monitor));
    assert!(!foreground_covers_monitor(
        RECT {
            bottom: 1040,
            ..monitor
        },
        monitor
    ));
    assert!(!foreground_covers_monitor(
        RECT {
            left: 1920,
            right: 3840,
            ..monitor
        },
        monitor
    ));
}
