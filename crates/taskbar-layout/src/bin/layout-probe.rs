//! Explicit diagnostic operations; never called by normal desktop startup.
#![allow(unsafe_code)]
use std::{error::Error, path::PathBuf};
use traffic_monitor_taskbar_layout::{
    TAP_CLASS,
    protocol::{self, Attach, Command},
};
use windows::Win32::{
    Foundation::{E_FAIL, ERROR_NOT_FOUND, HWND, LPARAM, WPARAM},
    System::{
        Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
        DataExchange::COPYDATASTRUCT,
        LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
            LoadLibraryExW,
        },
        StationsAndDesktops::{
            DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS, OpenDesktopW,
            SetThreadDesktop,
        },
    },
    UI::{
        Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Subtree},
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        WindowsAndMessaging::{
            GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_CLOSE, WM_COPYDATA,
        },
    },
};
use windows_core::GUID;
use windows_result::HRESULT;
use windows_strings::{PCWSTR, s, w};

type Initialize = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;

fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.as_ref().encode_wide().chain(Some(0)).collect()
}

fn attach(arguments: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    if arguments.len() != 5 {
        return Err("attach PID TAP_DLL DIAGNOSTICS_DLL ENDPOINT_PREFIX LOG_PATH".into());
    }
    let process_id: u32 = arguments[0].to_string_lossy().parse()?;
    let tap = wide(PathBuf::from(&arguments[1]).canonicalize()?);
    let diagnostics = wide(PathBuf::from(&arguments[2]).canonicalize()?);
    let prefix = arguments[3].to_string_lossy();
    let config = Attach {
        process_id,
        log_path: Some(PathBuf::from(&arguments[4])),
        owner_process_id: 0,
    };
    let initialization = wide(serde_json::to_string(&config)?);
    // SAFETY: standalone diagnostic caller loads the explicitly selected SDK module in its MTA.
    unsafe {
        let module = LoadLibraryExW(
            PCWSTR(diagnostics.as_ptr()),
            None,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?;
        let address = GetProcAddress(module, s!("InitializeXamlDiagnosticsEx"))
            .ok_or_else(|| windows_result::Error::from_hresult(E_FAIL))?;
        let initialize: Initialize = std::mem::transmute(address);
        let not_found: HRESULT = ERROR_NOT_FOUND.into();
        let mut result = not_found;
        for index in 1..=32 {
            let endpoint = wide(format!("{prefix}{index}"));
            result = initialize(
                PCWSTR(endpoint.as_ptr()),
                process_id,
                w!(""),
                PCWSTR(tap.as_ptr()),
                TAP_CLASS,
                PCWSTR(initialization.as_ptr()),
            );
            println!(
                "endpoint={prefix}{index} result=0x{:08x}",
                result.0.cast_unsigned()
            );
            if result.is_ok() || result != not_found {
                break;
            }
        }
        result.ok()?;
    }
    Ok(())
}

fn target(arguments: &[std::ffi::OsString]) -> Result<HWND, Box<dyn Error>> {
    let pid: u32 = arguments
        .first()
        .ok_or("PID required")?
        .to_string_lossy()
        .parse()?;
    let handle: usize = arguments
        .get(1)
        .ok_or("HWND required")?
        .to_string_lossy()
        .parse()?;
    let window = HWND(handle as *mut _);
    let mut actual = 0;
    // SAFETY: read-only identity check before messaging the explicitly selected window.
    unsafe {
        GetWindowThreadProcessId(window, Some(&raw mut actual));
    }
    if pid != actual {
        return Err("HWND does not belong to requested process".into());
    }
    Ok(window)
}

fn command(arguments: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    let window = target(arguments)?;
    let operation = arguments
        .get(2)
        .ok_or("operation required")?
        .to_string_lossy();
    let command = Command {
        version: protocol::PROTOCOL_VERSION,
        operation: match operation.as_ref() {
            "apply" => protocol::APPLY_MAX_WIDTH,
            "margin" => protocol::APPLY_LEFT_MARGIN,
            "right-margin" => protocol::APPLY_RIGHT_MARGIN,
            "restore" => protocol::RESTORE,
            "detach" => protocol::DETACH,
            "inspect" => protocol::INSPECT,
            _ => return Err("unknown operation".into()),
        },
        element: arguments
            .get(3)
            .map_or(Ok(0), |v| v.to_string_lossy().parse())?,
        width_dip: arguments
            .get(4)
            .map_or(Ok(0.0), |v| v.to_string_lossy().parse())?,
    };
    let data = COPYDATASTRUCT {
        dwData: protocol::COPY_DATA_TAG,
        cbData: u32::try_from(size_of::<Command>())?,
        lpData: (&raw const command).cast_mut().cast(),
    };
    let mut result = 0;
    // SAFETY: WM_COPYDATA copies this fixed-size buffer synchronously before the call returns.
    unsafe {
        if SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM((&raw const data) as isize),
            SMTO_ABORTIFHUNG,
            5000,
            Some(&raw mut result),
        )
        .0 == 0
        {
            return Err(windows_result::Error::from_thread().into());
        }
    }
    println!("command={operation} result={result}");
    if result != 1 {
        return Err("layout command failed; inspect session log".into());
    }
    Ok(())
}

