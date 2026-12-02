//! Read-only Win32 snapshot. No application controller, settings, or service is initialized.
#![allow(unsafe_code)]
use super::{
    Outcome,
    model::{
        self, Class, Identity, Limits, NativeFailure, NativeStage, OUTPUT_BYTE_CAP, OsVersion,
        Rect, Report, Stage, State, UiaReport, WIN32_NODE_CAP, Win32Snapshot, Window,
    },
};
use std::{
    fs::File,
    io::{self, Write},
    mem::size_of,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, POINT, RECT},
        System::{
            LibraryLoader::{
                FindResourceW, GetModuleHandleW, GetProcAddress, LoadResource, LockResource,
                SizeofResource,
            },
            SystemInformation::{
                GetVersionExW, GetWindowsDirectoryW, IMAGE_FILE_MACHINE, OSVERSIONINFOW,
            },
            Threading::{
                GetCurrentProcess, GetProcessTimes, IsWow64Process2, OpenProcess,
                PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
            },
        },
        UI::{
            HiDpi::{
                AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetAwarenessFromDpiAwarenessContext,
                GetDpiForWindow, GetThreadDpiAwarenessContext, GetWindowDpiAwarenessContext,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                EnumChildWindows, FindWindowW, GetClassNameW, GetClientRect, GetParent,
                GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
            },
        },
    },
    core::{BOOL, PCWSTR, PWSTR, w},
};

#[path = "uia.rs"]
mod uia;
#[cfg(test)]
#[path = "uia_tests.rs"]
mod uia_tests;

pub(super) fn capture(file: &mut File) -> io::Result<Outcome> {
    let started = Instant::now();
    let wall = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis();
    let _dpi = DpiContext::enter();
    let os = version();
    let mut snapshot = snapshot();
    if !os.manifest_verified {
        snapshot.failures.push(NativeFailure {
            stage: NativeStage::Manifest,
            code: None,
        });
    }
    if !os.native_verified {
        snapshot.failures.push(NativeFailure {
            stage: NativeStage::Version,
            code: os.native_status,
        });
    }
    let limits = Limits::default();
    let uia = if let Some(identity) = snapshot.identity {
        model::collect(limits, move |sender, cancel| {
            uia::capture(identity, limits, &sender, &cancel);
        })?
    } else {
        UiaReport {
            coordinate_space_verified: false,
            state: State::NotAttempted,
            stage: Stage::Initialize,
            nodes: vec![],
            failures: vec![],
            elapsed_ms: 0,
            visited: None,
            external_nodes: None,
        }
    };
    let after = snapshot
        .identity
        .and_then(|before| root_identity(HWND(before.hwnd as *mut _)).ok());
    let mut report = Report::finish(
        os,
        snapshot,
        after,
        uia,
        wall,
        started.elapsed().as_millis(),
    );
    let bytes = report.encode(OUTPUT_BYTE_CAP)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(if report.capture_state == "observed" {
        Outcome::Observed
    } else {
        Outcome::Partial
    })
}

struct DpiContext(Option<DPI_AWARENESS_CONTEXT>);
impl DpiContext {
    fn enter() -> Self {
        // SAFETY: changes only this observer thread; the previous context is restored on drop.
        let old =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        Self((!old.0.is_null()).then_some(old))
    }

