//! Explicit bounded native-taskbar check; no persisted preferences or collector are opened.
#![allow(unsafe_code)]
use std::time::{Duration, Instant};
use traffic_monitor_rs::{
    display_settings::{
        DisplaySettings, MemoryUnit, MonitorItem, NativeTaskbarPosition, NetworkUnit,
    },
    taskbar::{ReconcileOutcome, TaskbarDisplay},
    taskbar_appearance::{Appearance, ThemeState},
};
use windows::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, IsWindow, MSG, PM_REMOVE,
            PeekMessageW, TranslateMessage, WINDOW_EX_STYLE, WS_POPUP,
        },
    },
};
use windows_strings::w;

const DEFAULT_DURATION_SECONDS: u64 = 20;
const MAX_DURATION_SECONDS: u64 = 120;
const RECONCILE_INTERVAL: Duration = Duration::from_millis(250);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "four".into());
    let duration = std::env::args()
        .nth(2)
        .map(|value| value.parse::<u64>())
        .transpose()?
        .unwrap_or(DEFAULT_DURATION_SECONDS);
    if !(1..=MAX_DURATION_SECONDS).contains(&duration) {
        return Err("acceptance duration must be between 1 and 120 seconds".into());
    }
    // SAFETY: this explicit acceptance executable owns its apartment and invisible controller.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let controller = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Taskbar layout acceptance"),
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
        let settings = if mode.starts_with("minimal") {
            DisplaySettings::new(
                vec![MonitorItem::Memory],
                NetworkUnit::Kibibytes,
                MemoryUnit::Percent,
                1000,
            )?
        } else {
            DisplaySettings::default()
        };
        let settings = if mode.ends_with("-right") {
            settings.with_native_taskbar_position(NativeTaskbarPosition::BeforeNotificationArea)
        } else {
            settings
        };
        let content =
            Appearance::default().content(settings.content(None), None, 1, ThemeState::default());
        let content = if mode.starts_with("ranking") {
            content.with_ranking_area(100)
        } else {
            content
        };
        let mut display = TaskbarDisplay::attach(controller, content)?;
        let status = display.status()?;
        println!(
            "pid={} controller={} view={} left={} right={}",
            std::process::id(),
            controller.0 as usize,
            status.window.0 as usize,
            status.view.left,
            status.view.right
        );
        let started = Instant::now();
        let mut reconciled = Instant::now();
        let mut layout_error = None;
        while IsWindow(Some(controller)).as_bool()
            && started.elapsed() < Duration::from_secs(duration)
        {
            let mut message = MSG::default();
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
            if reconciled.elapsed() >= RECONCILE_INTERVAL {
                match display.reconcile() {
                    Ok(outcome) => {
                        layout_error = None;
                        if outcome != ReconcileOutcome::Unchanged {
                            println!("reconciled={outcome:?} status={:?}", display.status()?);
                        }
                    }
                    Err(error) => {
                        eprintln!("reconcile: {error}");
                        layout_error = Some(error);
                    }
                }
                reconciled = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        display.detach()?;
        if IsWindow(Some(controller)).as_bool() {
            DestroyWindow(controller)?;
        }
        CoUninitialize();
        if let Some(error) = layout_error {
            return Err(error.into());
        }
    }
    Ok(())
}