fn observe(arguments: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    let window = target(arguments)?;
    // SAFETY: read-only UIA access to the explicitly selected window in this process's MTA.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let automation: IUIAutomation = windows_core::create_instance(&CUIAutomation)?;
        let root = automation.ElementFromHandle(window)?;
        let elements = root.FindAll(TreeScope_Subtree, &automation.CreateTrueCondition()?)?;
        let mut rows = Vec::new();
        for index in 0..elements.Length()? {
            let element = elements.GetElement(index)?;
            let bounds = element.CurrentBoundingRectangle()?;
            rows.push(serde_json::json!({"class":element.CurrentClassName()?.display().to_string(),"id":element.CurrentAutomationId()?.display().to_string(),"name":element.CurrentName()?.display().to_string(),"bounds":[bounds.left,bounds.top,bounds.right,bounds.bottom]}));
        }
        std::fs::write(
            arguments.get(2).ok_or("output path required")?,
            serde_json::to_vec_pretty(&rows)?,
        )?;
        println!("observed={}", rows.len());
    }
    Ok(())
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let operation = arguments
        .first()
        .ok_or("attach | command | observe | close")?
        .to_string_lossy();
    let args = &arguments[1..];
    // SAFETY: this fresh CLI has no UI objects when selecting an optional private desktop.
    unsafe {
        if let Some(name) = std::env::var_os("TM_LAYOUT_DESKTOP") {
            let name = wide(name);
            let desktop = OpenDesktopW(
                PCWSTR(name.as_ptr()),
                DESKTOP_CONTROL_FLAGS(0),
                false,
                DESKTOP_READOBJECTS.0 | DESKTOP_WRITEOBJECTS.0,
            )?;
            SetThreadDesktop(desktop)?;
        }
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    }
    let result = match operation.as_ref() {
        "attach" => attach(args),
        "command" => command(args),
        "observe" => observe(args),
        "lease" | "lease-crash" | "lease-reconnect" => {
            let root = target(args)?;
            let library = PathBuf::from(args.get(2).ok_or("DLL path required")?);
            let width: f64 = args
                .get(3)
                .ok_or("width in DIP required")?
                .to_string_lossy()
                .parse()?;
            let connection =
                traffic_monitor_taskbar_layout::client::Connection::connect(root, &library)?;
            connection.reserve(width)?;
            if !connection.is_current() {
                return Err("reservation verification failed".into());
            }
            println!("lease_ready");
            std::thread::sleep(std::time::Duration::from_secs(3));
            if operation == "lease-crash" {
                std::process::exit(0);
            }
            connection.release()?;
            if operation == "lease-reconnect" {
                let next =
                    traffic_monitor_taskbar_layout::client::Connection::connect(root, &library)?;
                next.reserve(width)?;
                if !next.is_current() {
                    return Err("reconnection verification failed".into());
                }
                next.release()?;
            }
            Ok(())
        }
        "close" => {
            let window = target(args)?;
            // SAFETY: normal close of the explicitly identified isolation host, with a bounded wait.
            unsafe {
                SendMessageTimeoutW(
                    window,
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    5000,
                    None,
                );
            }
            Ok(())
        }
        _ => Err("unknown diagnostic operation".into()),
    };
    // SAFETY: balances this fresh CLI's initialization, after its COM objects have dropped.
    unsafe {
        CoUninitialize();
    }
    result
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
