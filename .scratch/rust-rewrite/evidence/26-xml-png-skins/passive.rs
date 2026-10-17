//! Bounded passive Windows-compositing probe. Run only after the coordinator releases the desktop.
#![allow(unsafe_code)]
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    floating::{FloatingSettings, FloatingWindow},
    skins::{LegacySkin, SkinSettings},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::w,
};
unsafe extern "system" fn background_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    // SAFETY: unhandled message values are forwarded to Windows unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

unsafe fn pump(duration: Duration) {
    let start = Instant::now();
    while start.elapsed() < duration {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
unsafe fn capture(bounds: RECT) -> windows::core::Result<Vec<u8>> {
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: 40,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: own positive bounds have just been verified; the DIB is restored and freed below.
    unsafe {
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let memory = CreateCompatibleDC(None);
        let screen = GetDC(None);
        let previous = SelectObject(memory, bitmap.into());
        let result = BitBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(screen),
            bounds.left,
            bounds.top,
            SRCCOPY,
        );
        let bytes = if result.is_ok() {
            std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize).to_vec()
        } else {
            Vec::new()
        };
        SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        result?;
        Ok(bytes)
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args_os().collect::<Vec<_>>();
    let fixtures = Path::new(args.get(1).ok_or("fixture directory required")?);
    let output = Path::new(args.get(2).ok_or("private output directory required")?);
    fs::create_dir_all(output)?;
    // SAFETY: only this thread's DPI context is changed; no OS DPI, foreground, input or topmost changes.
    unsafe {
        let previous_dpi = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let foreground = GetForegroundWindow();
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let brush = CreateSolidBrush(COLORREF(0x0080_5020));
        let class = WNDCLASSW {
            lpfnWndProc: Some(background_proc),
            hInstance: instance,
            hbrBackground: brush,
            lpszClassName: w!("TrafficMonitorRs.PNG.Passive.Background"),
            ..Default::default()
        };
        RegisterClassW(&class);
        // An ordinary no-activate background owns every pixel in the possible screenshot crop.
        let background = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.lpszClassName,
            w!("Owned PNG compositing background"),
            WS_POPUP,
            40,
            80,
            440,
            260,
            None,
            None,
            Some(instance),
            None,
        )?;
        let _ = ShowWindow(background, SW_SHOWNOACTIVATE);
        let _ = UpdateWindow(background);
        let display = DisplaySettings::default();
        let content = display.content(None);
        let view = FloatingWindow::create(
            background,
            FloatingSettings {
                always_on_top: false,
                locked: true,
                position: Some((56, 96)),
                ..Default::default()
            },
            content,
        )?;
        let mut records = Vec::new();
        for fixture in ["xml_test", "png_default"] {
            for large in [false, true] {
                let skin = LegacySkin::read(&fixtures.join(fixture))?;
                let content = display.content_for_items(None, &skin.monitor_items());
                let settings = SkinSettings {
                    large,
                    ..Default::default()
                };
                view.set_skin(Some(skin.clone()), settings.clone())?;
                view.update(content.clone())?;
                pump(Duration::from_millis(250));
                let bounds = view.bounds()?;
                let dpi = GetDpiForWindow(view.hwnd());
                let width = bounds.right - bounds.left;
                let height = bounds.bottom - bounds.top;
                let mut owned = GetForegroundWindow() == foreground;
                // Check every crop pixel and a surrounding border, so foreign occlusion skips capture.
                for y in bounds.top - 2..bounds.bottom + 2 {
                    for x in bounds.left - 2..bounds.right + 2 {
                        let hit = WindowFromPoint(POINT { x, y });
                        if hit != view.hwnd() && hit != background {
                            owned = false;
                            break;
                        }
                    }
                    if !owned {
                        break;
                    }
                }
                let name = format!("{fixture}-{}", if large { "large" } else { "small" });
                let mut record = format!(
                    "{{\"case\":\"{name}\",\"dpi\":{dpi},\"width\":{width},\"height\":{height},\"owned\":{owned}"
                );
                if owned {
                    let frame = skin.render_png(&content, &settings, dpi)?;
                    let actual = capture(bounds)?;
                    // Compare only pixels without text, known from the original layout rectangles.
                    let mut checked = 0;
                    let mut different = 0;
                    let mut maximum = 0;
                    for y in 0..height {
                        for x in 0..width {
                            let text = skin.layout(large).items.iter().any(|p| {
                                p.show
                                    && x >= p.x * dpi as i32 / 96 - 3
                                    && x < (p.x + p.width) * dpi as i32 / 96 + 3
                                    && y >= p.y * dpi as i32 / 96 - 3
                                    && y < (p.y + skin.text_height) * dpi as i32 / 96 + 3
                            });
                            if text {
                                continue;
                            }
                            let i = ((y * width + x) * 4) as usize;
                            let alpha = frame.pixels[i + 3] as u32;
                            for (channel, bg) in [128u32, 80, 32].into_iter().enumerate() {
                                let expected = (frame.pixels[i + channel] as u32
                                    + (bg * (255 - alpha) + 127) / 255)
                                    .min(255) as i32;
                                let delta = (actual[i + channel] as i32 - expected).abs();
                                maximum = maximum.max(delta);
                                if delta > 1 {
                                    different += 1;
                                }
                            }
                            checked += 1;
                        }
                    }
                    fs::write(output.join(format!("{name}.bgra")), actual)?;
                    record.push_str(&format!(",\"checked_background_pixels\":{checked},\"different_channels_over_one\":{different},\"max_channel_difference\":{maximum}"));
                }
                record.push('}');
                records.push(record);
            }
        }
        drop(view);
        DestroyWindow(background)?;
        let _ = DeleteObject(brush.into());
        SetThreadDpiAwarenessContext(previous_dpi);
        fs::write(
            output.join("compositing.json"),
            format!("[{}]", records.join(",\n")),
        )?;
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
