//! Desktop-owned process-monitor lease and asynchronous service communication.
use super::{CaptureState, ProcessSnapshot};
use crate::monitor::NetworkSelection;
use crate::service::{self, CollectionState, PIPE_NAME, PipeClient, ServiceAction, ServiceState};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};

enum Command {
    Manage(ServiceAction),
    Request(bool),
    Refresh,
    SelectNetwork(NetworkSelection),
    Quit(CollectionStopReason),
}

/// Terminal desktop lifecycle events are distinct from a capture-service failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionStopReason {
    UserExit,
    SessionEnding,
}
struct Update {
    text: String,
    operation: &'static str,
    error: Option<i32>,
    tcp: Option<ProcessSnapshot>,
}

#[derive(Clone)]
pub struct ProcessMonitorView {
    pub revision: u64,
    pub text: String,
    pub operation: &'static str,
    pub windows_error: Option<i32>,
    pub tcp: Option<Arc<ProcessSnapshot>>,
    pub requested: bool,
}
#[derive(Clone)]
pub struct ProcessMonitorHandle {
    commands: Sender<Command>,
    view: Arc<Mutex<Arc<ProcessMonitorView>>>,
    stopped: Arc<AtomicBool>,
}
impl ProcessMonitorHandle {
    #[must_use]
    pub fn snapshot(&self) -> Arc<ProcessMonitorView> {
        Arc::clone(
            &self
                .view
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
    pub fn request_collection(&self, enabled: bool) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::Request(enabled));
    }
    pub fn refresh(&self) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::Refresh);
    }
    pub fn select_network(&self, selection: NetworkSelection) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::SelectNetwork(selection));
    }
    pub fn manage(&self, action: ServiceAction) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::Manage(action));
    }
    /// Permanently releases this desktop's collection request; later requests cannot resume it.
    pub fn shutdown(&self, reason: CollectionStopReason) {
        if !self.stopped.swap(true, Ordering::AcqRel) {
            let _ = self.commands.send(Command::Quit(reason));
        }
    }
}
pub struct ProcessMonitorController {
    handle: ProcessMonitorHandle,
    events: Receiver<ProcessMonitorView>,
}
impl ProcessMonitorController {
    #[must_use]
    pub fn start() -> Self {
        Self::spawn(
            PIPE_NAME.to_owned(),
            service::query,
            service::request_elevation,
            service::manage,
        )
    }
    fn spawn(
        pipe: String,
        query: impl Fn() -> std::io::Result<ServiceState> + Send + 'static,
        manage: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
        recover: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
    ) -> Self {
        let (commands, requests) = mpsc::channel();
        let (events, receiver) = mpsc::channel();
        let view = Arc::new(Mutex::new(Arc::new(ProcessMonitorView {
            revision: 0,
            text: "进程采集未启用。".into(),
            operation: "initial",
            windows_error: None,
            tcp: None,
            requested: false,
        })));
        let stopped = Arc::new(AtomicBool::new(false));
        let publisher = Publisher {
            view: Arc::clone(&view),
            events,
            stopped: Arc::clone(&stopped),
        };
        std::thread::spawn(move || {
            worker_with_service(&requests, &publisher, &pipe, query, manage, recover);
        });
        Self {
            handle: ProcessMonitorHandle {
                commands,
                view,
                stopped,
            },
            events: receiver,
        }
    }
    #[must_use]
    pub fn handle(&self) -> ProcessMonitorHandle {
        self.handle.clone()
    }
    pub fn events(&self) -> impl Iterator<Item = ProcessMonitorView> + '_ {
        self.events.try_iter()
    }
}
impl Drop for ProcessMonitorController {
    fn drop(&mut self) {
        self.handle.shutdown(CollectionStopReason::UserExit);
    }
}
struct Publisher {
    view: Arc<Mutex<Arc<ProcessMonitorView>>>,
    events: Sender<ProcessMonitorView>,
    stopped: Arc<AtomicBool>,
}
impl Publisher {
    fn send(&self, update: Update) {
        let mut current = self
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next = ProcessMonitorView {
            revision: current.revision.wrapping_add(1),
            text: update.text,
            operation: update.operation,
            windows_error: update.error,
            tcp: update.tcp.map(Arc::new),
            requested: current.requested,
        };
        if next.operation != "tcp_sample" {
            let _ = self.events.send(next.clone());
        }
        *current = Arc::new(next);
    }
    fn requested(&self, requested: bool) {
        let mut current = self
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut next = (**current).clone();
        next.requested = requested;
        next.tcp = None;
        next.revision = next.revision.wrapping_add(1);
        *current = Arc::new(next);
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "single service connection state loop"
)]
fn worker_with_service(
    requests: &Receiver<Command>,
    updates: &Publisher,
    pipe_name: &str,
    query: impl Fn() -> std::io::Result<ServiceState>,
    manage: impl Fn(ServiceAction) -> std::io::Result<()>,
    recover: impl Fn(ServiceAction) -> std::io::Result<()>,
) {
    let mut client = None;
    let mut requested = false;
    let mut waiting = None;
    let mut previous = String::new();
    let mut failed_operation = false;
    let mut awaiting_snapshot = false;
    let mut awaiting_selection = false;
    let mut latest_sequence = None;
    let mut latest_capture_state = None;
    let mut active_requests = 0;
    let origin = Instant::now();
    let mut retry = crate::service::recovery::CaptureRetry::default();
    let mut network_selection = NetworkSelection::Automatic;
    let mut connected_pid = None;
    let mut fresh_at = Instant::now();
    let mut retired_sessions = std::collections::VecDeque::new();
    loop {
        match requests.recv_timeout(Duration::from_millis(200)) {
            Ok(Command::Quit(reason)) => {
                updates.requested(false);
                updates.send(Update {
                    text: match reason {
                        CollectionStopReason::UserExit => "应用主动退出，已释放采集请求。",
                        CollectionStopReason::SessionEnding => "用户会话结束，已释放采集请求。",
                    }
                    .into(),
                    operation: match reason {
                        CollectionStopReason::UserExit => "user_exit",
                        CollectionStopReason::SessionEnding => "session_ending",
                    },
                    error: None,
                    tcp: None,
                });
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Command::Request(value)) => {
                failed_operation = false;
                previous.clear();
                requested = value;
                updates.requested(value);
                waiting = None;
                client = None;
                awaiting_snapshot = false;
                latest_sequence = None;
                latest_capture_state = None;
                retry = crate::service::recovery::CaptureRetry::default();
                fresh_at = Instant::now();
            }
            Ok(Command::SelectNetwork(selection)) => {
                if selection != network_selection {
                    network_selection = selection;
                    client = None;
                    waiting = None;
                    awaiting_snapshot = false;
                    latest_capture_state = None;
                    latest_sequence = None;
                    updates.requested(requested);
                    previous.clear();
                    fresh_at = Instant::now();
                }
            }
            Ok(Command::Refresh) => {
                failed_operation = false;
                previous.clear();
                latest_capture_state = None;
            }
            Ok(Command::Manage(action)) => {
                failed_operation = false;
                previous.clear();
                client = None;
                waiting = None;
                latest_sequence = None;
                latest_capture_state = None;
                if matches!(action, ServiceAction::Stop | ServiceAction::Uninstall) {
                    requested = false;
                    updates.requested(false);
                }
                updates.send(Update {
                    text: "正在处理服务操作…基础监控继续运行。".into(),
                    operation: "manage",
                    error: None,
                    tcp: None,
                });
                let result = manage(action);
                match result {
                    Ok(()) => {
                        updates.send(Update {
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
                        updates.send(Update {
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
        if updates.stopped.load(Ordering::Acquire) {
            continue;
        }
        let text = match state {
            Ok(ServiceState::Missing) => {
                client = None;
                "未安装。基础监控可正常使用；安装需管理员授权。".into()
            }
            Ok(ServiceState::Stopped) => {
                client = None;
                if requested && retry.due(origin.elapsed()) {
                    let attempt = retry.attempt();
                    let result = recover(ServiceAction::Start);
                    let delay = retry.failed(origin.elapsed());
                    updates.send(Update {
                        text: format!("服务进程退出；自动启动尝试 {attempt}：{result:?}；下次检查 {} 秒。基础监控继续运行。", delay.as_secs()),
                        operation: "service_exited", error: result.err().and_then(|error| error.raw_os_error()), tcp: None,
                    });
                    previous.clear();
                }
                "服务已停止；进程数据不可用。".into()
            }
            Ok(ServiceState::Starting) => "服务启动中…".into(),
            Ok(ServiceState::Stopping) => "服务停止中…".into(),
            Ok(ServiceState::Other(value)) => format!("服务状态：{value}"),
            Ok(ServiceState::Running { pid }) => {
                if connected_pid.is_some_and(|previous_pid| previous_pid != pid) {
                    client = None;
                    waiting = None;
                    awaiting_snapshot = false;
                    latest_capture_state = None;
                    updates.send(Update {
                        text: "服务进程已更换，正在重新建立采集会话。".into(),
                        operation: "service_restarted",
                        error: None,
                        tcp: None,
                    });
                }
                connected_pid = Some(pid);
                if client.is_none() {
                    if !retry.due(origin.elapsed()) {
                        continue;
                    }
                    match PipeClient::connect(pipe_name, pid) {
                        Ok(mut value) => {
                            if value.select_network(network_selection).is_ok() {
                                client = Some(value);
                                awaiting_selection = true;
                                awaiting_snapshot = false;
                                waiting = Some(Instant::now());
                                fresh_at = Instant::now();
                            } else {
                                retry.failed(origin.elapsed());
                            }
                        }
                        Err(error) => {
                            let delay = retry.failed(origin.elapsed());
                            let text = format!(
                                "服务运行中，通信断开：{error}；{} 秒后重试。",
                                delay.as_secs()
                            );
                            if text != previous {
                                updates.send(Update {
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
                                let old_session =
                                    latest_sequence.as_ref().map(|(session, _, _)| *session);
                                let valid = (snapshot.session_id != 0 || !requested)
                                    && !retired_sessions.contains(&snapshot.session_id)
                                    && latest_sequence.as_ref().is_none_or(
                                        |(session, seq, capture)| {
                                            *session != snapshot.session_id
                                                || snapshot.sequence > *seq
                                                || (snapshot.sequence == *seq
                                                    && snapshot.state != *capture)
                                        },
                                    );
                                if valid {
                                    if let Some(old) =
                                        old_session.filter(|old| *old != snapshot.session_id)
                                    {
                                        retired_sessions.push_back(old);
                                        if retired_sessions.len() > 16 {
                                            retired_sessions.pop_front();
                                        }
                                    }
                                    fresh_at = Instant::now();
                                    if snapshot.state == CaptureState::Available {
                                        retry.healthy(origin.elapsed());
                                    }
                                    previous = format!(
                                        "服务可用（应用请求数 {active_requests}）。{}",
                                        capture_text(&snapshot)
                                    );
                                    updates.send(Update {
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
                                        tcp: (snapshot.state == CaptureState::Available)
                                            .then_some(snapshot),
                                    });
                                    latest_sequence = Some(sequence);
                                    latest_capture_state = Some(state);
                                } else if requested
                                    && fresh_at.elapsed() >= Duration::from_secs(5)
                                    && matches!(snapshot.state, CaptureState::Available)
                                {
                                    updates.send(Update {
                                        text: "快照进度停滞；进程数据不可用，正在重新连接。".into(),
                                        operation: "snapshot_stalled",
                                        error: None,
                                        tcp: None,
                                    });
                                    client = None;
                                    latest_capture_state = None;
                                    retry.failed(origin.elapsed());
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
                                    Err(error) => format!("进程快照连接失败：{error}"),
                                    _ => "进程快照响应超时".into(),
                                };
                                updates.send(Update {
                                    text,
                                    operation: "snapshot_failed",
                                    error: Some(1460),
                                    tcp: None,
                                });
                                client = None;
                                retry.failed(origin.elapsed());
                                previous.clear();
                                latest_capture_state = None;
                                continue;
                            }
                        }
                    }
                    match value.receive() {
                        Ok(Some(status)) => {
                            if awaiting_selection {
                                awaiting_selection = false;
                                if value.request_collection(requested).is_err() {
                                    client = None;
                                    retry.failed(origin.elapsed());
                                }
                                waiting = Some(Instant::now());
                                continue;
                            }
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
                                    "服务可用：{}（应用请求数 {}）。进程网络采集准备中。",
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
                                retry.failed(origin.elapsed());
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
                            retry.failed(origin.elapsed());
                            latest_capture_state = None;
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
            updates.send(Update {
                text: text.clone(),
                operation: "state",
                error: None,
                tcp: None,
            });
            previous = text;
        }
    }
    // Only desktop-owner shutdown releases this application's request.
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
    let error = snapshot.error.as_ref().map_or_else(String::new, |error| {
        let code = error
            .windows_error
            .map_or_else(String::new, |code| format!(" (Windows {code})"));
        format!(" {}: {}{code}", error.operation, error.message)
    });
    format!(
        "进程网络 {state}；会话 {}，快照 {}。{error}",
        snapshot.session_id, snapshot.sequence
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        process_monitor::{Direction, ProcessIdentity, TcpSampler, TcpTraffic},
        service::PipeServer,
    };
    fn wait(
        server: &mut PipeServer,
        handle: &ProcessMonitorHandle,
        condition: impl Fn(&ProcessMonitorView) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            server.poll().unwrap();
            if condition(&handle.snapshot()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!(
            "expected shared controller state, got {}",
            handle.snapshot().text
        );
    }
    #[test]
    fn desktop_lease_survives_view_close_refresh_and_cancelled_management() {
        let name = format!(r"\\.\pipe\TrafficMonitor-controller-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| Err(std::io::Error::from_raw_os_error(1223)),
            |_| panic!("running fixture must not start a real service"),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        let detail_view = handle.clone();
        drop(detail_view);
        handle.refresh();
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        assert_eq!(server.status().requests, 1);
        handle.manage(ServiceAction::Install);
        wait(&mut server, &handle, |view| {
            view.operation == "manage_failed" && view.windows_error == Some(1223)
        });
        handle.refresh();
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        handle.request_collection(false);
        wait(&mut server, &handle, |view| view.text.contains("空闲"));
        assert_eq!(server.status().requests, 0);
    }
    #[test]
    fn shared_snapshot_and_desktop_shutdown_remain_responsive_with_pending_pipe() {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-controller-tcp-{}",
            std::process::id()
        );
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
        expected.selection = NetworkSelection::Automatic;
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| Ok(()),
            |_| panic!("running fixture must not start a real service"),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        server.publish_snapshot(expected.clone());
        wait(&mut server, &handle, |view| {
            view.tcp.as_deref() == Some(&expected)
        });
        // No server polling now: reading the immutable view and closing consumers never waits for IPC.
        let started = Instant::now();
        for _ in 0..10_000 {
            let _ = handle.snapshot();
        }
        drop(controller);
        assert!(started.elapsed() < Duration::from_secs(1));
        let deadline = Instant::now() + Duration::from_secs(2);
        while server.status().requests != 0 && Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(server.status().requests, 0);
    }

    #[test]
    fn disconnect_clears_rates_and_reconnection_never_replays_a_consumed_interval() {
        let name = format!(r"\\.\pipe\TrafficMonitor-reconnect-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn(
            name.clone(),
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("automatic recovery must not elevate"),
            |_| Ok(()),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        let mut sampler = TcpSampler::new(900);
        let first = sampler.sample(Duration::from_secs(1), 1000);
        server.publish_snapshot(first);
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 1)
        });
        drop(server);
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline && handle.snapshot().tcp.is_some() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            handle.snapshot().tcp.is_none(),
            "disconnected rates must disappear"
        );
        let mut server = PipeServer::bind(&name).unwrap();
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(2), 2000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 2)
        });
        handle.refresh();
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            handle.snapshot().tcp.is_none(),
            "refresh cannot republish an already consumed interval"
        );
        server.publish_snapshot(sampler.sample(Duration::from_secs(3), 3000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 3)
        });
        assert_eq!(
            controller
                .events()
                .filter(|view| view
                    .tcp
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.session_id == 900 && snapshot.sequence == 1))
                .count(),
            1
        );
        handle.shutdown(CollectionStopReason::SessionEnding);
        handle.request_collection(true);
        handle.refresh();
        wait(&mut server, &handle, |view| {
            view.operation == "session_ending" && !view.requested
        });
        let deadline = Instant::now() + Duration::from_secs(2);
        while server.status().requests != 0 && Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(server.status().requests, 0);
    }

    #[test]
    fn stopped_service_recovery_uses_the_noninteractive_start_boundary() {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-recovery-start-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let running = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&running);
        let started = Arc::clone(&running);
        let controller = ProcessMonitorController::spawn(
            name,
            move || {
                Ok(if observed.load(Ordering::Acquire) {
                    ServiceState::Running {
                        pid: std::process::id(),
                    }
                } else {
                    ServiceState::Stopped
                })
            },
            |_| panic!("automatic recovery must not invoke elevation"),
            move |action| {
                assert_eq!(action, ServiceAction::Start);
                started.store(true, Ordering::Release);
                Ok(())
            },
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        assert!(running.load(Ordering::Acquire));
        assert!(
            controller
                .events()
                .any(|view| view.operation == "service_exited")
        );
    }
}
