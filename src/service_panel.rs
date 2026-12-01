//! Native controls consume the desktop-owned process monitor.
#![allow(
    unsafe_code,
    reason = "native window callbacks and owned child controls"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::cell::Cell;
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::{
    localization as l10n,
    process_details::format_process_start,
    process_monitor::{CaptureState, ProcessMonitorHandle, ProcessSnapshot},
    service::{ServiceAction, ServiceLocation},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CREATESTRUCTW,
                CW_USEDEFAULT, DefWindowProcW, DestroyWindow, ES_AUTOVSCROLL, ES_MULTILINE,
                ES_READONLY, FindWindowW, GWLP_USERDATA, GetDlgItem, GetWindowLongPtrW, HMENU,
                IDC_ARROW, KillTimer, LoadCursorW, PostMessageW, RegisterClassW, SW_RESTORE,
                SW_SHOWNORMAL, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
                SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
                WM_CREATE, WM_NCCREATE, WM_NCDESTROY, WM_TIMER, WNDCLASSW, WS_CHILD,
                WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN: u16 = 40300;
const TIMER: usize = 1400;
const STATUS: usize = 1400;
struct Panel {
    owned_by_window: Cell<bool>,
    owner: HWND,
    monitor: ProcessMonitorHandle,
    revision: Cell<u64>,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub fn show(owner: HWND, monitor: ProcessMonitorHandle) -> windows::core::Result<()> {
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
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            ..Default::default()
        };
        let _ = RegisterClassW(&raw const class);
        let state = Box::new(Panel {
            owned_by_window: Cell::new(false),
            owner,
            monitor,
            revision: Cell::new(u64::MAX),
        });
        let pointer = &raw const *state;
        let result = create_window(
            WINDOW_EX_STYLE::default(),
            w!("TrafficMonitorRs.Service.v1"),
            PCWSTR(wide(l10n::text("可选进程采集服务")).as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            760,
            740,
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
pub(crate) fn traffic_text(snapshot: Option<&ProcessSnapshot>, status: &str) -> String {
    snapshot.map_or_else(|| status.to_owned(), interval_traffic_text)
}
pub(crate) fn refresh_text(
    view: &traffic_monitor_rs::process_monitor::ProcessMonitorView,
) -> String {
    let settings = &view.refresh;
    let desired = settings.settings.as_ref().map_or_else(
        || "?".to_owned(),
        |settings| {
            use traffic_monitor_rs::process_refresh::RefreshOrigin;
            let origin = l10n::text(match settings.origin {
                RefreshOrigin::Default => "未选择，默认",
                RefreshOrigin::Native => "新版明确选择",
                RefreshOrigin::Imported => "已导入的原值",
                RefreshOrigin::Existing => "已有值",
            });
            format!("{} ms ({origin})", settings.refresh_ms)
        },
    );
    let effective = settings.effective_ms.map_or_else(
        || l10n::text("待采集请求及服务确认；基础监控继续运行").to_owned(),
        |ms| format!("{ms} ms"),
    );
    let mut text = l10n::format(
        "进程数据刷新：配置 {0}；当前生效 {1}。多个请求采用最快周期。",
        &[&desired, &effective],
    );
    if let Some(error) = &settings.error {
        text.push_str("\r\n");
        text.push_str(error);
    }
    if settings.lost_intervals > 0 {
        text.push_str(&l10n::format(
            "\r\n交付丢失 {0} 个区间；累计仅包含已接纳数据。",
            &[&settings.lost_intervals.to_string()],
        ));
    }
    text
}
fn interval_traffic_text(snapshot: &ProcessSnapshot) -> String {
    let tcp = snapshot.capture_source.as_ref().is_some_and(|source| {
        source.mode == traffic_monitor_rs::process_monitor::CaptureMode::TcpEStats
    });
    let source = snapshot
        .capture_source
        .as_ref()
        .map_or_else(String::new, |source| {
            format!("{}\r\n", source.description())
        });
    if snapshot.state != CaptureState::Available {
        let state = l10n::text(match snapshot.state {
            CaptureState::Idle => "采集空闲",
            CaptureState::Starting => "采样准备中",
            CaptureState::Available => "可用",
            CaptureState::Interrupted => "采样中断；速率不可用",
            CaptureState::Failed => "采集失败；速率不可用",
        });
        return format!("{source}{state}");
    }
    let mut text = source;
    text.push_str(&l10n::format(
        "采样时间（Unix ms）：{0}；实际区间：{1} 秒\r\n进程 / PID / 创建时间       上传 B/s       下载 B/s\r\n",
        &[
            &snapshot.sampled_at_unix_ms.to_string(),
            &format!(
                "{:.3}",
                std::time::Duration::from_nanos(snapshot.interval_ns).as_secs_f64()
            ),
        ],
    ));
    for row in &snapshot.processes {
        use std::fmt::Write as _;
        let _ = write!(
            text,
            "{} / {} / {}     {:.0}     {:.0}\r\n",
            row.identity.name,
            row.identity.pid,
            format_process_start(row.identity.started_at_100ns),
            row.upload_bytes_per_second(snapshot.interval_ns)
                .unwrap_or_default(),
            row.download_bytes_per_second(snapshot.interval_ns)
                .unwrap_or_default()
        );
    }
    if snapshot.processes.is_empty() {
        text.push_str(l10n::text(if tcp {
            "本区间未观察到传统 TCP/UDP 计数增量。\r\n"
        } else {
            "本区间未观察到 TCP/UDP 数据。\r\n"
        }));
    }
    if !tcp {
        text.push_str(l10n::text("统计 ETW TCP/UDP Send/Recv 的 size（IPv4/IPv6）；不叠加重传/Copy 事件。服务仅保留有界待交付区间。具体字节口径以受控实测为准。"));
    }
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
                let location = ServiceLocation::resolve().map_or_else(|error| error.to_string(), |value| l10n::format("服务程序：{0}\r\n机器日志：{1}\\logs\r\n此服务仅为进程监控使用；Lite 基础功能不依赖它。", &[&value.executable.display().to_string(), &value.diagnostics.display().to_string()]));
                let controls = [
                    ("STATIC", l10n::text("连接中…"), STATUS, 20, 20, 700, 60),
                    ("STATIC", location.as_str(), 1401, 20, 90, 700, 90),
                    (
                        "BUTTON",
                        l10n::text("安装（管理员）"),
                        1402,
                        20,
                        200,
                        150,
                        32,
                    ),
                    ("BUTTON", l10n::text("启动服务"), 1403, 180, 200, 120, 32),
                    ("BUTTON", l10n::text("停止服务"), 1404, 310, 200, 120, 32),
                    (
                        "BUTTON",
                        l10n::text("卸载（管理员）"),
                        1405,
                        440,
                        200,
                        130,
                        32,
                    ),
                    (
                        "BUTTON",
                        l10n::text("更新（管理员）"),
                        2300,
                        580,
                        200,
                        140,
                        32,
                    ),
                    ("BUTTON", l10n::text("请求采集"), 1406, 20, 250, 150, 32),
                    (
                        "BUTTON",
                        l10n::text("释放采集请求"),
                        1407,
                        180,
                        250,
                        150,
                        32,
                    ),
                    (
                        "BUTTON",
                        l10n::text("打开服务日志"),
                        1408,
                        340,
                        250,
                        150,
                        32,
                    ),
                    ("BUTTON", l10n::text("刷新 / 连接"), 1409, 500, 250, 150, 32),
                ];
                for (class, title, id, x, y, width, height) in controls {
                    let class = wide(class);
                    let title = wide(title);
                    if create_window(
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
                let Ok(combo) = create_window(
                    WINDOW_EX_STYLE::default(),
                    w!("COMBOBOX"),
                    None,
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                    20,
                    300,
                    200,
                    200,
                    Some(hwnd),
                    Some(HMENU(1410_usize as *mut _)),
                    None,
                    None,
                ) else {
                    return LRESULT(-1);
                };
                let current = panel.monitor.snapshot();
                for (index, period) in traffic_monitor_rs::process_refresh::CHOICES
                    .iter()
                    .enumerate()
                {
                    let text = wide(&format!("{period} ms"));
                    SendMessageW(
                        combo,
                        CB_ADDSTRING,
                        None,
                        Some(LPARAM(text.as_ptr() as isize)),
                    );
                    if current
                        .refresh
                        .settings
                        .as_ref()
                        .is_some_and(|settings| settings.refresh_ms == *period)
                    {
                        SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None);
                    }
                }
                if create_window(
                    WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    PCWSTR(wide(l10n::text("保存进程数据刷新")).as_ptr()),
                    WS_CHILD | WS_VISIBLE,
                    240,
                    300,
                    210,
                    30,
                    Some(hwnd),
                    Some(HMENU(1411_usize as *mut _)),
                    None,
                    None,
                )
                .is_err()
                    || create_window(
                        WINDOW_EX_STYLE::default(),
                        w!("STATIC"),
                        None,
                        WS_CHILD | WS_VISIBLE,
                        20,
                        337,
                        700,
                        60,
                        Some(hwnd),
                        Some(HMENU(1412_usize as *mut _)),
                        None,
                        None,
                    )
                    .is_err()
                {
                    return LRESULT(-1);
                }
                if create_window(
                    WINDOW_EX_STYLE::default(),
                    w!("EDIT"),
                    PCWSTR(wide(l10n::text("TCP/UDP 采集未启用。")).as_ptr()),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_VSCROLL
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32,
                        ),
                    20,
                    405,
                    700,
                    245,
                    Some(hwnd),
                    Some(HMENU(2100_usize as *mut _)),
                    None,
                    None,
                )
                .is_err()
                {
                    return LRESULT(-1);
                }
                if traffic_monitor_rs::native_ui_font::apply(hwnd).is_err() {
                    return LRESULT(-1);
                }
                SetTimer(Some(hwnd), TIMER, 200, None);
                return LRESULT(0);
            }
            WM_TIMER => {
                let update = panel.monitor.snapshot();
                if panel.revision.replace(update.revision) != update.revision {
                    let text = wide(&update.text);
                    if let Ok(label) = GetDlgItem(Some(hwnd), 1400) {
                        let _ = SetWindowTextW(label, PCWSTR(text.as_ptr()));
                    }
                    let traffic = wide(&traffic_text(update.tcp.as_deref(), &update.text));
                    if let Ok(label) = GetDlgItem(Some(hwnd), 1412) {
                        let text = wide(&refresh_text(&update));
                        let _ = SetWindowTextW(label, PCWSTR(text.as_ptr()));
                    }
                    if let Ok(label) = GetDlgItem(Some(hwnd), 2100) {
                        let _ = SetWindowTextW(label, PCWSTR(traffic.as_ptr()));
                    }
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                match wp.0 & 0xffff {
                    1411 => {
                        if let Ok(combo) = GetDlgItem(Some(hwnd), 1410) {
                            let selected = SendMessageW(combo, CB_GETCURSEL, None, None).0;
                            if let Some(period) = usize::try_from(selected).ok().and_then(|index| {
                                traffic_monitor_rs::process_refresh::CHOICES.get(index)
                            }) {
                                let _ = panel.monitor.set_refresh_ms(*period);
                            } else if let Ok(label) = GetDlgItem(Some(hwnd), 1412) {
                                let text = wide(l10n::text(
                                    "请选择100/250/500/1000ms；未更改已保存的数据刷新。",
                                ));
                                let _ = SetWindowTextW(label, PCWSTR(text.as_ptr()));
                            }
                        }
                    }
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
                    }
                    1402 => panel.monitor.manage(ServiceAction::Install),
                    1403 => panel.monitor.manage(ServiceAction::Start),
                    1404 => panel.monitor.manage(ServiceAction::Stop),
                    1405 => panel.monitor.manage(ServiceAction::Uninstall),
                    2300 => panel.monitor.manage(ServiceAction::Update),
                    1406 | 1407 => {
                        let command = if wp.0 & 0xffff == 1406 {
                            crate::login_window::ENABLE_COLLECTION
                        } else {
                            crate::login_window::DISABLE_COLLECTION
                        };
                        let _ = PostMessageW(
                            Some(panel.owner),
                            WM_COMMAND,
                            WPARAM(usize::from(command)),
                            LPARAM(0),
                        );
                    }
                    1409 => panel.monitor.refresh(),
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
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
mod capture_status_tests {
    use super::*;
    #[test]
    fn tcp_fallback_text_does_not_claim_etw_udp_or_retransmission_exclusion() {
        use traffic_monitor_rs::process_monitor::{
            CaptureMode, CaptureSource, TcpCoverage, TcpFamily,
        };
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.state = CaptureState::Available;
        snapshot.interval_ns = 1_000_000_000;
        snapshot.capture_source = Some(CaptureSource {
            mode: CaptureMode::TcpEStats,
            session_name: None,
            session_guid: None,
            owner: None,
            configured_network: false,
            network_schemas: Vec::new(),
            heartbeat_verified: false,
            unavailable: None,
            tcp: Some(TcpCoverage {
                families: vec![TcpFamily::Ipv4, TcpFamily::Ipv6],
                counter_state: CaptureState::Available,
                readable_connections: 1,
                baseline_connections: 0,
                unreadable_connections: 0,
                discarded_baselines: 0,
                counter_error: None,
                etw_error: None,
                udp: None,
                fallback_reason: None,
            }),
        });
        let text = traffic_text(Some(&snapshot), "status");
        assert!(text.contains("UDP 不支持") && text.contains("含重传"));
        assert!(!text.contains("统计 ETW TCP/UDP"));
        assert!(!text.contains("不叠加重传"));
    }
    #[test]
    fn scrollable_traffic_text_keeps_foreign_capability_reason_readable_without_rates() {
        use traffic_monitor_rs::process_monitor::{AttachmentReason, CaptureMode, CaptureSource};
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.state = CaptureState::Interrupted;
        snapshot.capture_source = Some(CaptureSource {
            mode: CaptureMode::AttachedReadOnly,
            session_name: Some("controlled foreign".into()),
            session_guid: Some("fixture".into()),
            owner: None,
            configured_network: true,
            network_schemas: Vec::new(),
            heartbeat_verified: false,
            unavailable: Some(AttachmentReason::HeartbeatUnverified),
            tcp: None,
        });
        let text = traffic_text(Some(&snapshot), "status");
        assert!(text.contains("只读附加"));
        assert!(text.contains("未验证同路径心跳"));
        assert!(text.contains("占用者未知"));
        assert!(!text.contains("0 B/s"));
        let status = snapshot.capture_source.as_ref().unwrap().description();
        let unavailable = traffic_text(None, &status);
        assert_eq!(
            unavailable, status,
            "unavailable source information survives when the controller withholds raw rates"
        );
    }
}
