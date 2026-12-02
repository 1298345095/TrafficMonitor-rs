#![allow(
    unsafe_code,
    reason = "native rendering boundary on a private non-input desktop"
)]
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    floating::{FloatingSettings, FloatingWindow},
    skins::{LegacySkin, SkinSettings},
};
use windows::{
    Win32::{
        Foundation::COLORREF,
        System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one child owns the private desktop and all native transition checks"
)]
fn switching_png_bmp_default_and_bad_image_keeps_native_view_operable() {
    if std::env::var_os("TM_PNG_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "switching_png_bmp_default_and_bad_image_keeps_native_view_operable",
                "--test-threads=1",
            ])
            .env("TM_PNG_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    // SAFETY: fresh child creates its own desktop, never sets the input desktop, and closes all HWNDs first.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.PNG.Test.{}", std::process::id())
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
            w!("PNG fixture"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            100,
            100,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let content = DisplaySettings::default().content(None);
        let view = FloatingWindow::create(parent, FloatingSettings::default(), content).unwrap();
        let png = LegacySkin::read(std::path::Path::new("tests/fixtures/skins/xml_test")).unwrap();
        let bmp = LegacySkin::read(std::path::Path::new("tests/fixtures/skins/legacy11")).unwrap();
        // Match controller startup: retain the requested visibility while restoring the skin,
        // then expose a complete frame without waiting for the controller's message loop.
        for skin in [None, Some(png.clone()), Some(bmp.clone())] {
            let prepared = FloatingWindow::create_deferred(
                parent,
                FloatingSettings::default(),
                DisplaySettings::default().content(None),
            )
            .unwrap();
            assert!(prepared.settings().visible);
            assert!(!IsWindowVisible(prepared.hwnd()).as_bool());
            prepared.set_skin(skin, SkinSettings::default()).unwrap();
            prepared.apply(prepared.settings()).unwrap();
            prepared.observe_fullscreen(false);
            assert!(!IsWindowVisible(prepared.hwnd()).as_bool());
            prepared.present().unwrap();
            assert!(IsWindowVisible(prepared.hwnd()).as_bool());
            assert!(
                !windows::Win32::Graphics::Gdi::GetUpdateRect(prepared.hwnd(), None, false)
                    .as_bool()
            );
        }
        let mut color = COLORREF(0);
        let mut alpha = 0;
        let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
        assert!(
            GetLayeredWindowAttributes(
                view.hwnd(),
                Some(&raw mut color),
                Some(&raw mut alpha),
                Some(&raw mut flags)
            )
            .is_err()
        );
        view.set_skin(Some(png.clone()), SkinSettings::default())
            .unwrap();
        assert!(
            GetLayeredWindowAttributes(
                view.hwnd(),
                Some(&raw mut color),
                Some(&raw mut alpha),
                Some(&raw mut flags)
            )
            .is_err()
        );
        let bounds = view.bounds().unwrap();
        let mask_root = std::env::temp_dir().join(format!("tm-png-mask-{}", std::process::id()));
        std::fs::create_dir_all(&mask_root).unwrap();
        for name in ["skin.xml", "background.png", "background_l.png"] {
            std::fs::copy(png.directory.join(name), mask_root.join(name)).unwrap();
        }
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
        std::fs::write(mask_root.join("background_mask.bmp"), mask).unwrap();
        view.set_skin(
            Some(LegacySkin::read(&mask_root).unwrap()),
            SkinSettings::default(),
        )
        .unwrap();
        {
            use windows::Win32::Graphics::Gdi::{
                CreateRectRgn, DeleteObject, GetWindowRgn, PtInRegion,
            };
            let region = CreateRectRgn(0, 0, 0, 0);
            assert!(GetWindowRgn(view.hwnd(), region).0 > 0);
            assert!(!PtInRegion(region, 2, 10).as_bool());
            assert!(PtInRegion(region, 200, 10).as_bool());
            let _ = DeleteObject(region.into());
        }
        verify_alpha_input(&view, &png);
        let mut bad = png.clone();
        bad.background_small = bad.directory.join("missing.png");
        assert!(view.set_skin(Some(bad), SkinSettings::default()).is_err());
        assert_eq!(view.bounds().unwrap(), bounds);
        view.set_skin(Some(bmp), SkinSettings::default()).unwrap();
        assert!(
            GetLayeredWindowAttributes(
                view.hwnd(),
                Some(&raw mut color),
                Some(&raw mut alpha),
                Some(&raw mut flags)
            )
            .is_err()
        );
        view.set_skin(
            Some(png),
            SkinSettings {
                large: true,
                ..Default::default()
            },
        )
        .unwrap();
        view.set_skin(None, SkinSettings::default()).unwrap();
        view.update(DisplaySettings::default().content(None))
            .unwrap();
        assert!(IsWindow(Some(view.hwnd())).as_bool());
        drop(view);
        std::fs::remove_dir_all(mask_root).unwrap();
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap();
        CloseDesktop(desktop).unwrap();
    }
}

