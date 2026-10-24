#![allow(
    unsafe_code,
    reason = "production window on a private non-input desktop with inert OS adapters"
)]
#[path = "../src/process_details_window.rs"]
#[allow(
    dead_code,
    reason = "fixture exercises context actions rather than all desktop entry points"
)]
mod process_details_window;
use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_actions::{Action, ActionOutcome, ActionTarget, ActionWorker},
    process_details::{ProcessDetailsModel, ProcessDetailsSettings, ProcessSort},
    process_monitor::{
        CaptureState, ProcessIdentity, ProcessMonitorController, ProcessSnapshot, ProcessTraffic,
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::{Controls::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

struct Dialogs {
    choices: RefCell<VecDeque<Action>>,
    seen: RefCell<Vec<ActionTarget>>,
    model: Rc<RefCell<ProcessDetailsModel>>,
    replacement: RefCell<Option<ProcessSnapshot>>,
}
impl process_details_window::ActionDialogs for Dialogs {
    fn choose(&self, hwnd: HWND, target: &ActionTarget, _point: POINT) -> Option<Action> {
        self.seen.borrow_mut().push(target.clone());
        if let Some(snapshot) = self.replacement.borrow_mut().take() {
            self.model.borrow_mut().update(Some(&snapshot));
            // SAFETY: initialized sort notification is delivered only to this private window.
            unsafe {
                let mut sort = NMLISTVIEW {
                    hdr: NMHDR {
                        hwndFrom: GetDlgItem(Some(hwnd), 2800).unwrap(),
                        idFrom: 2800,
                        code: LVN_COLUMNCLICK,
                    },
                    iSubItem: 1,
                    ..Default::default()
                };
                SendMessageW(
                    hwnd,
                    WM_NOTIFY,
                    Some(WPARAM(2800)),
                    Some(LPARAM((&raw mut sort) as isize)),
                );
            }
        }
        // SAFETY: this is our private parent; synchronous size dispatch models a nested native callback.
        unsafe {
            SendMessageW(hwnd, WM_SIZE, None, None);
        }
        self.choices.borrow_mut().pop_front()
    }
    fn confirm_end(&self, hwnd: HWND, _target: &ActionTarget) -> bool {
        // SAFETY: private fixture callback only; no system dialog or user desktop input.
        unsafe {
            SendMessageW(hwnd, WM_SIZE, None, None);
        }
        false
    }
}
fn text(hwnd: HWND) -> String {
    let mut buffer = [0_u16; 2048];
    // SAFETY: fixture-owned live HWND and writable UTF-16 storage.
    let length = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap()])
}
unsafe fn select(list: HWND, row: usize) {
    let clear = LVITEMW {
        stateMask: LVIS_SELECTED,
        ..Default::default()
    };
    let state = LVITEMW {
        stateMask: LVIS_SELECTED,
        state: LVIS_SELECTED,
        ..Default::default()
    };
    // SAFETY: private list and initialized notification storage live through synchronous calls.
    unsafe {
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(usize::MAX)),
            Some(LPARAM((&raw const clear) as isize)),
        );
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(row)),
            Some(LPARAM((&raw const state) as isize)),
        );
    }
}
unsafe fn menu(hwnd: HWND, list: HWND) {
    // SAFETY: keyboard context request for our private list, using its explicit selected row.
    unsafe {
        SendMessageW(
            hwnd,
            WM_CONTEXTMENU,
            Some(WPARAM(list.0 as usize)),
            Some(LPARAM(-1)),
        );
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "private desktop and native fixture ownership remain together"
)]
fn private_context_actions_require_member_keep_target_and_show_cancel_and_denied_results() {
    if std::env::var_os("TM_ACTION_WINDOW_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "private_context_actions_require_member_keep_target_and_show_cancel_and_denied_results", "--nocapture", "--test-threads=1"])
            .env("TM_ACTION_WINDOW_CHILD", "1").output().unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-actions-window-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    ProcessDetailsSettings {
        sort: ProcessSort::Pid,
        descending: false,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    let snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: [40, 41]
            .into_iter()
            .map(|pid| ProcessTraffic {
                identity: ProcessIdentity {
                    pid,
                    started_at_100ns: Some(u64::from(pid)),
                    name: "same.exe".into(),
                },
                upload_bytes: 13,
                download_bytes: 7,
            })
            .collect(),
        ..ProcessSnapshot::idle()
    };
    model.borrow_mut().update(Some(&snapshot));
    let (sent, received) = mpsc::channel();
    let worker = ActionWorker::with_executor(move |request| {
        sent.send(request.clone()).unwrap();
        ActionOutcome::Failed {
            operation: "ShellExecuteExW(properties)".into(),
            windows_error: Some(5),
            message: "fixture controlled denial".into(),
        }
    })
    .unwrap();
    let mut replacement = snapshot.clone();
    replacement.sequence = 2;
    replacement.processes[0].identity.started_at_100ns = Some(400);
    let dialogs = Rc::new(Dialogs {
        choices: RefCell::new(VecDeque::from([
            Action::Properties,
            Action::Terminate { confirmed: true },
        ])),
        seen: RefCell::new(Vec::new()),
        model: Rc::clone(&model),
        replacement: RefCell::new(Some(replacement)),
    });
    // SAFETY: child selects a fresh non-input desktop before creating any HWND, never SwitchDesktop.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Actions.Test.{}", std::process::id())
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
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("private actions"),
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
        let controller = ProcessMonitorController::start();
        let view = process_details_window::ProcessDetailsWindow::create_with_actions(
            owner,
            root.clone(),
            Rc::clone(&model),
            controller.handle(),
            worker,
            dialogs.clone(),
        )
        .unwrap();
        let data = traffic_monitor_rs::user_data::UserData::open_at(&root).unwrap();
        let log = Rc::new(RefCell::new(
            traffic_monitor_rs::diagnostics::RunLog::start(&data).unwrap(),
        ));
        let log_path = log.borrow().path().to_owned();
        view.set_log(Rc::clone(&log));
        view.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        let feedback = GetDlgItem(Some(hwnd), 2807).unwrap();
        select(list, 0);
        menu(hwnd, list);
        assert!(text(feedback).contains("成员"));
        assert!(dialogs.seen.borrow().is_empty());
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
        select(list, 1);
        menu(hwnd, list);
        let request = received.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(request.target.identity.pid, 40);
        assert_eq!(request.target.identity.started_at_100ns, Some(40));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !text(feedback).contains("权限不足") && Instant::now() < deadline {
            view.refresh();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(text(feedback).contains("PID 40"));
        assert!(text(feedback).contains("权限不足"));
        SendMessageW(feedback, EM_SETSEL, Some(WPARAM(10)), Some(LPARAM(15)));
        view.refresh();
        assert_eq!(
            SendMessageW(feedback, EM_GETSEL, None, None).0,
            0x000F_000A, // EM_GETSEL packs end=15 and start=10 in its return value.
            "refresh must preserve the user's selected error text for reading/copying"
        );
        let before_blank = dialogs.seen.borrow().len();
        let mut bounds = windows::Win32::Foundation::RECT::default();
        GetClientRect(list, &raw mut bounds).unwrap();
        let mut blank = POINT {
            x: 4,
            y: bounds.bottom - 4,
        };
        assert!(ClientToScreen(list, &raw mut blank).as_bool());
        let x = blank.x.to_le_bytes();
        let y = blank.y.to_le_bytes();
        let position = isize::try_from(i32::from_le_bytes([x[0], x[1], y[0], y[1]])).unwrap();
        SendMessageW(
            hwnd,
            WM_CONTEXTMENU,
            Some(WPARAM(list.0 as usize)),
            Some(LPARAM(position)),
        );
        assert_eq!(
            dialogs.seen.borrow().len(),
            before_blank,
            "blank right click must not act on an old selected row"
        );
        menu(hwnd, list);
        assert!(text(feedback).contains("已取消"));
        assert!(received.try_recv().is_err());
        let diagnostic = std::fs::read_to_string(&log_path).unwrap();
        assert!(
            diagnostic
                .lines()
                .any(|line| line.contains("module=process-actions")
                    && line.contains("operation=properties")
                    && line.contains("result=denied")
                    && line.contains("windows_error=5"))
        );
        assert!(diagnostic.contains("pid=40"));
        assert!(
            diagnostic
                .lines()
                .any(|line| line.contains("operation=terminate")
                    && line.contains("result=cancelled"))
        );
        drop(view);
        log.borrow_mut().normal_exit().unwrap();
        DestroyWindow(owner).unwrap();
        drop(controller);
    }
    std::fs::remove_dir_all(root).unwrap();
}
