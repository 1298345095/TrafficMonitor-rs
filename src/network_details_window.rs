//! UI-thread owned details view; workers own no window handles.
#![allow(
    unsafe_code,
    reason = "audited native window/control ownership boundary"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::{
    monitor::{BaseSnapshot, SamplingError},
    network_details::{
        DetailsRequest, DetailsWorker, NetworkDetails, PUBLIC_IPV4_SOURCE, PUBLIC_IPV6_SOURCE,
        PublicIpLookup,
    },
};
use windows::Win32::UI::Controls::{EM_GETFIRSTVISIBLELINE, EM_GETSEL, EM_LINESCROLL, EM_SETSEL};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, DEFAULT_GUI_FONT, GetStockObject, HBRUSH},
        UI::WindowsAndMessaging::{
            CREATESTRUCTW, CW_USEDEFAULT, DefWindowProcW, DestroyWindow, ES_AUTOVSCROLL,
            ES_MULTILINE, ES_READONLY, GWLP_USERDATA, GetWindowLongPtrW, HMENU, IDC_ARROW,
            IsDialogMessageW, IsWindow, LoadCursorW, MSG, RegisterClassW, SW_HIDE, SW_RESTORE,
            SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
            WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_NCCREATE, WM_NCDESTROY,
            WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_OVERLAPPED,
            WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_NETWORK_DETAILS: u16 = 40600;
const LOOKUP_PUBLIC_IP: u16 = 40601;
const CONTENT: u16 = 1700;
const PUBLIC_STATUS: u16 = 1701;

struct State {
    model: RefCell<NetworkDetails>,
    started: Instant,
    visible: Cell<bool>,
    content: Cell<HWND>,
    public_status: Cell<HWND>,
    worker: RefCell<Option<DetailsWorker>>,
    requested: Cell<Option<Instant>>,
    replied: Cell<Option<Instant>>,
    public_lookup: RefCell<Option<(DetailsRequest, PublicIpLookup)>>,
    public_context: RefCell<Option<DetailsRequest>>,
    public_text: RefCell<String>,
    diagnostics: RefCell<Vec<SamplingError>>,
    last_error: RefCell<Option<SamplingError>>,
    rendered: RefCell<String>,
    reset_display: Cell<bool>,
}

pub struct NetworkDetailsWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl NetworkDetailsWindow {
    pub fn create(parent: HWND) -> windows::core::Result<Self> {
        let state = Box::new(State {
            model: RefCell::new(NetworkDetails::default()),
            started: Instant::now(),
            visible: Cell::new(false),
            content: Cell::new(HWND::default()),
            public_status: Cell::new(HWND::default()),
            worker: RefCell::new(None),
            requested: Cell::new(None),
            replied: Cell::new(None),
            public_lookup: RefCell::new(None),
            public_context: RefCell::new(None),
            public_text: RefCell::new(
                l10n::text("ui.public_ip_ipv4_ipv6_click_the_button_to_query_on_demand").into(),
            ),
            diagnostics: RefCell::new(Vec::new()),
            last_error: RefCell::new(None),
            rendered: RefCell::new(String::new()),
            reset_display: Cell::new(true),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.NetworkDetails.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            // SAFETY: shared system cursor is not owned by the window.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: this class is registered once for the desktop's retained details window.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        // SAFETY: boxed state address stays stable until this HWND has been destroyed.
        let hwnd = unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.trafficmonitor_rust_network_details")).as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                820,
                760,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let view = Self { hwnd, state };
        view.state.content.set(child(
            hwnd,
            "EDIT",
            l10n::text("ui.waiting_for_a_basic_sample"),
            CONTENT,
            [15, 15, 775, 485],
            (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32 | WS_VSCROLL.0 | WS_BORDER.0,
        )?);
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.query_public_ipv4_ipv6"),
            LOOKUP_PUBLIC_IP,
            [15, 510, 230, 30],
            0,
        )?;
        child(
            hwnd,
            "STATIC",
            l10n::text(
                "ui.uses_system_routing_the_result_does_not_identify_a_bound_egress_for_the_selected_interfa",
            ),
            1702,
            [260, 515, 530, 28],
            0,
        )?;
        view.state.public_status.set(child(
            hwnd,
            "EDIT",
            "",
            PUBLIC_STATUS,
            [15, 550, 775, 125],
            (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32 | WS_VSCROLL.0,
        )?);
        child(
            hwnd,
            "STATIC",
            l10n::text(
                "ui.basic_monitoring_continues_after_this_window_closes_select_text_and_press_ctrl_c_to_copy",
            ),
            1703,
            [15, 685, 775, 25],
            0,
        )?;
        view.state.render_public();
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(view)
    }

    pub fn show(&self) {
        self.state.visible.set(true);
        self.state.requested.set(None);
        self.state.replied.set(Some(Instant::now()));
        if self.state.worker.borrow().is_none() {
            match DetailsWorker::start() {
                Ok(worker) => {
                    self.state.worker.replace(Some(worker));
                }
                Err(error) => self.state.report(SamplingError {
                    message: l10n::format(
                        "ui.could_not_start_the_network_details_query",
                        &[&error.to_string()],
                    ),
                    windows_error: error.raw_os_error(),
                }),
            }
        }
        self.state.tick();
        // SAFETY: window remains owned and live on this UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn update(&self, snapshot: &BaseSnapshot) {
        let previous = self.state.model.borrow().request();
        let request = self
            .state
            .model
            .borrow_mut()
            .observe(snapshot, self.state.started.elapsed());
        if previous != request {
            self.state.reset_display.set(true);
        }
        if self
            .state
            .public_context
            .borrow()
            .as_ref()
            .is_some_and(|old| *old != request)
        {
            self.state.public_lookup.borrow_mut().take();
            self.state.public_context.borrow_mut().take();
            self.state
                .public_text
                .replace(l10n::text("ui.the_network_selection_or_interface_state_changed_look_up_the_public_ip_again").into());
            self.state.render_public();
        }
        if self.state.visible.get() {
            self.state.tick();
        }
    }

    pub fn diagnostics(&self) -> Vec<SamplingError> {
        self.state.diagnostics.take()
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: this modeless window and message are on the owning UI thread.
        self.state.visible.get() && unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for NetworkDetailsWindow {
    fn drop(&mut self) {
        // SAFETY: destroy the owned HWND before releasing its boxed state.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

impl State {
    fn tick(&self) {
        let mut replies = Vec::new();
        if let Some(worker) = self.worker.borrow().as_ref() {
            while let Some(reply) = worker.poll() {
                replies.push(reply);
            }
        }
        for (request, result) in replies {
            let error = result.as_ref().err().cloned();
            if self.model.borrow_mut().complete(&request, result) {
                self.replied.set(Some(Instant::now()));
                if let Some(error) = error {
                    self.report(error);
                } else {
                    self.last_error.borrow_mut().take();
                }
            }
        }
        if self
            .replied
            .get()
            .is_some_and(|at| at.elapsed() > Duration::from_secs(5))
        {
            let error = SamplingError {
                message: l10n::text("ui.network_details_were_interrupted_waiting_to_recover")
                    .into(),
                windows_error: Some(1460),
            };
            let request = self.model.borrow().request();
            self.model
                .borrow_mut()
                .complete(&request, Err(error.clone()));
            self.report(error);
        }
        if self
            .requested
            .get()
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
        {
            if let Some(worker) = self.worker.borrow().as_ref() {
                worker.request(self.model.borrow().request());
                self.requested.set(Some(Instant::now()));
            }
        }
        let public = self
            .public_lookup
            .borrow()
            .as_ref()
            .and_then(|(request, lookup)| lookup.poll().map(|result| (request.clone(), result)));
        if let Some((request, result)) = public {
            self.public_lookup.borrow_mut().take();
            if request == self.model.borrow().request() {
                let texts: Vec<_> = result
                    .into_iter()
                    .map(|result| match result {
                        Ok(ip) => ip.display_text(),
                        Err(error) => {
                            self.report(SamplingError::from(l10n::format(
                                "ui.public_ip_query_failed",
                                &[&error],
                            )));
                            l10n::format("ui.read_failed", &[&error])
                        }
                    })
                    .collect();
                self.public_text.replace(l10n::format(
                    "ui.public_ip_ipv4_public_ip_ipv6",
                    &[&texts[0], &texts[1]],
                ));
                self.render_public();
            }
        }
        self.render_content();
    }
    fn render_content(&self) {
        let text = self.model.borrow().display_text();
        if *self.rendered.borrow() == text {
            return;
        }
        let hwnd = self.content.get();
        let (mut start, mut end) = (0_u32, 0_u32);
        let mut first = 0;
        if !self.reset_display.replace(false) {
            // SAFETY: this live edit control synchronously writes two distinct selection outputs.
            unsafe {
                SendMessageW(
                    hwnd,
                    EM_GETSEL,
                    Some(WPARAM((&raw mut start) as usize)),
                    Some(LPARAM((&raw mut end) as isize)),
                );
                first = SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, None, None).0;
            }
        }
        set_text(hwnd, &text);
        // SAFETY: edit messages take numeric positions; Windows clamps them to the new text length.
        unsafe {
            SendMessageW(
                hwnd,
                EM_SETSEL,
                Some(WPARAM(start as usize)),
                Some(LPARAM(
                    isize::try_from(end).expect("edit positions fit the Windows x64 target"),
                )),
            );
            let current = SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, None, None).0;
            SendMessageW(
                hwnd,
                EM_LINESCROLL,
                Some(WPARAM(0)),
                Some(LPARAM(first - current)),
            );
        }
        self.rendered.replace(text);
    }
    fn report(&self, error: SamplingError) {
        if self.last_error.borrow().as_ref() != Some(&error) {
            self.diagnostics.borrow_mut().push(error.clone());
        }
        self.last_error.replace(Some(error));
    }
    fn render_public(&self) {
        set_text(
            self.public_status.get(),
            &l10n::format(
                "ui.source_source",
                &[
                    &self.public_text.borrow(),
                    PUBLIC_IPV4_SOURCE,
                    PUBLIC_IPV6_SOURCE,
                ],
            ),
        );
    }
    fn lookup(&self) {
        if self.public_lookup.borrow().is_some() {
            return;
        }
        let request = self.model.borrow().request();
        self.public_context.replace(Some(request.clone()));
        match PublicIpLookup::start() {
            Ok(lookup) => {
                self.public_lookup.replace(Some((request, lookup)));
                self.public_text.replace(
                    l10n::text("ui.looking_up_public_ipv4_ipv6_other_windows_remain_available")
                        .into(),
                );
            }
            Err(error) => {
                self.public_text.replace(l10n::format(
                    "ui.could_not_start_the_public_ip_query",
                    &[&error.to_string()],
                ));
                self.report(SamplingError {
                    message: error.to_string(),
                    windows_error: error.raw_os_error(),
                });
            }
        }
        self.render_public();
    }
    fn close(&self) {
        self.visible.set(false);
        self.worker.borrow_mut().take();
        self.public_lookup.borrow_mut().take();
        self.public_context.borrow_mut().take();
        self.public_text.replace(
            l10n::text("ui.public_ip_ipv4_ipv6_click_the_button_to_query_on_demand").into(),
        );
        self.render_public();
        self.requested.set(None);
        self.replied.set(None);
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn set_text(hwnd: HWND, text: &str) {
    let text = wide(text);
    // SAFETY: the live native control synchronously reads this owned UTF-16 buffer.
    let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(text.as_ptr())) };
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
    let text = wide(text);
    // SAFETY: native child copies text/class on creation; integer ID is private to this view.
    let hwnd = unsafe {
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
        )?
    };
    // SAFETY: stock GUI font is shared and outlives these controls.
    unsafe {
        SendMessageW(
            hwnd,
            WM_SETFONT,
            Some(WPARAM(GetStockObject(DEFAULT_GUI_FONT).0 as usize)),
            Some(LPARAM(1)),
        );
    }
    Ok(hwnd)
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: WM_NCCREATE contains our stable boxed-state pointer.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        // SAFETY: userdata is reserved exclusively for this window's state.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
    }
    // SAFETY: userdata is null outside the retained box's lifetime.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !pointer.is_null() {
        // SAFETY: owner retains the box until after DestroyWindow completes.
        let state = unsafe { &*pointer };
        match message {
            WM_COMMAND if wp.0 & 0xffff == usize::from(LOOKUP_PUBLIC_IP) => {
                state.lookup();
                return LRESULT(0);
            }
            WM_CLOSE => {
                state.close();
                // SAFETY: hide this owned modeless window; no collection worker is stopped.
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                // SAFETY: clear pointer before the owner can drop the state.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
            }
            _ => {}
        }
    }
    // SAFETY: unhandled messages are forwarded unchanged to Windows.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
