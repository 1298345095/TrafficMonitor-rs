//! Bounded visible probe: one shared monitor worker, no taskbar attachment or user settings.
#![allow(unsafe_code, reason = "bounded native UI probe owns all its windows")]
use std::{
    thread,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    floating::{FloatingSettings, FloatingWindow},
    monitor::MonitorWorker,
};
use windows::{
    Win32::UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE, GetWindowLongW,
            IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, TranslateMessage, WINDOW_EX_STYLE,
            WS_POPUP,
        },
    },
    core::w,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // SAFETY: the standalone probe creates its own controller and never attaches to Explorer.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let controller = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Floating probe controller"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )?;
        let settings = DisplaySettings::default();
        let view = FloatingWindow::create(
            controller,
            FloatingSettings {
                position: Some((30, 200)),
                ..Default::default()
            },
            settings.content(None),
        )?;
        let worker = MonitorWorker::start()?;
        println!(
            "pid={} hwnd={:?} settings={:?}",
            std::process::id(),
            view.hwnd(),
            view.settings()
        );
        let started = Instant::now();
        let mut stage = 0;
        while started.elapsed() < Duration::from_secs(12) {
            let mut message = MSG::default();
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
            view.update(settings.content(worker.snapshot().as_ref()))?;
            view.reconcile()?;
            let next = started.elapsed().as_secs();
            if next >= 5 && stage == 0 {
                let mut s = view.settings();
                s.locked = true;
                s.click_through = true;
                view.apply(s)?;
                println!(
                    "stage=mouse-through styles={:#x}",
                    GetWindowLongW(view.hwnd(), GWL_EXSTYLE)
                );
                stage = 1;
            }
            if next >= 7 && stage == 1 {
                let mut s = view.settings();
                s.visible = false;
                view.apply(s)?;
                println!(
                    "stage=hidden visible={}",
                    IsWindowVisible(view.hwnd()).as_bool()
                );
                stage = 2;
            }
            if next >= 9 && stage == 2 {
                view.recover()?;
                println!(
                    "stage=recovered visible={} settings={:?}",
                    IsWindowVisible(view.hwnd()).as_bool(),
                    view.settings()
                );
                stage = 3;
            }
            thread::sleep(Duration::from_millis(125));
        }
        drop(view);
        DestroyWindow(controller)?;
        println!("cleanup=complete");
    }
    Ok(())
}
