//! Native history browser. Queries never run on the monitor's sampling thread.
#![allow(unsafe_code, reason = "audited UI-thread-owned common controls")]
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    path::PathBuf,
    sync::{Arc, mpsc},
    thread,
};
use traffic_monitor_rs::native_ui_dpi::{create_window, logical, pixels};
use traffic_monitor_rs::{
    history::{DailyTraffic, LocalDate},
    history_browser::{
        BrowserQuery, BrowserResult, BrowserSettings, Grouping, HistoryBrowser, SortColumn, Unit,
    },
    localization as l10n,
    monitor::HistorySnapshot,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, SYSTEMTIME, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        UI::{
            Controls::{
                ICC_DATE_CLASSES, ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
                LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVIF_TEXT, LVITEMW, LVM_DELETEALLITEMS,
                LVM_INSERTCOLUMNW, LVM_INSERTITEMW, LVM_SETCOLUMNWIDTH,
                LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMTEXTW, LVN_COLUMNCLICK,
                LVS_EX_DOUBLEBUFFER, LVS_REPORT, LVS_SINGLESEL, MCM_GETCURSEL,
                MCM_SETFIRSTDAYOFWEEK, MCN_SELCHANGE, MCN_SELECT, MCS_NOTODAYCIRCLE, NMHDR,
                NMLISTVIEW,
            },
            WindowsAndMessaging::{
                CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST,
                CREATESTRUCTW, CW_USEDEFAULT, DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL,
                ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GWLP_USERDATA, GetClientRect,
                GetDlgItem, GetWindowLongPtrW, GetWindowTextW, HMENU, IDC_ARROW, IsDialogMessageW,
                IsWindow, LoadCursorW, MINMAXINFO, MSG, MoveWindow, RegisterClassW, SW_HIDE,
                SW_RESTORE, SW_SHOW, SendMessageW, SetForegroundWindow, SetTimer,
                SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
                WM_CLOSE, WM_COMMAND, WM_GETMINMAXINFO, WM_NCCREATE, WM_NCDESTROY, WM_NOTIFY,
                WM_SETREDRAW, WM_SIZE, WM_TIMER, WNDCLASSW, WS_BORDER, WS_CHILD,
                WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, PWSTR, w},
};

pub const OPEN_HISTORY: u16 = 40500;
const LIST: u16 = 1600;
const STATUS: u16 = 1601;
const VIEW: u16 = 1900;
const GROUP: u16 = 1901;
const UNIT: u16 = 1902;
const START: u16 = 1903;
const END: u16 = 1904;
const CALENDAR: u16 = 1905;
const SUMMARY: u16 = 1906;
const PAGE: u16 = 1907;
const WEEK_START: u16 = 1908;
const SELECTED: u16 = 1909;
const APPLY: u16 = 40800;
const ALL: u16 = 40801;
const PREVIOUS: u16 = 40802;
const NEXT: u16 = 40803;
const PAGE_SIZE: usize = 366;
const QUERY_TIMER: usize = 31;

struct Request {
    generation: u64,
    rows: Arc<Vec<DailyTraffic>>,
    query: BrowserQuery,
    calendar: bool,
}
struct Reply {
    generation: u64,
    result: Result<BrowserResult, String>,
}
#[derive(Clone)]
pub struct BrowserDiagnostic {
    pub message: String,
    pub windows_error: Option<i32>,
}
struct State {
    hwnd: Cell<HWND>,
    root: Option<PathBuf>,
    settings: RefCell<BrowserSettings>,
    settings_error: RefCell<Option<String>>,
    query_error: RefCell<Option<String>>,
    diagnostics: RefCell<Vec<BrowserDiagnostic>>,
    rows: RefCell<Arc<Vec<DailyTraffic>>>,
    result: RefCell<Option<BrowserResult>>,
    status: RefCell<String>,
    page: Cell<usize>,
    generation: Cell<u64>,
    sender: mpsc::Sender<Request>,
    receiver: mpsc::Receiver<Reply>,
}
pub struct HistoryWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl HistoryWindow {
    #[allow(dead_code, reason = "isolated native tests do not persist preferences")]
    pub fn create(parent: HWND) -> windows::core::Result<Self> {
        Self::create_inner(parent, None)
    }
    pub fn create_with_root(parent: HWND, root: PathBuf) -> windows::core::Result<Self> {
        Self::create_inner(parent, Some(root))
    }
    #[allow(
        clippy::too_many_lines,
        reason = "keep native window and worker ownership construction together"
    )]
    fn create_inner(parent: HWND, root: Option<PathBuf>) -> windows::core::Result<Self> {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: u32::try_from(size_of::<INITCOMMONCONTROLSEX>()).expect("control size"),
            dwICC: ICC_LISTVIEW_CLASSES | ICC_DATE_CLASSES,
        };
        // SAFETY: initialized common-control structure is live for this synchronous call.
        if !unsafe { InitCommonControlsEx(&raw const controls) }.as_bool() {
            return Err(windows::core::Error::from_thread());
        }
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.History.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            // SAFETY: shared system cursor has no owned destruction.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: class callback/name are static; desktop creates one history window per run.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let (sender, requests) = mpsc::channel::<Request>();
        let (replies, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("history-browser".into())
            .spawn(move || {
                while let Ok(mut request) = requests.recv() {
                    while let Ok(newer) = requests.try_recv() {
                        request = newer;
                    }
                    let browser = HistoryBrowser::new((*request.rows).clone());
                    let result = if request.calendar {
                        let (year, month, _) = date_parts(request.query.start);
                        browser
                            .calendar(year, month, request.query.sunday_first)
                            .map(|calendar| calendar.into_result(&request.query))
                    } else {
                        browser.query(&request.query)
                    }
                    .map_err(|error| error.to_string());
                    if replies
                        .send(Reply {
                            generation: request.generation,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| {
                windows::core::Error::new(windows::Win32::Foundation::E_FAIL, error.to_string())
            })?;
        let (settings, error) = root
            .as_ref()
            .map_or(
                (BrowserSettings::default(), None),
                |root| match BrowserSettings::load(root) {
                    Ok(settings) => (settings, None),
                    Err(error) => (
                        BrowserSettings::default(),
                        Some(BrowserDiagnostic {
                            windows_error: error.raw_os_error(),
                            message: l10n::format(
                                "ui.could_not_read_history_view_settings",
                                &[
                                    &root.join("history-view.json").display().to_string(),
                                    &error.to_string(),
                                ],
                            ),
                        }),
                    ),
                },
            );
        let state = Box::new(State {
            hwnd: Cell::new(HWND::default()),
            root,
            settings: RefCell::new(settings),
            diagnostics: RefCell::new(error.iter().cloned().collect()),
            settings_error: RefCell::new(error.map(|error| error.message)),
            query_error: RefCell::new(None),
            rows: RefCell::new(Arc::new(Vec::new())),
            result: RefCell::new(None),
            status: RefCell::new(l10n::text("ui.loading_history").into()),
            page: Cell::new(0),
            generation: Cell::new(0),
            sender,
            receiver,
        });
        // SAFETY: Box retains the state address until after DestroyWindow; NCDESTROY clears userdata.
        let hwnd = unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.trafficmonitor_rust_traffic_history")).as_ptr()),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                960,
                660,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        state.hwnd.set(hwnd);
        let result = Self { hwnd, state };
        result.initialize()?;
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(result)
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one declarative native control construction sequence"
    )]
    fn initialize(&self) -> windows::core::Result<()> {
        let hwnd = self.hwnd;
        child(
            hwnd,
            "STATIC",
            l10n::text(
                "ui.local_dates_valid_samples_belong_to_the_interval_s_ending_day_missing_directions_in_old",
            ),
            1910,
            [16, 10, 900, 24],
            0,
        )?;
        for (id, items, bounds) in [
            (VIEW, vec!["ui.list", "ui.calendar"], [16, 40, 140, 160]),
            (
                GROUP,
                vec![
                    "ui.daily",
                    "ui.weekly",
                    "ui.monthly",
                    "ui.quarterly",
                    "ui.yearly",
                ],
                [166, 40, 125, 200],
            ),
            (
                UNIT,
                vec!["ui.auto", "ui.bytes_b", "KiB", "MiB", "GiB"],
                [301, 40, 125, 180],
            ),
            (
                WEEK_START,
                vec!["ui.sunday_first", "ui.monday_first"],
                [436, 40, 160, 160],
            ),
        ] {
            let control = child(
                hwnd,
                "COMBOBOX",
                "",
                id,
                bounds,
                CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0,
            )?;
            for item in items {
                let item = wide(l10n::text(item)); /* SAFETY: combo copies the live string synchronously. */
                unsafe {
                    SendMessageW(
                        control,
                        CB_ADDSTRING,
                        None,
                        Some(LPARAM(item.as_ptr() as isize)),
                    );
                }
            }
        }
        let settings = self.state.settings.borrow().clone();
        set_combo(hwnd, VIEW, usize::from(settings.calendar));
        set_combo(hwnd, GROUP, settings.grouping as usize);
        set_combo(
            hwnd,
            UNIT,
            Unit::ALL
                .iter()
                .position(|unit| *unit == settings.unit)
                .unwrap_or_default(),
        );
        set_combo(hwnd, WEEK_START, usize::from(!settings.sunday_first));
        child(
            hwnd,
            "STATIC",
            l10n::text("ui.from"),
            1911,
            [16, 83, 40, 24],
            0,
        )?;
        child(
            hwnd,
            "EDIT",
            "0001-01-01",
            START,
            [62, 80, 132, 28],
            WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        )?;
        child(
            hwnd,
            "STATIC",
            l10n::text("ui.to"),
            1912,
            [204, 83, 24, 24],
            0,
        )?;
        child(
            hwnd,
            "EDIT",
            "9999-12-31",
            END,
            [238, 80, 132, 28],
            WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        )?;
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.query_range"),
            APPLY,
            [384, 80, 112, 28],
            0,
        )?;
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.all_dates"),
            ALL,
            [506, 80, 112, 28],
            0,
        )?;
        child(
            hwnd,
            "STATIC",
            l10n::text(
                "ui.click_a_column_to_sort_both_endpoints_are_included_weeks_use_the_selected_first_day_and",
            ),
            1913,
            [16, 116, 900, 22],
            0,
        )?;
        child(
            hwnd,
            "SysMonthCal32",
            "",
            CALENDAR,
            [16, 146, 250, 225],
            MCS_NOTODAYCIRCLE,
        )?;
        child(hwnd, "STATIC", "", SELECTED, [16, 382, 250, 128], 0)?;
        let list = child(
            hwnd,
            "SysListView32",
            "",
            LIST,
            [16, 146, 900, 320],
            WS_BORDER.0 | LVS_REPORT | LVS_SINGLESEL,
        )?;
        // SAFETY: the owned native list handles buffering of its complete changed-row frame.
        unsafe {
            SendMessageW(
                list,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                Some(WPARAM(LVS_EX_DOUBLEBUFFER as usize)),
                Some(LPARAM(
                    isize::try_from(LVS_EX_DOUBLEBUFFER).expect("list flag fits isize"),
                )),
            );
        }
        for (index, (text, width)) in [
            ("ui.local_date", 175),
            ("ui.upload", 210),
            ("ui.download", 210),
            ("ui.total", 235),
        ]
        .iter()
        .enumerate()
        {
            let mut text = wide(l10n::text(text));
            let column = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                cx: *width,
                pszText: PWSTR(text.as_mut_ptr()),
                ..Default::default()
            };
            // SAFETY: list copies column and its initialized text during this message.
            if unsafe {
                SendMessageW(
                    list,
                    LVM_INSERTCOLUMNW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw const column) as isize)),
                )
            }
            .0 == -1
            {
                return Err(windows::core::Error::from_thread());
            }
        }
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.previous_page"),
            PREVIOUS,
            [16, 476, 95, 28],
            0,
        )?;
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.next_page"),
            NEXT,
            [121, 476, 95, 28],
            0,
        )?;
        child(hwnd, "STATIC", "", PAGE, [232, 480, 640, 24], 0)?;
        child(hwnd, "STATIC", "", SUMMARY, [16, 514, 900, 35], 0)?;
        child(
            hwnd,
            "EDIT",
            l10n::text("ui.loading_history"),
            STATUS,
            [16, 552, 900, 52],
            ES_READONLY as u32 | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | WS_VSCROLL.0,
        )?;
        self.state.apply_week_start();
        self.state.layout();
        // SAFETY: timer belongs to the live UI window; no external callback is retained.
        if unsafe { SetTimer(Some(hwnd), QUERY_TIMER, 50, None) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        Ok(())
    }
    #[allow(
        clippy::unnecessary_wraps,
        reason = "retain the existing desktop refresh contract; query failures are asynchronous"
    )]
    pub fn refresh(&self, snapshot: &HistorySnapshot) -> windows::core::Result<()> {
        self.state.status.replace(snapshot.status.clone());
        self.state.render_status();
        if self.state.generation.get() == 0 || self.state.rows.borrow().as_ref() != &snapshot.rows {
            self.state.rows.replace(Arc::new(snapshot.rows.clone()));
            self.state.request();
        }
        self.state.poll();
        Ok(())
    }
    pub fn diagnostics(&self) -> Vec<BrowserDiagnostic> {
        self.state.diagnostics.take()
    }
    pub fn show(&self) {
        /* SAFETY: owned modeless window belongs to this UI thread. */
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        /* SAFETY: HWND/message share their owning UI thread. */
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for HistoryWindow {
    fn drop(&mut self) {
        /* SAFETY: destroys the native window before boxed State is dropped. */
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl State {
    fn request(&self) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        self.query_error.borrow_mut().take();
        let settings = self.settings.borrow().clone();
        let range = if settings.calendar {
            let selected = self.selected_date();
            let (year, month, _) = date_parts(selected);
            Some((
                LocalDate::new(year, month, 1).expect("valid month"),
                selected,
            ))
        } else {
            parse_date(&get_text(self.hwnd.get(), START))
                .zip(parse_date(&get_text(self.hwnd.get(), END)))
        };
        let Some((start, end)) = range else {
            self.query_error.replace(Some(
                l10n::text("ui.enter_a_valid_local_date_in_yyyy_mm_dd_format").into(),
            ));
            self.render_status();
            return;
        };
        if !settings.calendar && start > end {
            self.query_error.replace(Some(
                l10n::text("ui.the_start_date_is_later_than_the_end_date").into(),
            ));
            self.render_status();
            return;
        }
        let query = BrowserQuery {
            start,
            end,
            grouping: settings.grouping,
            sort: settings.sort,
            descending: settings.descending,
            sunday_first: settings.sunday_first,
        };
        if self
            .sender
            .send(Request {
                generation,
                rows: Arc::clone(&self.rows.borrow()),
                query,
                calendar: settings.calendar,
            })
            .is_err()
        {
            self.report(l10n::text("ui.the_history_query_worker_is_unavailable").into());
        } else {
            set_text(
                control(self.hwnd.get(), STATUS),
                l10n::text("ui.querying_history_monitoring_continues"),
            );
        }
    }
    fn poll(&self) {
        while let Ok(reply) = self.receiver.try_recv() {
            if reply.generation != self.generation.get() {
                continue;
            }
            match reply.result {
                Ok(result) => {
                    let last = result.rows.len().saturating_sub(1) / PAGE_SIZE;
                    self.result.replace(Some(result));
                    self.page.set(self.page.get().min(last));
                    self.render();
                    self.render_status();
                }
                Err(error) => self.report(l10n::format("ui.history_query_failed", &[&error])),
            }
        }
    }
    fn selected_date(&self) -> LocalDate {
        let mut time = SYSTEMTIME::default();
        // SAFETY: month calendar writes into the initialized SYSTEMTIME for this synchronous call.
        let valid = unsafe {
            SendMessageW(
                control(self.hwnd.get(), CALENDAR),
                MCM_GETCURSEL,
                None,
                Some(LPARAM((&raw mut time) as isize)),
            )
        }
        .0 != 0;
        if valid {
            LocalDate::new(time.wYear, time.wMonth, time.wDay).unwrap_or_else(LocalDate::now)
        } else {
            LocalDate::now()
        }
    }
    fn command(&self, id: u16, notification: u16) {
        match id {
            APPLY => self.request(),
            ALL => {
                set_text(control(self.hwnd.get(), START), "0001-01-01");
                set_text(control(self.hwnd.get(), END), "9999-12-31");
                self.request();
            }
            PREVIOUS => {
                self.page.set(self.page.get().saturating_sub(1));
                self.render();
            }
            NEXT => {
                let count = self
                    .result
                    .borrow()
                    .as_ref()
                    .map_or(0, |result| result.rows.len());
                if (self.page.get() + 1) * PAGE_SIZE < count {
                    self.page.set(self.page.get() + 1);
                    self.render();
                }
            }
            VIEW | GROUP | UNIT | WEEK_START if u32::from(notification) == CBN_SELCHANGE => {
                {
                    let mut settings = self.settings.borrow_mut();
                    match id {
                        VIEW => settings.calendar = combo(self.hwnd.get(), VIEW) == 1,
                        GROUP => {
                            settings.grouping = match combo(self.hwnd.get(), GROUP) {
                                1 => Grouping::Week,
                                2 => Grouping::Month,
                                3 => Grouping::Quarter,
                                4 => Grouping::Year,
                                _ => Grouping::Day,
                            }
                        }
                        UNIT => {
                            settings.unit = Unit::ALL
                                .get(combo(self.hwnd.get(), UNIT))
                                .copied()
                                .unwrap_or_default();
                        }
                        WEEK_START => {
                            settings.sunday_first = combo(self.hwnd.get(), WEEK_START) == 0;
                        }
                        _ => {}
                    }
                }
                self.save_settings();
                self.apply_week_start();
                self.layout();
                self.request();
            }
            _ => {}
        }
    }
    fn save_settings(&self) {
        if let Some(root) = &self.root {
            match self.settings.borrow().save(root) {
                Ok(()) => {
                    self.settings_error.borrow_mut().take();
                }
                Err(error) => self.report_with_code(
                    l10n::format(
                        "ui.could_not_save_history_view_settings",
                        &[
                            &root.join("history-view.json").display().to_string(),
                            &error.to_string(),
                        ],
                    ),
                    error.raw_os_error(),
                ),
            }
        }
    }
    fn report(&self, message: String) {
        self.report_with_code(message, None);
    }
    fn report_with_code(&self, message: String, windows_error: Option<i32>) {
        self.settings_error.replace(Some(message.clone()));
        self.diagnostics.borrow_mut().push(BrowserDiagnostic {
            message,
            windows_error,
        });
        self.render_status();
    }
    fn render_status(&self) {
        let error = self.settings_error.borrow();
        let mut text = if let Some(error) = error.as_ref() {
            format!("{}\r\n{error}", self.status.borrow())
        } else {
            self.status.borrow().clone()
        };
        if let Some(error) = self.query_error.borrow().as_ref() {
            text.push_str("\r\n");
            text.push_str(error);
        }
        set_text(control(self.hwnd.get(), STATUS), &text);
    }
    fn render(&self) {
        let hwnd = self.hwnd.get();
        let settings = self.settings.borrow().clone();
        let result = self.result.borrow();
        let Some(result) = result.as_ref() else {
            return;
        };
        let list = control(hwnd, LIST);
        // SAFETY: native list copies all initialized item structures and strings during these UI-thread messages.
        unsafe {
            SendMessageW(list, WM_SETREDRAW, Some(WPARAM(0)), None);
            SendMessageW(list, LVM_DELETEALLITEMS, None, None);
            for (index, row) in result
                .rows
                .iter()
                .skip(self.page.get() * PAGE_SIZE)
                .take(PAGE_SIZE)
                .enumerate()
            {
                let cells = [
                    row.label.clone(),
                    if row.traffic.recorded_days == 0 {
                        l10n::text("ui.no_records").into()
                    } else {
                        settings.unit.format(row.traffic.upload_bytes)
                    },
                    if row.traffic.recorded_days == 0 {
                        l10n::text("ui.no_records").into()
                    } else {
                        settings.unit.format(row.traffic.download_bytes)
                    },
                    if row.traffic.recorded_days == 0 {
                        l10n::text("ui.no_records").into()
                    } else {
                        settings.unit.format(Some(row.traffic.total_bytes))
                    },
                ];
                for (column, text) in cells.iter().enumerate() {
                    let mut text = wide(text);
                    let item = LVITEMW {
                        mask: LVIF_TEXT,
                        iItem: i32::try_from(index).expect("bounded page"),
                        iSubItem: i32::try_from(column).expect("four columns"),
                        pszText: PWSTR(text.as_mut_ptr()),
                        ..Default::default()
                    };
                    SendMessageW(
                        list,
                        if column == 0 {
                            LVM_INSERTITEMW
                        } else {
                            LVM_SETITEMTEXTW
                        },
                        Some(WPARAM(index)),
                        Some(LPARAM((&raw const item) as isize)),
                    );
                }
            }
            SendMessageW(list, WM_SETREDRAW, Some(WPARAM(1)), None);
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(list), None, true);
        }
        let pages = result.rows.len().div_ceil(PAGE_SIZE).max(1);
        set_text(
            control(hwnd, PAGE),
            &l10n::format(
                "ui.page_entries_up_to_per_page",
                &[
                    &(self.page.get() + 1).to_string(),
                    &pages.to_string(),
                    &result.rows.len().to_string(),
                    &PAGE_SIZE.to_string(),
                ],
            ),
        );
        set_text(
            control(hwnd, SUMMARY),
            &format!(
                "{}：{}",
                l10n::text(if settings.calendar {
                    "ui.this_month"
                } else {
                    "ui.selected_range"
                }),
                result.summary.text(settings.unit)
            ),
        );
        if settings.calendar {
            self.render_selected(result, settings.unit);
        }
    }
    fn render_selected(&self, result: &BrowserResult, unit: Unit) {
        let selected = self.selected_date().to_string();
        let row = result.rows.iter().find(|row| row.label == selected);
        set_text(
            control(self.hwnd.get(), SELECTED),
            &format!(
                "{selected}\r\n{}",
                row.map_or_else(
                    || l10n::text("ui.no_records").into(),
                    |row| if row.traffic.recorded_days == 0 {
                        l10n::text("ui.no_records").into()
                    } else {
                        l10n::format(
                            "ui.upload_download_total",
                            &[
                                &unit.format(row.traffic.upload_bytes),
                                &unit.format(row.traffic.download_bytes),
                                &unit.format(Some(row.traffic.total_bytes)),
                            ],
                        )
                    }
                )
            ),
        );
    }
    fn apply_week_start(&self) {
        /* SAFETY: month calendar uses documented 0=Monday,6=Sunday. */
        unsafe {
            SendMessageW(
                control(self.hwnd.get(), CALENDAR),
                MCM_SETFIRSTDAYOFWEEK,
                None,
                Some(LPARAM(if self.settings.borrow().sunday_first {
                    6
                } else {
                    0
                })),
            );
        }
    }
    fn layout(&self) {
        let hwnd = self.hwnd.get();
        let mut rect = RECT::default();
        // SAFETY: HWND is either uninitialized during creation or a live UI-owned native window.
        unsafe {
            let _ = GetClientRect(hwnd, &raw mut rect);
        }
        let width = logical(hwnd, rect.right).max(720);
        let height = logical(hwnd, rect.bottom).max(540);
        let calendar = self.settings.borrow().calendar;
        for (id, show) in [
            (CALENDAR, calendar),
            (SELECTED, calendar),
            (GROUP, !calendar),
            (START, !calendar),
            (END, !calendar),
            (APPLY, !calendar),
            (ALL, !calendar),
            (1911, !calendar),
            (1912, !calendar),
        ] {
            /* SAFETY: child visibility does not transfer ownership. */
            unsafe {
                let _ = ShowWindow(control(hwnd, id), if show { SW_SHOW } else { SW_HIDE });
            }
        }
        let mut calendar_bounds = RECT::default();
        // SAFETY: month calendar writes its required native extent into this initialized RECT.
        unsafe {
            SendMessageW(
                control(hwnd, CALENDAR),
                windows::Win32::UI::Controls::MCM_GETMINREQRECT,
                None,
                Some(LPARAM((&raw mut calendar_bounds) as isize)),
            );
        }
        let calendar_width = logical(hwnd, calendar_bounds.right).max(250);
        let calendar_height = logical(hwnd, calendar_bounds.bottom).max(170);
        let selected_top = 154 + calendar_height;
        let left = if calendar { calendar_width + 32 } else { 16 };
        for (id, bounds) in [
            (CALENDAR, [16, 146, calendar_width, calendar_height]),
            (
                SELECTED,
                [
                    16,
                    selected_top,
                    calendar_width,
                    (height - 144 - selected_top).max(24),
                ],
            ),
            (LIST, [left, 146, width - left - 16, height - 292]),
            (PREVIOUS, [16, height - 136, 95, 28]),
            (NEXT, [121, height - 136, 95, 28]),
            (PAGE, [232, height - 132, width - 248, 24]),
            (SUMMARY, [16, height - 98, width - 32, 38]),
            (STATUS, [16, height - 58, width - 32, 48]),
        ] {
            /* SAFETY: MoveWindow changes only owned child geometry. */
            unsafe {
                let _ = MoveWindow(
                    control(hwnd, id),
                    pixels(hwnd, bounds[0]),
                    pixels(hwnd, bounds[1]),
                    pixels(hwnd, bounds[2]),
                    pixels(hwnd, bounds[3]),
                    true,
                );
            }
        }
        let column_width = (width - left - 36) / 4;
        for column in 0..4 {
            /* SAFETY: list has four initialized columns. */
            unsafe {
                SendMessageW(
                    control(hwnd, LIST),
                    LVM_SETCOLUMNWIDTH,
                    Some(WPARAM(column)),
                    Some(LPARAM(pixels(hwnd, column_width) as isize)),
                );
            }
        }
    }
}
fn date_parts(date: LocalDate) -> (u16, u16, u16) {
    (date.year(), date.month(), date.day())
}
fn parse_date(text: &str) -> Option<LocalDate> {
    LocalDate::parse(text.trim())
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn control(hwnd: HWND, id: u16) -> HWND {
    /* SAFETY: native child IDs are created by initialize; null is harmless during initial creation. */
    unsafe { GetDlgItem(Some(hwnd), i32::from(id)).unwrap_or_default() }
}
fn set_text(hwnd: HWND, text: &str) {
    let text = wide(text); /* SAFETY: owned control reads live UTF-16 buffer synchronously. */
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(text.as_ptr()));
    }
}
fn get_text(hwnd: HWND, id: u16) -> String {
    let mut text = [0u16; 64]; /* SAFETY: buffer is writable; child belongs to the calling thread. */
    let count = unsafe { GetWindowTextW(control(hwnd, id), &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(count).unwrap_or(0)])
}
fn combo(hwnd: HWND, id: u16) -> usize {
    /* SAFETY: the native combo belongs to this UI thread. */
    usize::try_from(unsafe { SendMessageW(control(hwnd, id), CB_GETCURSEL, None, None) }.0)
        .unwrap_or(0)
}
fn set_combo(hwnd: HWND, id: u16, index: usize) {
    /* SAFETY: index refers to a known initialized combo item. */
    unsafe {
        SendMessageW(control(hwnd, id), CB_SETCURSEL, Some(WPARAM(index)), None);
    }
}
fn child(
    parent: HWND,
    class: &str,
    text: &str,
    id: u16,
    bounds: [i32; 4],
    style: u32,
) -> windows::core::Result<HWND> {
    let class = wide(class);
    let text = wide(text); /* SAFETY: parent owns children; strings are copied synchronously during creation. */
    unsafe {
        create_window(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class.as_ptr()),
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(style),
            bounds[0],
            bounds[1],
            bounds[2],
            bounds[3],
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            None,
            None,
        )
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        /* SAFETY: system supplies CREATESTRUCTW; lpCreateParams is the boxed State address. */
        unsafe {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
    }
    // SAFETY: userdata is null or boxed State retained until after DestroyWindow.
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State).as_ref() };
    if let Some(state) = state {
        match message {
            WM_CLOSE => {
                /* SAFETY: hiding preserves history; recording belongs to the monitor. */
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                state.command(
                    u16::try_from(wp.0 & 0xffff).expect("low word"),
                    u16::try_from((wp.0 >> 16) & 0xffff).expect("high word"),
                );
                return LRESULT(0);
            }
            WM_TIMER if wp.0 == QUERY_TIMER => {
                state.poll();
                return LRESULT(0);
            }
            WM_SIZE => state.layout(),
            WM_GETMINMAXINFO => {
                /* SAFETY: Win32 supplies writable MINMAXINFO for this message. */
                unsafe {
                    let limits = &mut *(lp.0 as *mut MINMAXINFO);
                    limits.ptMinTrackSize.x = pixels(hwnd, 760);
                    limits.ptMinTrackSize.y = pixels(hwnd, 600);
                }
                return LRESULT(0);
            }
            WM_NOTIFY if lp.0 != 0 => {
                // SAFETY: WM_NOTIFY begins with initialized NMHDR valid throughout the callback.
                let header = unsafe { &*(lp.0 as *const NMHDR) };
                if header.idFrom == usize::from(CALENDAR)
                    && (header.code == MCN_SELCHANGE || header.code == MCN_SELECT)
                {
                    state.request();
                }
                if header.idFrom == usize::from(LIST) && header.code == LVN_COLUMNCLICK {
                    // SAFETY: this documented notification carries an NMLISTVIEW structure.
                    let column = unsafe { (*(lp.0 as *const NMLISTVIEW)).iSubItem };
                    let sort = match column {
                        1 => SortColumn::Upload,
                        2 => SortColumn::Download,
                        3 => SortColumn::Total,
                        _ => SortColumn::Date,
                    };
                    {
                        let mut settings = state.settings.borrow_mut();
                        settings.descending = if settings.sort == sort {
                            !settings.descending
                        } else {
                            true
                        };
                        settings.sort = sort;
                    }
                    state.save_settings();
                    state.request();
                }
            }
            WM_NCDESTROY => {
                /* SAFETY: removes the callback's access before State can be dropped. */
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
            }
            _ => {}
        }
    }
    // SAFETY: unhandled original message arguments pass through unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
