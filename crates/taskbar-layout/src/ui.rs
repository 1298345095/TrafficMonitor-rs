use crate::{
    property::{Change, Lease},
    protocol::{self, Command},
    session::Session,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::Arc,
};
use windows::Win32::{
    Foundation::{
        E_FAIL, E_INVALIDARG, ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
    },
    System::{
        DataExchange::COPYDATASTRUCT,
        LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            GetModuleHandleExW,
        },
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::{
        CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
        GetWindowLongPtrW, HWND_MESSAGE, RegisterClassW, SetWindowLongPtrW, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_CLOSE, WM_COPYDATA, WM_NCCREATE, WM_NCDESTROY, WNDCLASSW,
    },
};
use windows_result::Result;
use windows_strings::{PCWSTR, w};

const CLASS: PCWSTR = w!("TrafficMonitor.TaskbarXamlLayout.v5");
pub(crate) const DESTROY_MESSAGE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 1;

struct State {
    session: Arc<Session>,
    leases: RefCell<Vec<Lease>>,
    taskbars: RefCell<HashMap<u64, u64>>,
    busy: Cell<bool>,
    transferred: Cell<bool>,
}

impl State {
    fn restore(&self, service: &crate::bindings::IVisualTreeService3) -> Result<()> {
        let leases = self.leases.take();
        let mut pending = Vec::new();
        let mut failure = None;
        for lease in leases.into_iter().rev() {
            if !self
                .session
                .nodes
                .lock()
                .map_err(|_| E_FAIL)?
                .contains_key(&lease.element)
            {
                continue;
            }
            let result = lease.restore(service);
            self.session.record(&serde_json::json!({"event":"restored","element":lease.element,"result":result.as_ref().map(|()|"ok").map_err(ToString::to_string)}));
            if let Err(error) = result {
                failure = Some(error);
                pending.push(lease);
            }
        }
        pending.reverse();
        self.leases.replace(pending);
        if let Some(error) = failure {
            return Err(error);
        }
        Ok(())
    }

