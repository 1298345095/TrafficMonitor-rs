//! Opt-in visible ticket 38 fixture. Never run automatically: it opens a real standalone window.
#![allow(
    unsafe_code,
    reason = "owned child handles and standalone native window/message loop"
)]
#[path = "../src/process_details_window.rs"]
#[allow(
    dead_code,
    reason = "standalone fixture does not use every production desktop entry point"
)]
mod process_details_window;
use std::{
    cell::RefCell,
    error::Error,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::PathBuf,
    process::{Child, Command, Stdio},
    rc::Rc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_details::{ProcessDetailsModel, ProcessDetailsSettings, ProcessSort},
    process_monitor::{
        CaptureState, ConnectionSnapshot, ProcessConnections, ProcessIdentity,
        ProcessMonitorController, ProcessSnapshot, ProcessTraffic,
    },
};
use windows::{
    Win32::{
        Foundation::{FILETIME, HANDLE},
        System::Threading::{CREATE_NO_WINDOW, GetProcessTimes},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, IsWindowVisible,
            KillTimer, MSG, SetTimer, TranslateMessage, WINDOW_EX_STYLE, WM_TIMER,
            WS_OVERLAPPEDWINDOW,
        },
    },
    core::w,
};

struct OwnedChild(Child);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(3);
        while self.0.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill(); // std Child retains the exact owned creation handle.
        }
        let _ = self.0.wait();
    }
}
fn child() -> Result<(OwnedChild, ProcessIdentity), Box<dyn Error>> {
    let child = Command::new(std::env::current_exe()?)
        .arg("--inert-child")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    let mut created = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: borrowed native process handle stays owned by Child; initialized outputs live through call.
    unsafe {
        GetProcessTimes(
            HANDLE(child.as_raw_handle()),
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )?;
    }
    let identity = ProcessIdentity {
        pid: child.id(),
        started_at_100ns: Some(
            u64::from(created.dwLowDateTime) | u64::from(created.dwHighDateTime) << 32,
        ),
        name: "ticket38-owned-inert-fixture.exe".into(),
    };
    Ok((OwnedChild(child), identity))
}

#[allow(
    clippy::too_many_lines,
    reason = "explicit opt-in fixture keeps its complete owned UI/child lifetime together"
)]
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|arg| arg == "--inert-child") {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        return Ok(());
    }
    if args.len() != 3 || args[1] != "--root" {
        return Err("usage: process_actions_manual --root <fresh fixture output directory>; real visible UI requires fresh coordination".into());
    }
    let root = PathBuf::from(&args[2]);
    std::fs::create_dir(&root)?; // Fresh, explicit fixture directory only; no normal app data.
    let (first, first_id) = child()?;
    let (second, second_id) = child()?;
    let identities = [first_id, second_id];
    let path = std::env::current_exe()?;
    std::fs::write(
        root.join("fixture.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "build_id": traffic_monitor_rs::diagnostics::BUILD_ID,
            "executable": path, "children": identities,
            "scope": "two owned inert children only; collection commands are not handled by the inert owner"
        }))?,
    )?;
    println!("fixture root={} children={:?}", root.display(), identities);
    ProcessDetailsSettings {
        sort: ProcessSort::Pid,
        descending: false,
        ..Default::default()
    }
    .save(&root)?;
    let snapshot = ProcessSnapshot {
        session_id: 38,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: identities
            .iter()
            .map(|identity| ProcessTraffic {
                identity: identity.clone(),
                upload_bytes: 13,
                download_bytes: 7,
            })
            .collect(),
        connections: Some(ConnectionSnapshot {
            session_id: 38,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            errors: vec![],
            truncated: false,
            processes: identities
                .iter()
                .map(|identity| ProcessConnections {
                    identity: identity.clone(),
                    path: Some(path.to_string_lossy().into_owned()),
                    path_error: None,
                    rows: vec![],
                    rows_complete: true,
                })
                .collect(),
        }),
        ..ProcessSnapshot::idle()
    };
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    model.borrow_mut().update(Some(&snapshot));
    let data = traffic_monitor_rs::user_data::UserData::open_at(&root)?;
    let log = Rc::new(RefCell::new(
        traffic_monitor_rs::diagnostics::RunLog::start(&data)?,
    ));
    // SAFETY: this fixture owns its standalone parent/details HWND and pumps only its own thread's messages.
    unsafe {
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("ticket38 inert owner"),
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
        let controller = ProcessMonitorController::start(); // Read-only SCM query; never enable/request collection.
        let view = process_details_window::ProcessDetailsWindow::create(
            owner,
            root.clone(),
            model,
            controller.handle(),
        )?;
        view.set_log(Rc::clone(&log));
        view.show();
        SetTimer(Some(owner), 38, 200, None);
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
            if message.hwnd == owner && message.message == WM_TIMER {
                if !IsWindowVisible(view.hwnd()).as_bool() {
                    break;
                }
                view.refresh();
                continue;
            }
            if !view.handle_message(&message) {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
        KillTimer(Some(owner), 38)?;
        drop(view);
        DestroyWindow(owner)?;
        drop(controller);
    }
    log.borrow_mut().normal_exit()?;
    drop(first);
    drop(second);
    println!("fixture closed; only its owned children cleaned up");
    Ok(())
}