/// Runs only in the child on its private, non-input desktop.
#[allow(
    clippy::too_many_lines,
    reason = "one fixture owns all native hit-test resources"
)]
fn verify_alpha_input(view: &FloatingWindow, png: &LegacySkin) {
    use windows::Win32::{
        Foundation::POINT,
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{CreateRectRgn, DeleteObject, GetWindowRgn, NULLREGION, PtInRegion},
        },
    };
    let mut transparent = png.clone();
    let background = std::path::Path::new("tests/fixtures/transparent-pixel.png").to_owned();
    transparent.background_small.clone_from(&background);
    transparent.background_large = background;
    transparent.small.items.clear();
    transparent.large.items.clear();
    view.set_skin(Some(transparent.clone()), SkinSettings::default())
        .unwrap();
    let bounds = view.bounds().unwrap();
    // SAFETY: caller is the private-desktop child. All live HWND/HRGN handles are owned here;
    // WindowFromPoint checks native routing without moving the pointer or sending real input.
    unsafe {
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        let underneath = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("BUTTON"),
            w!("PNG transparent input target"),
            WS_POPUP | WS_VISIBLE,
            bounds.left,
            bounds.top,
            width,
            height,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let region = CreateRectRgn(0, 0, 0, 0);
        assert_eq!(
            GetWindowRgn(view.hwnd(), region),
            NULLREGION,
            "a completely transparent PNG must not fall back to a rectangular hit target"
        );
        DwmFlush().unwrap();
        let point = POINT {
            x: bounds.left + width / 2,
            y: bounds.top + height / 2,
        };
        assert_eq!(WindowFromPoint(point), underneath);

        transparent.small.items.clone_from(&png.small.items);
        transparent.large.items.clone_from(&png.large.items);
        view.set_skin(Some(transparent), SkinSettings::default())
            .unwrap();
        assert_ne!(GetWindowRgn(view.hwnd(), region).0, 0);
        let mut ink = None;
        let mut gap = None;
        for y in 0..height {
            for x in 0..width {
                let point = POINT {
                    x: bounds.left + x,
                    y: bounds.top + y,
                };
                if PtInRegion(region, x, y).as_bool() {
                    ink.get_or_insert(point);
                } else {
                    gap.get_or_insert(point);
                }
            }
        }
        let ink = ink.expect("text over transparent PNG must remain visible and draggable");
        let gap = gap.expect("text must not make the whole transparent background clickable");
        DwmFlush().unwrap();
        assert_eq!(WindowFromPoint(ink), view.hwnd());
        assert_eq!(WindowFromPoint(gap), underneath);
        for through in [true, false] {
            let mut settings = view.settings();
            settings.click_through = through;
            settings.opacity = Some(60);
            view.apply(settings).unwrap();
            view.update(
                DisplaySettings::default()
                    .content(None)
                    .with_today_traffic(Some(2048)),
            )
            .unwrap();
            DwmFlush().unwrap();
            assert_eq!(
                WindowFromPoint(ink),
                if through { underneath } else { view.hwnd() }
            );
            assert_eq!(WindowFromPoint(gap), underneath);
        }
        DeleteObject(region.into()).ok().unwrap();
        DestroyWindow(underneath).unwrap();
    }
}