    fn taskbar_command(
        &self,
        command: Command,
        service: &crate::bindings::IVisualTreeService3,
    ) -> Result<usize> {
        if command.operation == protocol::RELEASE_TASKBAR {
            if let Some(element) = self.taskbars.borrow().get(&command.element).copied() {
                let existing = self
                    .leases
                    .borrow()
                    .iter()
                    .position(|lease| lease.element == element);
                if let Some(index) = existing {
                    if self
                        .session
                        .nodes
                        .lock()
                        .map_err(|_| E_FAIL)?
                        .contains_key(&element)
                    {
                        self.leases.borrow()[index].restore(service)?;
                    }
                    self.leases.borrow_mut().remove(index);
                }
            }
            self.taskbars.borrow_mut().remove(&command.element);
            self.session.release_taskbar(command.element)?;
            return Ok(1);
        }
        let element = self
            .session
            .taskbar_element(HWND(command.element as *mut _), unsafe {
                GetCurrentThreadId()
            })?;
        if command.operation == protocol::CLAIM_TASKBAR {
            self.session.claim_taskbar(command.element)?;
            self.taskbars.borrow_mut().insert(command.element, element);
            return Ok(1);
        }
        if self.taskbars.borrow().get(&command.element) != Some(&element) {
            return Err(E_FAIL.into());
        }
        if command.operation == protocol::GET_NOTIFICATION_WIDTH {
            let width_dip = self.session.notification_width(element)?;
            // SAFETY: taskbar_element mapped this exact XAML source to the requested root HWND.
            let dpi = unsafe {
                windows::Win32::UI::HiDpi::GetDpiForWindow(HWND(command.element as *mut _))
            };
            let width = (width_dip * f64::from(dpi) / 96.0).round();
            if dpi == 0 || width < 1.0 || width > f64::from(i32::MAX) {
                return Err(E_FAIL.into());
            }
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "finite positive notification width bounded above"
            )]
            return Ok(width as usize + protocol::WIDTH_RESULT_BASE);
        }
        if command.operation == protocol::VERIFY_TASKBAR {
            return if self
                .leases
                .borrow()
                .iter()
                .any(|lease| lease.element == element && lease.is_current(service).unwrap_or(false))
            {
                Ok(1)
            } else {
                Err(E_FAIL.into())
            };
        }
        let existing = self
            .leases
            .borrow()
            .iter()
            .position(|lease| lease.element == element);
        if let Some(index) = existing {
            self.leases.borrow()[index].restore(service)?;
            self.leases.borrow_mut().remove(index);
        }
        let change = if command.operation == protocol::RESERVE_TASKBAR_RIGHT {
            Change::RightMargin
        } else {
            Change::LeftMargin
        };
        let lease = Lease::prepare(service, element, command.width_dip, change)?;
        self.leases.borrow_mut().push(lease);
        self.leases
            .borrow_mut()
            .last_mut()
            .ok_or(E_FAIL)?
            .apply(service)?;
        Ok(1)
    }

    fn command(&self, command: Command) -> Result<usize> {
        if command.version != protocol::PROTOCOL_VERSION {
            return Err(E_INVALIDARG.into());
        }
        let service = self.session.service()?;
        if self.session.is_detached()
            && !matches!(
                command.operation,
                protocol::DETACH | protocol::RESTORE | protocol::RELEASE_TASKBAR
            )
        {
            return Err(E_FAIL.into());
        }
        if self.session.owner_process_id != 0
            && matches!(
                command.operation,
                protocol::APPLY_MAX_WIDTH
                    | protocol::APPLY_LEFT_MARGIN
                    | protocol::APPLY_RIGHT_MARGIN
                    | protocol::INSPECT
            )
        {
            return Err(E_INVALIDARG.into());
        }
        if matches!(
            command.operation,
            protocol::RESERVE_TASKBAR
                | protocol::RESERVE_TASKBAR_RIGHT
                | protocol::GET_NOTIFICATION_WIDTH
                | protocol::VERIFY_TASKBAR
                | protocol::CLAIM_TASKBAR
                | protocol::RELEASE_TASKBAR
        ) {
            return self.taskbar_command(command, &service);
        }
        if matches!(
            command.operation,
            protocol::APPLY_MAX_WIDTH
                | protocol::APPLY_LEFT_MARGIN
                | protocol::APPLY_RIGHT_MARGIN
                | protocol::INSPECT
        ) {
            let node = self
                .session
                .nodes
                .lock()
                .map_err(|_| E_FAIL)?
                .get(&command.element)
                .cloned()
                .ok_or(E_INVALIDARG)?;
            // SAFETY: property calls must stay on the XAML element's owning UI thread.
            if node.thread != unsafe { GetCurrentThreadId() } {
                return Err(E_INVALIDARG.into());
            }
        }
        match command.operation {
            protocol::INSPECT => {
                let properties = crate::property::list(&service, command.element)?;
                self.session.record(&serde_json::json!({"event":"properties","element":command.element,"values":properties}));
            }
            protocol::APPLY_MAX_WIDTH
            | protocol::APPLY_LEFT_MARGIN
            | protocol::APPLY_RIGHT_MARGIN => {
                if self
                    .leases
                    .borrow()
                    .iter()
                    .any(|lease| lease.element == command.element)
                {
                    return Err(E_INVALIDARG.into());
                }
                let lease = Lease::prepare(
                    &service,
                    command.element,
                    command.width_dip,
                    match command.operation {
                        protocol::APPLY_LEFT_MARGIN => Change::LeftMargin,
                        protocol::APPLY_RIGHT_MARGIN => Change::RightMargin,
                        _ => Change::MaxWidth,
                    },
                )?;
                let mut leases = self.leases.borrow_mut();
                leases.push(lease);
                let lease = leases.last_mut().ok_or(E_FAIL)?;
                lease.apply(&service)?;
                self.session.record(&serde_json::json!({"event":"applied","element":command.element,"width_dip":command.width_dip,"original":lease.original}));
            }
            protocol::RESTORE | protocol::DETACH => {
                self.restore(&service)?;
                if command.operation == protocol::DETACH {
                    self.session.detach();
                }
            }
            _ => return Err(E_INVALIDARG.into()),
        }
        Ok(1)
    }
}

