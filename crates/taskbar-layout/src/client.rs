//! Desktop-side control of the taskbar's owning-thread layout adapter.
use crate::{
    TAP_CLASS,
    protocol::{self, Attach, Command},
};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{E_FAIL, ERROR_NOT_FOUND, FreeLibrary, HWND, LPARAM, WPARAM},
    System::{
        Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
        DataExchange::COPYDATASTRUCT,
        LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        Threading::GetCurrentProcessId,
    },
    UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowTextW, GetWindowThreadProcessId, HWND_MESSAGE, MSG, PM_NOREMOVE,
        PM_QS_SENDMESSAGE, PeekMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
    },
};
use windows_core::GUID;
use windows_result::HRESULT;
use windows_strings::{PCWSTR, s, w};

const CONNECTION_TIMEOUT: Duration = Duration::from_secs(4);
const DISCOVERY_INTERVAL: Duration = Duration::from_millis(20);
const MESSAGE_TIMEOUT_MS: u32 = 1000;
const MAX_DIAGNOSTIC_ENDPOINTS: u32 = 32;
type Initialize = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;

#[derive(Clone, Copy)]
pub struct Connection {
    mailbox: isize,
    root: isize,
    process_id: u32,
}

#[cfg(test)]
mod tests;

fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.as_ref().encode_wide().chain(Some(0)).collect()
}

fn find_mailbox(process_id: u32, thread: Option<u32>, owner: &str) -> Option<HWND> {
    let class = wide(protocol::WINDOW_CLASS);
    let mut after = None;
    // SAFETY: read only adapter-class message windows of this Explorer and desktop owner.
    while let Ok(window) =
        unsafe { FindWindowExW(Some(HWND_MESSAGE), after, PCWSTR(class.as_ptr()), None) }
    {
        let mut actual_pid = 0;
        let actual_thread = unsafe { GetWindowThreadProcessId(window, Some(&raw mut actual_pid)) };
        let mut text = [0; 32];
        let length = unsafe { GetWindowTextW(window, &mut text) };
        if actual_pid == process_id
            && thread.is_none_or(|thread| actual_thread == thread)
            && String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)]) == owner
        {
            return Some(window);
        }
        after = Some(window);
    }
    None
}

impl Connection {
    /// Connects only to the explicitly selected native taskbar and the DLL beside this build.
    /// The caller must release the reservation before retiring the owned monitor view.
    /// # Errors
    /// Returns loading, diagnostics, or owning-thread discovery failures.
    pub fn connect(root: HWND, library: &Path) -> Result<Self, String> {
        let mut process_id = 0;
        // SAFETY: read-only identity queries for the caller's selected taskbar.
        let thread = unsafe { GetWindowThreadProcessId(root, Some(&raw mut process_id)) };
        if process_id == 0 || process_id == unsafe { GetCurrentProcessId() } {
            return Err("taskbar no longer exists".into());
        }
        let library = library
            .canonicalize()
            .map_err(|e| format!("taskbar layout DLL: {e}"))?;
        let attach = Attach {
            process_id,
            owner_process_id: unsafe { GetCurrentProcessId() },
            log_path: None,
        };
        let owner = attach.owner_process_id.to_string();
        if find_mailbox(process_id, None, &owner).is_none() {
            std::thread::spawn(move || -> windows_result::Result<()> {
                // SAFETY: fresh worker owns its COM apartment and loads only the system XAML module.
                unsafe {
                    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                    let result = (|| {
                        let module = LoadLibraryExW(
                            w!("Windows.UI.Xaml.dll"),
                            None,
                            LOAD_LIBRARY_SEARCH_SYSTEM32,
                        )?;
                        let result = (|| {
                            let address = GetProcAddress(module, s!("InitializeXamlDiagnosticsEx"))
                                .ok_or(E_FAIL)?;
                            let initialize: Initialize = std::mem::transmute(address);
                            let library = wide(library);
                            let initialization =
                                wide(serde_json::to_string(&attach).map_err(|_| E_FAIL)?);
                            let mut result: HRESULT = ERROR_NOT_FOUND.into();
                            for index in 1..=MAX_DIAGNOSTIC_ENDPOINTS {
                                let endpoint = wide(format!("VisualDiagConnection{index}"));
                                result = initialize(
                                    PCWSTR(endpoint.as_ptr()),
                                    process_id,
                                    w!(""),
                                    PCWSTR(library.as_ptr()),
                                    TAP_CLASS,
                                    PCWSTR(initialization.as_ptr()),
                                );
                                if result != HRESULT::from(ERROR_NOT_FOUND) {
                                    break;
                                }
                            }
                            result.ok()
                        })();
                        let _ = FreeLibrary(module);
                        result
                    })();
                    CoUninitialize();
                    result
                }
            })
            .join()
            .map_err(|_| "taskbar diagnostics worker failed")?
            .map_err(|e| format!("taskbar XAML connection: {e}"))?;
        }
        let deadline = Instant::now() + CONNECTION_TIMEOUT;
        loop {
            if let Some(window) = find_mailbox(process_id, Some(thread), &owner) {
                let connection = Self {
                    mailbox: window.0 as isize,
                    root: root.0 as isize,
                    process_id,
                };
                match connection.send(protocol::CLAIM_TASKBAR, 0.0)? {
                    1 => return Ok(connection),
                    2 => {}
                    _ => return Err("taskbar XAML claim failed".into()),
                }
            }
            if Instant::now() >= deadline {
                return Err("taskbar XAML mailbox or taskbar was not published".into());
            }
            std::thread::sleep(DISCOVERY_INTERVAL);
        }
    }

