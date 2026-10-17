//! Explicit visible fixture. Uses only synthetic process rows and a temporary preference root.
#![allow(unsafe_code, reason = "controlled native UI acceptance fixture")]
#[path = "process_details_acceptance/manual.rs"]
mod manual;
#[path = "../src/process_details_window.rs"]
mod process_details_window;
#[path = "process_details_acceptance/sequence.rs"]
mod sequence;
use std::{
    cell::RefCell,
    fs,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_details::ProcessDetailsModel,
    process_monitor::{
        CaptureState, ProcessIdentity, ProcessMonitorController, ProcessSnapshot, ProcessTraffic,
    },
};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Controls::{
                LVM_ENSUREVISIBLE, LVM_SCROLL, LVN_COLUMNCLICK, NM_DBLCLK, NMHDR, NMITEMACTIVATE,
                NMLISTVIEW,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, DispatchMessageW, GetDlgItem, MSG, PM_REMOVE,
                PeekMessageW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos,
                SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE, WM_CLOSE, WM_NOTIFY,
                WS_OVERLAPPEDWINDOW,
            },
        },
    },
    core::w,
};

fn pump(view: &process_details_window::ProcessDetailsWindow, duration: Duration) {
    let started = Instant::now();
    while started.elapsed() < duration {
        let mut message = MSG::default();
        // SAFETY: the fixture pumps only windows owned by this UI thread.
        unsafe {
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if !view.handle_message(&message) {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "controlled fixture stages and normal cleanup kept in one sequence"
)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let evidence = PathBuf::from(
        arguments
            .first()
            .ok_or("provide dedicated evidence directory")?,
    );
    let manual_seconds = sequence::manual_seconds(&arguments[1..])?;
    if manual_seconds.is_some() && evidence.exists() && fs::read_dir(&evidence)?.next().is_some() {
        return Err("manual DPI mode requires a fresh independent evidence directory".into());
    }
    fs::create_dir_all(&evidence)?;
    let root = evidence.join("temporary-preferences");
    fs::create_dir_all(&root)?;
    fs::write(evidence.join("pid.txt"), std::process::id().to_string())?;
    assert_eq!(process_details_window::OPEN_PROCESS_DETAILS, 41700);
    let monitor = ProcessMonitorController::start();
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    let mut sample = ProcessSnapshot {
        session_id: 1100,
        sequence: 1,
        interval_ns: 2_000_000_000,
        state: CaptureState::Available,
        ..ProcessSnapshot::idle()
    };
    sample.processes = (0..600)
        .map(|index| ProcessTraffic {
            identity: ProcessIdentity {
                pid: 4100 + index,
                started_at_100ns: Some(134_050_000_000_000_000 + u64::from(index) * 10_000_000),
                name: if index < 3 {
                    "fixture-browser.exe".into()
                } else {
                    format!("fixture-process-{index:03}.exe")
                },
            },
            upload_bytes: u64::from(index + 1) * 1024,
            download_bytes: u64::from(600 - index) * 2048,
        })
        .collect();
    model.borrow_mut().update(Some(&sample));
    // SAFETY: dedicated fixture owns all windows and sends notifications synchronously.
    unsafe {
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("process details fixture owner"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )?;
        let view = process_details_window::ProcessDetailsWindow::create(
            owner,
            root.clone(),
            Rc::clone(&model),
            monitor.handle(),
        )?;
        view.show();
        let hwnd = manual::owned_window()?;
        SetWindowTextW(
            hwnd,
            w!("TrafficMonitor Rust — 实时进程详情（合成测试数据）"),
        )?;
        let list = GetDlgItem(Some(hwnd), 2800)?;
        let mut sort = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: LVN_COLUMNCLICK,
            },
            iSubItem: 0,
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut sort) as isize)),
        );
        let mut expand = NMITEMACTIVATE {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: NM_DBLCLK,
            },
            iItem: 0,
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut expand) as isize)),
        );
        if let Some(seconds) = manual_seconds {
            let result = manual::run(
                &evidence,
                &root,
                owner,
                view,
                model,
                monitor.handle(),
                seconds,
            );
            DestroyWindow(owner)?;
            drop(monitor);
            return result;
        }
        fs::write(evidence.join("stage.txt"), "expanded")?;
        pump(&view, Duration::from_secs(12));
        SetWindowPos(hwnd, None, 80, 80, 640, 360, SWP_NOACTIVATE | SWP_NOZORDER)?;
        fs::write(evidence.join("stage.txt"), "minimum")?;
        pump(&view, Duration::from_secs(12));
        SendMessageW(list, LVM_ENSUREVISIBLE, Some(WPARAM(590)), Some(LPARAM(0)));
        SendMessageW(list, LVM_SCROLL, Some(WPARAM(600)), Some(LPARAM(0)));
        fs::write(evidence.join("stage.txt"), "scrolled")?;
        pump(&view, Duration::from_secs(12));
        SendMessageW(hwnd, WM_CLOSE, None, None);
        sample.sequence = 2;
        sample.processes.truncate(1);
        sample.processes[0].upload_bytes = 777;
        model.borrow_mut().update(Some(&sample));
        view.show();
        SetWindowPos(
            hwnd,
            None,
            100,
            100,
            1050,
            620,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )?;
        fs::write(evidence.join("stage.txt"), "reopened")?;
        pump(&view, Duration::from_secs(12));
        SendMessageW(hwnd, WM_CLOSE, None, None);
        drop(view);
        DestroyWindow(owner)?;
    }
    drop(monitor);
    fs::write(evidence.join("stage.txt"), "cleanly-finished")?;
    fs::remove_dir_all(root)?;
    Ok(())
}
