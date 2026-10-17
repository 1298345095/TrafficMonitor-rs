//! Native optional-service panel. SCM and pipe work stay on its worker thread.
#![allow(
    unsafe_code,
    reason = "native window callbacks and owned child controls"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    cell::{Cell, RefCell},
    fmt::Write as _,
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level, RunLog},
    process_monitor::{CaptureState, ProcessSnapshot},
    service::{
        self, CollectionState, PIPE_NAME, PipeClient, ServiceAction, ServiceLocation, ServiceState,
    },
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
                ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, FindWindowW, GWLP_USERDATA, GetDlgItem,
                GetWindowLongPtrW, HMENU, IDC_ARROW, KillTimer, LoadCursorW, RegisterClassW,
                SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
                SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_CREATE,
                WM_NCCREATE, WM_NCDESTROY, WM_TIMER, WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW,
                WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN: u16 = 40300;
const TIMER: usize = 1400;
const STATUS: usize = 1400;
enum Command {
    Manage(ServiceAction),
    Request(bool),
    Refresh,
    Quit,
}

fn control_command(id: usize) -> Option<Command> {
    match id {
        1402 => Some(Command::Manage(ServiceAction::Install)),
        1403 => Some(Command::Manage(ServiceAction::Start)),
        1404 => Some(Command::Manage(ServiceAction::Stop)),
        1405 => Some(Command::Manage(ServiceAction::Uninstall)),
        1406 => Some(Command::Request(true)),
        1407 => Some(Command::Request(false)),
        1409 => Some(Command::Refresh),
        2300 => Some(Command::Manage(ServiceAction::Update)),
        _ => None,
    }
}
struct Update {
    text: String,
    operation: &'static str,
    error: Option<i32>,
    tcp: Option<ProcessSnapshot>,
}
struct Panel {
    owned_by_window: Cell<bool>,
    commands: Sender<Command>,
    updates: Receiver<Update>,
    log: Rc<RefCell<RunLog>>,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub fn show(owner: HWND, log: Rc<RefCell<RunLog>>) -> windows::core::Result<()> {
    // SAFETY: static class/title; HWND owner belongs to the desktop UI thread.
    unsafe {
        let existing = FindWindowW(w!("TrafficMonitorRs.Service.v1"), None).unwrap_or_default();
        if !existing.is_invalid() {
            let _ = ShowWindow(existing, SW_RESTORE);
            let _ = SetForegroundWindow(existing);
            return Ok(());
        }
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: w!("TrafficMonitorRs.Service.v1"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        let _ = RegisterClassW(&raw const class);
        let (commands, requests) = mpsc::channel();
        let (updates, responses) = mpsc::channel();
        std::thread::spawn(move || worker(&requests, &updates));
        let state = Box::new(Panel {
            owned_by_window: Cell::new(false),
            commands,
            updates: responses,
            log,
        });
        let pointer = &raw const *state;
        let result = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("TrafficMonitorRs.Service.v1"),
            w!("可选进程采集服务"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            760,
            650,
            Some(owner),
            None,
            Some(instance),
            Some(pointer.cast()),
        );
        match result {
            Ok(hwnd) => {
                state.owned_by_window.set(true);
                let _ = Box::into_raw(state);
                let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
}
fn worker(requests: &Receiver<Command>, updates: &Sender<Update>) {
    worker_with_service(
        requests,
        updates,
        PIPE_NAME,
        service::query,
        service::request_elevation,
    );
}

#[allow(
    clippy::too_many_lines,
    reason = "single service connection state loop"
)]
fn worker_with_service(
    requests: &Receiver<Command>,
    updates: &Sender<Update>,
    pipe_name: &str,
    query: impl Fn() -> std::io::Result<ServiceState>,
    manage: impl Fn(ServiceAction) -> std::io::Result<()>,
) {
    let mut client = None;
    let mut requested = false;
    let mut waiting = None;
    let mut previous = String::new();
    let mut failed_operation = false;
    let mut awaiting_snapshot = false;
    let mut latest_sequence = None;
    let mut latest_capture_state = None;
    let mut active_requests = 0;
    loop {
        match requests.recv_timeout(Duration::from_millis(200)) {
            Ok(Command::Quit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Command::Request(value)) => {
                failed_operation = false;
                previous.clear();
                requested = value;
                waiting = None;
                client = None;
                awaiting_snapshot = false;
                latest_sequence = None;
                latest_capture_state = None;
            }
            Ok(Command::Refresh) => {
                failed_operation = false;
                previous.clear();
                latest_sequence = None;
                latest_capture_state = None;
            }
            Ok(Command::Manage(action)) => {
                failed_operation = false;
                previous.clear();
                client = None;
                waiting = None;
                latest_sequence = None;
                latest_capture_state = None;
                let _ = updates.send(Update {
                    text: "正在处理服务操作…基础监控继续运行。".into(),
                    operation: "manage",
                    error: None,
                    tcp: None,
                });
                let result = manage(action);
                match result {
                    Ok(()) => {
                        let _ = updates.send(Update {
                            text: "操作完成，正在读取实际服务状态…".into(),
                            operation: "manage_ok",
                            error: None,
                            tcp: None,
                        });
                    }
                    Err(error) => {
                        let text = if error.raw_os_error() == Some(1223) {
                            "已取消管理员授权；基础监控继续运行。".to_owned()
                        } else {
                            format!(
                                "服务操作失败：{error}；实际服务状态：{:?}；基础监控继续运行。",
                                query()
                            )
                        };
                        let _ = updates.send(Update {
                            text,
                            operation: "manage_failed",
                            error: error.raw_os_error(),
                            tcp: None,
                        });
                        failed_operation = true;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if failed_operation {
            continue;
        }
        let state = query();
        let text = match state {
            Ok(ServiceState::Missing) => {
                client = None;
                "未安装。基础监控可正常使用；安装需管理员授权。".into()
            }
            Ok(ServiceState::Stopped) => {
                client = None;
                "服务已停止。可显式启动。".into()
            }
            Ok(ServiceState::Starting) => "服务启动中…".into(),
            Ok(ServiceState::Stopping) => "服务停止中…".into(),
            Ok(ServiceState::Other(value)) => format!("服务状态：{value}"),
            Ok(ServiceState::Running { pid }) => {
                if client.is_none() {
                    match PipeClient::connect(pipe_name, pid) {
                        Ok(mut value) => {
                            if value.request_collection(requested).is_ok() {
                                client = Some(value);
                                awaiting_snapshot = false;
                                waiting = Some(Instant::now());
                            }
                        }
                        Err(error) => {
                            let text = format!("服务运行中，连接失败：{error}");
                            if text != previous {
                                let _ = updates.send(Update {
                                    text: text.clone(),
                                    operation: "connect_failed",
                                    error: error.raw_os_error(),
                                    tcp: None,
                                });
                                previous = text;
                            }
                            continue;
                        }
                    }
                }
                if let Some(value) = client.as_mut() {
                    if awaiting_snapshot {
                        match value.receive_snapshot() {
                            Ok(Some(snapshot)) => {
                                awaiting_snapshot = false;
                                waiting = None;
                                let sequence =
                                    (snapshot.session_id, snapshot.sequence, snapshot.state);
                                let state =
                                    (snapshot.session_id, snapshot.state, snapshot.error.clone());
                                if latest_sequence.as_ref() != Some(&sequence) {
                                    previous = format!(
                                        "服务可用（应用请求数 {active_requests}）。{}",
                                        capture_text(&snapshot)
                                    );
                                    let _ = updates.send(Update {
                                        text: previous.clone(),
                                        operation: if latest_capture_state.as_ref() == Some(&state)
                                        {
                                            "tcp_sample"
                                        } else {
                                            "capture_state"
                                        },
                                        error: snapshot
                                            .error
                                            .as_ref()
                                            .and_then(|error| error.windows_error),
                                        tcp: Some(snapshot),
                                    });
                                    latest_sequence = Some(sequence);
                                    latest_capture_state = Some(state);
                                }
                                continue;
                            }
                            Ok(None)
                                if waiting.is_some_and(|start: Instant| {
                                    start.elapsed() < Duration::from_secs(2)
                                }) =>
                            {
                                continue;
                            }
                            result => {
                                let text = match result {
                                    Err(error) => format!("TCP 快照连接失败：{error}"),
                                    _ => "TCP 快照响应超时".into(),
                                };
                                let _ = updates.send(Update {
                                    text,
                                    operation: "snapshot_failed",
                                    error: Some(1460),
                                    tcp: None,
                                });
                                client = None;
                                previous.clear();
                                latest_capture_state = None;
                                continue;
                            }
                        }
                    }
                    match value.receive() {
                        Ok(Some(status)) => {
                            active_requests = status.requests;
                            waiting = None;
                            if requested && value.request_snapshot().is_ok() {
                                awaiting_snapshot = true;
                                waiting = Some(Instant::now());
                            }
                            if requested && latest_capture_state.is_some() {
                                previous.clone()
                            } else {
                                format!(
                                    "服务可用：{}（应用请求数 {}）。TCP IPv4；IPv6 尚未验收；UDP 尚不支持。",
                                    if status.state == CollectionState::Idle {
                                        "空闲"
                                    } else {
                                        "已收到采集请求"
                                    },
                                    status.requests
                                )
                            }
                        }
                        Ok(None) => {
                            if waiting.is_some_and(|start: Instant| {
                                start.elapsed() > Duration::from_secs(2)
                            }) {
                                client = None;
                                "服务响应超时，正在重新连接…".into()
                            } else {
                                if waiting.is_none() {
                                    if value.request_status().is_err() {
                                        client = None;
                                    }
                                    waiting = Some(Instant::now());
                                }
                                if previous.is_empty() {
                                    "连接中…".into()
                                } else {
                                    previous.clone()
                                }
                            }
                        }
                        Err(error) => {
                            client = None;
                            format!("服务断开：{error}；基础监控继续运行。")
                        }
                    }
                } else {
                    "连接中…".into()
                }
            }
            Err(error) => {
                client = None;
                format!("无法读取服务状态：{error}")
            }
        };
        if text != previous {
            let _ = updates.send(Update {
                text: text.clone(),
                operation: "state",
                error: None,
                tcp: None,
            });
            previous = text;
        }
    }
    // Dropping the real pipe releases this application's request, including normal window closure.
    drop(client);
}

fn capture_text(snapshot: &ProcessSnapshot) -> String {
    let state = match snapshot.state {
        CaptureState::Idle => "空闲",
        CaptureState::Starting => "采样准备中（尚无有效区间）",
        CaptureState::Available => "可用",
        CaptureState::Interrupted => "采样中断（速率不可用）",
        CaptureState::Failed => "采集失败（速率不可用）",
    };
    format!(
        "TCP {state}；会话 {}，快照 {}。UDP 尚不支持。{}",
        snapshot.session_id,
        snapshot.sequence,
        snapshot
            .error
            .as_ref()
            .map_or_else(String::new, |error| format!(
                " {}: {} (Windows {:?})",
                error.operation, error.message, error.windows_error
            ))
    )
}

fn traffic_text(snapshot: &ProcessSnapshot) -> String {
    if snapshot.state != CaptureState::Available {
        return capture_text(snapshot);
    }
    let mut text = format!(
        "采样时间（Unix ms）：{}；实际区间：{:.3} 秒\r\n进程 / PID / 创建时间       上传 B/s       下载 B/s\r\n",
        snapshot.sampled_at_unix_ms,
        std::time::Duration::from_nanos(snapshot.interval_ns).as_secs_f64()
    );
    for row in &snapshot.processes {
        let _ = write!(
            text,
            "{} / {} / {:?}     {:.0}     {:.0}\r\n",
            row.identity.name,
            row.identity.pid,
            row.identity.started_at_100ns,
            row.upload_bytes_per_second(snapshot.interval_ns)
                .unwrap_or_default(),
            row.download_bytes_per_second(snapshot.interval_ns)
                .unwrap_or_default()
        );
    }
    if snapshot.processes.is_empty() {
        text.push_str("本区间未观察到 TCP 数据。\r\n");
    }
    text.push_str("统计 ETW TCP Send/Recv 的 size；不叠加重传/Copy 事件；不含 UDP。服务只保留当前区间。具体字节口径以受控实测为准。");
    text
}

#[allow(
    clippy::too_many_lines,
    reason = "native control creation and dispatch kept together"
)]
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: WM_NCCREATE supplies our boxed Panel; subsequent messages retrieve it until NCDESTROY.
    unsafe {
        if message == WM_NCCREATE {
            let creation = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Panel;
        if pointer.is_null() {
            return DefWindowProcW(hwnd, message, wp, lp);
        }
        let panel = &*pointer;
        match message {
            WM_CREATE => {
                let location = ServiceLocation::resolve().map_or_else(|error| error.to_string(), |value| format!("服务程序：{}\r\n机器日志：{}\\logs\r\n此服务仅为进程监控使用；Lite 基础功能不依赖它。", value.executable.display(), value.diagnostics.display()));
                let controls = [
                    ("STATIC", "连接中…", STATUS, 20, 20, 700, 60),
                    ("STATIC", location.as_str(), 1401, 20, 90, 700, 90),
                    ("BUTTON", "安装（管理员）", 1402, 20, 200, 150, 32),
                    ("BUTTON", "启动服务", 1403, 180, 200, 120, 32),
                    ("BUTTON", "停止服务", 1404, 310, 200, 120, 32),
                    ("BUTTON", "卸载（管理员）", 1405, 440, 200, 130, 32),
                    ("BUTTON", "更新（管理员）", 2300, 580, 200, 140, 32),
                    ("BUTTON", "请求采集", 1406, 20, 250, 150, 32),
                    ("BUTTON", "释放采集请求", 1407, 180, 250, 150, 32),
                    ("BUTTON", "打开服务日志", 1408, 340, 250, 150, 32),
                    ("BUTTON", "刷新 / 连接", 1409, 500, 250, 150, 32),
                ];
                for (class, title, id, x, y, width, height) in controls {
                    let class = wide(class);
                    let title = wide(title);
                    if CreateWindowExW(
                        WINDOW_EX_STYLE::default(),
                        PCWSTR(class.as_ptr()),
                        PCWSTR(title.as_ptr()),
                        WS_CHILD | WS_VISIBLE,
                        x,
                        y,
                        width,
                        height,
                        Some(hwnd),
                        Some(HMENU(id as *mut _)),
                        None,
                        None,
                    )
                    .is_err()
                    {
                        return LRESULT(-1);
                    }
                }
                if CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("EDIT"),
                    w!("TCP 采集未启用。"),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_VSCROLL
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32,
                        ),
                    20,
                    300,
                    700,
                    260,
                    Some(hwnd),
                    Some(HMENU(2100_usize as *mut _)),
                    None,
                    None,
                )
                .is_err()
                {
                    return LRESULT(-1);
                }
                SetTimer(Some(hwnd), TIMER, 200, None);
                return LRESULT(0);
            }
            WM_TIMER => {
                for update in panel.updates.try_iter() {
                    let text = wide(&update.text);
                    if let Ok(label) = GetDlgItem(Some(hwnd), 1400) {
                        let _ = SetWindowTextW(label, PCWSTR(text.as_ptr()));
                    }
                    let traffic = wide(&update.tcp.as_ref().map_or_else(
                        || "TCP 数据不可用；等待启用和有效采样。".into(),
                        traffic_text,
                    ));
                    if let Ok(label) = GetDlgItem(Some(hwnd), 2100) {
                        let _ = SetWindowTextW(label, PCWSTR(traffic.as_ptr()));
                    }
                    if update.operation == "tcp_sample" {
                        continue;
                    }
                    let _ = panel.log.borrow_mut().record(Event {
                        level: if update.error.is_some() {
                            Level::Error
                        } else {
                            Level::Info
                        },
                        module: "service",
                        operation: update.operation,
                        result: if update.error.is_some() {
                            "failed"
                        } else {
                            "observed"
                        },
                        windows_error: update.error,
                        details: &update.text,
                    });
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                let command = match wp.0 & 0xffff {
                    1408 => {
                        if let Ok(location) = ServiceLocation::resolve() {
                            let path = wide(&location.diagnostics.join("logs").to_string_lossy());
                            ShellExecuteW(
                                Some(hwnd),
                                w!("open"),
                                PCWSTR(path.as_ptr()),
                                None,
                                None,
                                SW_SHOWNORMAL,
                            );
                        }
                        None
                    }
                    id => control_command(id),
                };
                if let Some(command) = command {
                    let _ = panel.commands.send(command);
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = panel.commands.send(Command::Quit);
                let _ = KillTimer(Some(hwnd), TIMER);
                if panel.owned_by_window.get() {
                    drop(Box::from_raw(pointer));
                }
            }
            _ => {}
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use traffic_monitor_rs::service::PipeServer;

    fn wait_for(
        server: &mut PipeServer,
        updates: &Receiver<Update>,
        expected_requests: Option<u32>,
        matches: impl Fn(&Update) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            server.poll().unwrap();
            if let Some(expected) = expected_requests {
                assert_eq!(server.status().requests, expected);
            }
            while let Ok(update) = updates.try_recv() {
                if matches(&update) {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("worker did not produce the expected service state");
    }

    #[test]
    fn refresh_preserves_real_collection_lease_and_retries_after_failure() {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-panel-refresh-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let (commands, requests) = mpsc::channel();
        let (updates, responses) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            worker_with_service(
                &requests,
                &updates,
                &name,
                || {
                    Ok(ServiceState::Running {
                        pid: std::process::id(),
                    })
                },
                |_| Err(std::io::Error::from_raw_os_error(1223)),
            );
        });
        commands.send(control_command(1406).unwrap()).unwrap();
        wait_for(&mut server, &responses, None, |update| {
            update.text.contains("应用请求数 1")
        });
        for _ in responses.try_iter() {}
        commands.send(control_command(1409).unwrap()).unwrap();
        wait_for(&mut server, &responses, Some(1), |update| {
            update.text.contains("应用请求数 1")
        });
        commands.send(control_command(1402).unwrap()).unwrap();
        wait_for(&mut server, &responses, None, |update| {
            update.operation == "manage_failed" && update.error == Some(1223)
        });
        commands.send(control_command(1409).unwrap()).unwrap();
        wait_for(&mut server, &responses, None, |update| {
            update.operation == "state" && update.text.contains("应用请求数 1")
        });
        assert_eq!(server.status().requests, 1);
        commands.send(control_command(1407).unwrap()).unwrap();
        wait_for(&mut server, &responses, None, |update| {
            update.text.contains("空闲")
        });
        assert_eq!(server.status().requests, 0);
        commands.send(Command::Quit).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn tcp_snapshot_arrives_over_real_pipe_and_pending_ipc_does_not_delay_close() {
        use traffic_monitor_rs::process_monitor::{
            Direction, ProcessIdentity, TcpSampler, TcpTraffic,
        };
        let name = format!(r"\\.\pipe\TrafficMonitor-panel-tcp-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let mut sampler = TcpSampler::new(678);
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(12),
                name: "controlled.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 8192,
        });
        let mut expected = sampler.sample(Duration::from_secs(2), 5678);
        expected.selection = traffic_monitor_rs::monitor::NetworkSelection::Automatic;
        let (commands, requests) = mpsc::channel();
        let (updates, responses) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            worker_with_service(
                &requests,
                &updates,
                &name,
                || {
                    Ok(ServiceState::Running {
                        pid: std::process::id(),
                    })
                },
                |_| Ok(()),
            );
        });
        commands.send(Command::Request(true)).unwrap();
        wait_for(&mut server, &responses, None, |update| {
            update.text.contains("应用请求数 1")
        });
        server.publish_snapshot(expected.clone());
        wait_for(&mut server, &responses, None, |update| {
            update.tcp.as_ref() == Some(&expected) && update.text.contains("会话 678")
        });
        // The server now deliberately stops polling: input must not wait for a pipe response.
        std::thread::sleep(Duration::from_millis(500));
        let started = Instant::now();
        commands.send(Command::Quit).unwrap();
        worker.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
        server.poll().unwrap();
        assert_eq!(server.status().requests, 0);
    }
}