    fn verified(&self) -> bool {
        // SAFETY: queries only the current observer thread's context.
        self.0.is_some()
            && unsafe {
                AreDpiAwarenessContextsEqual(
                    GetThreadDpiAwarenessContext(),
                    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                )
                .as_bool()
            }
    }
}
impl Drop for DpiContext {
    fn drop(&mut self) {
        if let Some(old) = self.0 {
            // SAFETY: saved context belongs to this thread.
            unsafe {
                SetThreadDpiAwarenessContext(old);
            }
        }
    }
}
struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: exclusively owns the OpenProcess handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn version() -> OsVersion {
    // Unlike desktop environment logging, this probe verifies manifest virtualization and
    // the native NTSTATUS. windows-version does not expose those diagnostic readings.
    // SAFETY: all buffers are initialized writable SDK structs; loaded module handles are borrowed.
    unsafe {
        let mut reported = OSVERSIONINFOW {
            dwOSVersionInfoSize: u32::try_from(size_of::<OSVERSIONINFOW>())
                .expect("SDK version struct size fits u32"),
            ..Default::default()
        };
        let reported = GetVersionExW(&raw mut reported).ok().map(|()| {
            [
                reported.dwMajorVersion,
                reported.dwMinorVersion,
                reported.dwBuildNumber,
            ]
        });
        let mut native = OSVERSIONINFOW {
            dwOSVersionInfoSize: u32::try_from(size_of::<OSVERSIONINFOW>())
                .expect("SDK version struct size fits u32"),
            ..Default::default()
        };
        let reading = GetModuleHandleW(w!("ntdll.dll"))
            .ok()
            .and_then(|module| GetProcAddress(module, windows::core::s!("RtlGetVersion")))
            .map(|function| {
                // SAFETY: exact ntdll export ABI from the locked Microsoft SDK's RtlGetVersion declaration.
                let call: unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32 =
                    std::mem::transmute(function);
                let status = call(&raw mut native);
                (
                    status,
                    [
                        native.dwMajorVersion,
                        native.dwMinorVersion,
                        native.dwBuildNumber,
                    ],
                )
            });
        let mut process = IMAGE_FILE_MACHINE(0);
        let mut machine = IMAGE_FILE_MACHINE(0);
        let arch = IsWow64Process2(
            GetCurrentProcess(),
            &raw mut process,
            Some(&raw mut machine),
        )
        .map_or(0, |()| machine.0);
        OsVersion::from_readings(manifest(), arch, reported, reading)
    }
}
fn manifest() -> bool {
    // SAFETY: immutable resource bytes in the current module remain valid until process exit.
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return false;
        };
        let resource = FindResourceW(
            Some(module),
            PCWSTR(std::ptr::without_provenance(1)),
            PCWSTR(std::ptr::without_provenance(24)),
        );
        if resource.0.is_null() {
            return false;
        }
        let size = SizeofResource(Some(module), resource) as usize;
        if size == 0 || size > 65536 {
            return false;
        }
        let Ok(loaded) = LoadResource(Some(module), resource) else {
            return false;
        };
        let pointer = LockResource(loaded);
        if pointer.is_null() {
            return false;
        }
        let bytes = std::slice::from_raw_parts(pointer.cast::<u8>(), size);
        manifest_supports_windows10(bytes)
    }
}
fn manifest_supports_windows10(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let Ok(document) = roxmltree::Document::parse(text.trim_end_matches('\0')) else {
        return false;
    };
    document.descendants().any(|node| {
        node.tag_name().name() == "supportedOS"
            && node.attribute("Id") == Some("{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}")
    })
}
fn class(hwnd: HWND) -> Option<Class> {
    let mut name = [0_u16; 256];
    // SAFETY: bounded writable buffer and borrowed window handle; no title/property payload is read.
    let size = unsafe { GetClassNameW(hwnd, &mut name) };
    let text = String::from_utf16(&name[..usize::try_from(size).ok()?]).ok()?;
    match text.as_str() {
        "Shell_TrayWnd" => Some(Class::Root),
        "Windows.UI.Composition.DesktopWindowContentBridge" => Some(Class::Bridge),
        "ReBarWindow32" => Some(Class::Rebar),
        "WorkerW" => Some(Class::Worker),
        "MSTaskSwWClass" => Some(Class::Switcher),
        "MSTaskListWClass" => Some(Class::TaskList),
        "Start" => Some(Class::Start),
        "TrayNotifyWnd" => Some(Class::Notify),
        _ => None,
    }
}
fn pid(hwnd: HWND) -> u32 {
    let mut pid = 0; // SAFETY: valid writable scalar; recycled handles are checked again after capture.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
    }
    pid
}
fn root_identity(hwnd: HWND) -> windows::core::Result<Identity> {
    // SAFETY: read-only process query; handle is owned by the local RAII guard.
    unsafe {
        let process_id = pid(hwnd);
        if !matches!(class(hwnd), Some(Class::Root)) || process_id == 0 {
            return Err(windows::core::Error::from_hresult(
                windows::Win32::Foundation::E_HANDLE,
            ));
        }
        let process = Process(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            process_id,
        )?);
        let mut image = vec![0_u16; 32768];
        let mut length = u32::try_from(image.len()).expect("bounded image buffer fits u32");
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(image.as_mut_ptr()),
            &raw mut length,
        )?;
        let mut directory = vec![0_u16; 32768];
        let count = GetWindowsDirectoryW(Some(&mut directory)) as usize;
        if count == 0 || count >= directory.len() {
            return Err(windows::core::Error::from_thread());
        }
        let expected = std::path::PathBuf::from(String::from_utf16_lossy(&directory[..count]))
            .join("explorer.exe");
        let actual = String::from_utf16_lossy(&image[..length as usize]);
        if !actual.eq_ignore_ascii_case(&expected.to_string_lossy()) {
            return Err(windows::core::Error::from_hresult(
                windows::Win32::Foundation::E_ACCESSDENIED,
            ));
        }
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        GetProcessTimes(
            process.0,
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        )?;
        Ok(Identity {
            hwnd: hwnd.0 as u64,
            pid: process_id,
            created_filetime: (u64::from(created.dwHighDateTime) << 32)
                | u64::from(created.dwLowDateTime),
        })
    }
}
fn rect(rect: RECT) -> Rect {
    Rect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}