pub(crate) fn create(session: &Arc<Session>, thread: u32) -> Result<HWND> {
    // SAFETY: invoked only on the XAML callback's owning UI thread. The pinned module retains code.
    unsafe {
        let mut module = windows::Win32::Foundation::HMODULE::default();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR((window_proc as *const ()).cast::<u16>()),
            &raw mut module,
        )?;
        let instance = HINSTANCE(module.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&raw const class) == 0 {
            let error = windows_result::Error::from_thread();
            let exists: windows_result::HRESULT = ERROR_CLASS_ALREADY_EXISTS.into();
            if error.code() != exists {
                return Err(error);
            }
        }
        let state = Box::new(State {
            session: Arc::clone(session),
            leases: RefCell::new(Vec::new()),
            taskbars: RefCell::new(HashMap::new()),
            busy: Cell::new(false),
            transferred: Cell::new(false),
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            PCWSTR(
                format!("{}\0", session.owner_process_id)
                    .encode_utf16()
                    .collect::<Vec<_>>()
                    .as_ptr(),
            ),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            Some((&raw const *state).cast()),
        )?;
        state.transferred.set(true);
        let _ = Box::into_raw(state);
        session
            .windows
            .lock()
            .map_err(|_| E_FAIL)?
            .insert(thread, window.0 as isize);
        session.record(
            &serde_json::json!({"event":"ui_window","thread":thread,"hwnd":window.0 as usize}),
        );
        if session.is_detached() {
            // Detach can race initial tree enumeration; the newly published mailbox must close too.
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(window),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            );
        }
        Ok(window)
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    // SAFETY: the message-only HWND stores its own stable Box until NCDESTROY on this UI thread.
    unsafe {
        if message == WM_NCCREATE {
            let creation = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
        let pointer = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut State;
        if let Some(state) = pointer.as_ref() {
            if message == WM_COPYDATA {
                let data = &*(lp.0 as *const COPYDATASTRUCT);
                if data.dwData != protocol::COPY_DATA_TAG
                    || data.cbData as usize != std::mem::size_of::<Command>()
                    || data.lpData.is_null()
                    || state.busy.replace(true)
                {
                    return LRESULT(0);
                }
                let command = std::ptr::read_unaligned(data.lpData.cast::<Command>());
                let result = state.command(command);
                state.busy.set(false);
                if let Err(error) = &result {
                    state.session.record(
                        &serde_json::json!({"event":"command_error","error":error.to_string()}),
                    );
                }
                if result.as_ref().is_err_and(|error| {
                    error.code()
                        == windows_result::HRESULT::from(
                            windows::Win32::Foundation::ERROR_NOT_READY,
                        )
                }) {
                    return LRESULT(2);
                }
                if result.is_ok()
                    && command.operation == protocol::RELEASE_TASKBAR
                    && state.session.is_detached()
                {
                    return LRESULT(protocol::RELEASED_LAST_TASKBAR.cast_signed());
                }
                return LRESULT(result.unwrap_or(0).cast_signed());
            }
            if message == WM_CLOSE {
                if state.busy.replace(true) {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        Some(window),
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                    return LRESULT(0);
                }
                if state.command(Command::restore()).is_ok() {
                    state.session.window_restored(GetCurrentThreadId());
                }
                state.busy.set(false);
                return LRESULT(0);
            }
            if message == DESTROY_MESSAGE {
                let _ = DestroyWindow(window);
                return LRESULT(0);
            }
            if message == WM_NCDESTROY {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                if state.transferred.get() {
                    state.session.window_closed(GetCurrentThreadId());
                    drop(Box::from_raw(pointer));
                }
            }
        }
        DefWindowProcW(window, message, wp, lp)
    }
}