    fn send(self, operation: u32, width_dip: f64) -> Result<usize, String> {
        let window = HWND(self.mailbox as *mut _);
        let mut actual_pid = 0;
        // SAFETY: no command is sent to a reused window owned by a different process.
        unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut actual_pid));
        }
        if actual_pid != self.process_id {
            return Err("taskbar XAML mailbox retired".into());
        }
        let command = Command {
            version: protocol::PROTOCOL_VERSION,
            operation,
            element: self.root.cast_unsigned() as u64,
            width_dip,
        };
        let data = COPYDATASTRUCT {
            dwData: protocol::COPY_DATA_TAG,
            cbData: u32::try_from(size_of::<Command>()).expect("fixed command fits DWORD"),
            lpData: (&raw const command).cast_mut().cast(),
        };
        let mut result = 0;
        // SAFETY: fixed-size value-only WM_COPYDATA buffer remains live for this bounded call.
        if unsafe {
            SendMessageTimeoutW(
                window,
                WM_COPYDATA,
                WPARAM(0),
                LPARAM((&raw const data) as isize),
                SMTO_ABORTIFHUNG,
                MESSAGE_TIMEOUT_MS,
                Some(&raw mut result),
            )
        }
        .0 == 0
        {
            return Err(format!(
                "taskbar XAML message: {}",
                windows_result::Error::from_thread()
            ));
        }
        Ok(result)
    }

    /// Changes the left reservation in DIP, retaining the original Margin for release.
    /// # Errors
    /// Returns an unsupported tree, retired element, or failed property operation.
    pub fn reserve(self, width_dip: f64) -> Result<(), String> {
        self.reserve_operation(protocol::RESERVE_TASKBAR, width_dip)
    }

    /// Reserves space at the trailing edge while retaining the original Margin for release.
    /// # Errors
    /// Returns an unsupported tree, retired element, or failed property operation.
    pub fn reserve_right(self, width_dip: f64) -> Result<(), String> {
        self.reserve_operation(protocol::RESERVE_TASKBAR_RIGHT, width_dip)
    }

    /// Returns the right-aligned notification area's current physical width on this taskbar.
    /// # Errors
    /// Rejects an unsupported tray layout or retired taskbar element.
    pub fn notification_width(self) -> Result<i32, String> {
        let result = self.send(protocol::GET_NOTIFICATION_WIDTH, 0.0)?;
        result
            .checked_sub(protocol::WIDTH_RESULT_BASE)
            .and_then(|width| i32::try_from(width).ok())
            .filter(|width| *width > 0)
            .ok_or_else(|| "taskbar notification geometry is unsupported".into())
    }

    fn reserve_operation(self, operation: u32, width_dip: f64) -> Result<(), String> {
        let deadline = Instant::now() + CONNECTION_TIMEOUT;
        loop {
            match self.send(operation, width_dip)? {
                1 => return Ok(()),
                2 if Instant::now() < deadline => std::thread::sleep(DISCOVERY_INTERVAL),
                _ => return Err("taskbar XAML shape or reservation is unsupported".into()),
            }
        }
    }

    #[must_use]
    pub fn is_current(self) -> bool {
        self.send(protocol::VERIFY_TASKBAR, 0.0) == Ok(1)
    }

    /// Restores only this taskbar; the last released taskbar stops the shared subscription.
    /// # Errors
    /// Keeps the live undo record when restoration fails, so a later release can retry.
    pub fn release(self) -> Result<(), String> {
        let mut process_id = 0;
        // SAFETY: a retired mailbox has already completed restoration, or its XAML thread exited.
        unsafe {
            GetWindowThreadProcessId(HWND(self.mailbox as *mut _), Some(&raw mut process_id));
        }
        if process_id != self.process_id {
            return Ok(());
        }
        let result = self.send(protocol::RELEASE_TASKBAR, 0.0)?;
        if result == 1 {
            return Ok(());
        }
        if result == protocol::RELEASED_LAST_TASKBAR {
            let deadline = Instant::now() + CONNECTION_TIMEOUT;
            loop {
                let mut process_id = 0;
                let mut message = MSG::default();
                // SAFETY: the mailbox is destroyed only after all UI restores and Unadvise finish.
                // Process sent callbacks needed by Explorer's teardown without removing or
                // dispatching posted controller commands while this lease is being released.
                unsafe {
                    let _ = PeekMessageW(
                        &raw mut message,
                        None,
                        0,
                        0,
                        PM_NOREMOVE | PM_QS_SENDMESSAGE,
                    );
                    GetWindowThreadProcessId(
                        HWND(self.mailbox as *mut _),
                        Some(&raw mut process_id),
                    );
                }
                if process_id != self.process_id {
                    return Ok(());
                }
                if Instant::now() >= deadline {
                    return Err("taskbar XAML unsubscription did not complete".into());
                }
                std::thread::sleep(DISCOVERY_INTERVAL);
            }
        }
        Err("taskbar XAML restoration failed".into())
    }
}