fn read_window(hwnd: HWND, class: Class) -> windows::core::Result<Window> {
    // SAFETY: synchronous read-only geometry calls with initialized, correctly sized buffers.
    unsafe {
        let mut bounds = RECT::default();
        GetWindowRect(hwnd, &raw mut bounds)?;
        let mut client = RECT::default();
        GetClientRect(hwnd, &raw mut client)?;
        let mut points = [
            POINT {
                x: client.left,
                y: client.top,
            },
            POINT {
                x: client.right,
                y: client.bottom,
            },
        ];
        // A zero MapWindowPoints result can mean a valid zero translation; verify with GetLastError.
        windows::Win32::Foundation::SetLastError(windows::Win32::Foundation::WIN32_ERROR(0));
        let mapped = MapWindowPoints(Some(hwnd), None, &mut points);
        if mapped == 0 && windows::Win32::Foundation::GetLastError().0 != 0 {
            return Err(windows::core::Error::from_thread());
        }
        Ok(Window {
            class,
            hwnd: hwnd.0 as u64,
            parent: GetParent(hwnd).map_or(0, |parent| parent.0 as u64),
            pid: pid(hwnd),
            bounds: rect(bounds),
            client_screen: Rect {
                left: points[0].x,
                top: points[0].y,
                right: points[1].x,
                bottom: points[1].y,
            },
            dpi: GetDpiForWindow(hwnd),
            awareness: GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd)).0,
            visible: IsWindowVisible(hwnd).as_bool(),
        })
    }
}
fn snapshot() -> Win32Snapshot {
    let mut result = Win32Snapshot::default();
    // SAFETY: queries only the documented taskbar class and this thread's own DPI context.
    unsafe {
        result.coordinate_space_verified = AreDpiAwarenessContextsEqual(
            GetThreadDpiAwarenessContext(),
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
        .as_bool();
        if !result.coordinate_space_verified {
            result.failures.push(NativeFailure {
                stage: NativeStage::Coordinates,
                code: None,
            });
        }
        let root = match FindWindowW(w!("Shell_TrayWnd"), None) {
            Ok(root) => root,
            Err(error) => {
                result.failures.push(NativeFailure {
                    stage: NativeStage::FindRoot,
                    code: Some(error.code().0),
                });
                return result;
            }
        };
        let identity = match root_identity(root) {
            Ok(value) => value,
            Err(error) => {
                result.failures.push(NativeFailure {
                    stage: NativeStage::VerifyExplorer,
                    code: Some(error.code().0),
                });
                return result;
            }
        };
        result.identity = Some(identity);
        match read_window(root, Class::Root) {
            Ok(window) => result.windows.push(window),
            Err(error) => result.failures.push(NativeFailure {
                stage: NativeStage::Windows,
                code: Some(error.code().0),
            }),
        }
        let mut state = Enumeration {
            result: &mut result,
            pid: identity.pid,
            visited: 1,
        };
        let _ = EnumChildWindows(
            Some(root),
            Some(child),
            LPARAM((&raw mut state).cast::<()>() as isize),
        );
    }
    result
}
struct Enumeration<'a> {
    result: &'a mut Win32Snapshot,
    pid: u32,
    visited: usize,
}
unsafe extern "system" fn child(hwnd: HWND, data: LPARAM) -> BOOL {
    // SAFETY: EnumChildWindows synchronously receives the exclusive stack state created above.
    let state = unsafe { &mut *(data.0 as *mut Enumeration<'_>) };
    if state.visited >= WIN32_NODE_CAP {
        state.result.truncated = true;
        return BOOL(0);
    }
    state.visited += 1;
    if pid(hwnd) != state.pid {
        state.result.external_nodes += 1;
        return BOOL(1);
    }
    let Some(class) = class(hwnd) else {
        state.result.unknown_classes += 1;
        return BOOL(1);
    };
    match read_window(hwnd, class) {
        Ok(window) => state.result.windows.push(window),
        Err(error) => state.result.failures.push(NativeFailure {
            stage: NativeStage::Windows,
            code: Some(error.code().0),
        }),
    }
    BOOL(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_manifest_is_parsed_as_xml_instead_of_trusting_a_substring() {
        assert!(manifest_supports_windows10(include_bytes!(
            "../../../../../app.manifest"
        )));
        assert!(!manifest_supports_windows10(
            b"<!-- supportedOS {8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a} -->"
        ));
    }
}
