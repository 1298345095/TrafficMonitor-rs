use super::native::{Descriptor, wide, win};
use crate::windows_bindings::scm::{
    ChangeServiceConfig2W, ControlService, CreateServiceW, DeleteService, OpenSCManagerW,
    OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfigW, QueryServiceStatusEx, SC_ACTION,
    SC_ACTION_RESTART, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_CREATE_SERVICE,
    SC_STATUS_PROCESS_INFO, SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_CONFIG_FAILURE_ACTIONS,
    SERVICE_CONTROL_STOP, SERVICE_ERROR_NORMAL, SERVICE_FAILURE_ACTIONSW, SERVICE_QUERY_CONFIG,
    SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START, SERVICE_START_PENDING, SERVICE_STATUS,
    SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOP_PENDING, SERVICE_STOPPED,
    SERVICE_WIN32_OWN_PROCESS, SetServiceObjectSecurity, StartServiceW,
};
use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, ERROR_SERVICE_NEVER_STARTED, HANDLE},
    Security::{
        DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
        SECURITY_ATTRIBUTES, SetFileSecurityW,
    },
    Storage::FileSystem::{
        CreateDirectoryW, DELETE, FILE_ATTRIBUTE_REPARSE_POINT, GetFileAttributesW,
        INVALID_FILE_ATTRIBUTES,
    },
    System::Com::CoTaskMemFree,
    UI::Shell::{
        FOLDERID_ProgramData, FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    },
};
use windows_core::{GUID, Owned};
use windows_strings::{PCWSTR, w};

use super::SERVICE_NAME as NAME;

#[derive(Debug, Clone)]
pub struct ServiceLocation {
    pub executable: PathBuf,
    pub diagnostics: PathBuf,
}
impl ServiceLocation {
    /// Resolves OS machine folders independently of user environment variables.
    /// # Errors
    /// Returns a Windows known-folder error.
    pub fn resolve() -> io::Result<Self> {
        Ok(Self {
            executable: known_folder(&FOLDERID_ProgramFiles)?
                .join("TrafficMonitor-rs")
                .join("traffic-monitor-service.exe"),
            diagnostics: known_folder(&FOLDERID_ProgramData)?.join("TrafficMonitor-rs"),
        })
    }
    #[must_use]
    pub fn command_line(&self) -> String {
        format!("\"{}\" --service", self.executable.display())
    }
}
fn known_folder(id: &GUID) -> io::Result<PathBuf> {
    // SAFETY: known folder GUID is valid; free the returned COM allocation after copying.
    unsafe {
        let value = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(win)?;
        let result = value
            .to_string()
            .map(PathBuf::from)
            .map_err(io::Error::other);
        CoTaskMemFree(Some(value.0.cast()));
        result
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    Missing,
    /// Cleanly stopped or never started; ordinary requested activation is allowed.
    Stopped,
    /// Failed lifetime: SCM owns the configured recovery action and its delay.
    StoppedAfterFailure {
        windows_error: u32,
        service_error: u32,
    },
    Starting,
    Running {
        pid: u32,
    },
    Stopping,
    Other(u32),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAction {
    Install,
    Update,
    Start,
    Stop,
    Uninstall,
}

// Native metadata exposes SC_HANDLE as an opaque pointer. Keep the existing Owned
// lifetime and CloseServiceHandle policy behind this private, service-specific adapter.
#[derive(Clone, Copy)]
struct ServiceHandle {
    raw: SC_HANDLE,
}
impl ServiceHandle {
    /// # Safety
    /// Non-null input must be a uniquely owned `OpenSCManagerW`, `OpenServiceW` or `CreateServiceW`
    /// result. For null input, the creating thread's last error must describe that failure.
    unsafe fn own_created(raw: SC_HANDLE) -> io::Result<Owned<Self>> {
        if raw.is_null() {
            return Err(win(windows_result::Error::from_thread()));
        }
        // SAFETY: caller transfers its unique successful SCM handle exactly once.
        Ok(unsafe { Owned::new(Self { raw }) })
    }
}
impl windows_core::Free for ServiceHandle {
    unsafe fn free(&mut self) {
        // SAFETY: Owned invokes this once for this uniquely owned, non-null SCM handle.
        let _ = unsafe { crate::windows_bindings::scm::CloseServiceHandle(self.raw) };
    }
}

fn manager(access: u32) -> io::Result<Owned<ServiceHandle>> {
    // SAFETY: null machine/database select the local SCM; a successful result is uniquely owned.
    unsafe { ServiceHandle::own_created(OpenSCManagerW(None, None, access)) }
}
fn open(access: u32) -> io::Result<Owned<ServiceHandle>> {
    let scm = manager(SC_MANAGER_CONNECT.cast_unsigned())?;
    // SAFETY: live SCM handle and static service name; a successful result is uniquely owned.
    unsafe { ServiceHandle::own_created(OpenServiceW(scm.raw, NAME, access)) }
}
fn status(service: &Owned<ServiceHandle>) -> io::Result<ServiceState> {
    let mut value = SERVICE_STATUS_PROCESS::default();
    let mut needed = 0;
    // SAFETY: the aligned native status and explicit byte count cover the writable buffer.
    unsafe {
        QueryServiceStatusEx(
            service.raw,
            SC_STATUS_PROCESS_INFO,
            Some((&raw mut value).cast()),
            u32::try_from(size_of::<SERVICE_STATUS_PROCESS>())
                .expect("native service status fits u32"),
            &raw mut needed,
        )
    }
    .ok()
    .map_err(win)?;
    Ok(decode_status(&value))
}
fn decode_status(value: &SERVICE_STATUS_PROCESS) -> ServiceState {
    match value.dwCurrentState.cast_signed() {
        SERVICE_STOPPED
            if value.dwWin32ExitCode != 0
                && value.dwWin32ExitCode != ERROR_SERVICE_NEVER_STARTED.0 =>
        {
            ServiceState::StoppedAfterFailure {
                windows_error: value.dwWin32ExitCode,
                service_error: value.dwServiceSpecificExitCode,
            }
        }
        SERVICE_STOPPED => ServiceState::Stopped,
        SERVICE_START_PENDING => ServiceState::Starting,
        SERVICE_RUNNING => ServiceState::Running {
            pid: value.dwProcessId,
        },
        SERVICE_STOP_PENDING => ServiceState::Stopping,
        value => ServiceState::Other(value.cast_unsigned()),
    }
}
/// Reads actual SCM state, without starting or installing anything.
/// # Errors
/// Returns access or SCM errors; missing service is a normal state.
pub fn query() -> io::Result<ServiceState> {
    match open(SERVICE_QUERY_STATUS.cast_unsigned()) {
        Ok(service) => status(&service),
        Err(error) if error.raw_os_error() == Some(1060) => Ok(ServiceState::Missing),
        Err(error) => Err(error),
    }
}

/// Performs an explicit local service management operation. Install/update/uninstall need elevation.
/// # Errors
/// Returns native permission, filesystem, configuration, or bounded stop timeout errors.
pub fn manage(action: ServiceAction) -> io::Result<()> {
    let result = (|| match action {
        ServiceAction::Install => install(),
        ServiceAction::Update => update(),
        ServiceAction::Start => {
            let service = open((SERVICE_START | SERVICE_QUERY_CONFIG).cast_unsigned())?;
            verify_registration(&service)?;
            // SAFETY: verified application service; no arguments accepted from external input.
            unsafe { StartServiceW(service.raw, 0, None) }
                .ok()
                .map_err(win)
        }
        ServiceAction::Stop => {
            let service =
                open((SERVICE_STOP | SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG).cast_unsigned())?;
            verify_registration(&service)?;
            stop(&service)
        }
        ServiceAction::Uninstall => {
            let service = open(
                DELETE.0
                    | (SERVICE_STOP | SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG).cast_unsigned(),
            )?;
            verify_registration(&service)?;
            stop(&service)?;
            // SAFETY: removes only this verified service after it has stopped.
            unsafe { DeleteService(service.raw) }.ok().map_err(win)?;
            let location = ServiceLocation::resolve()?;
            // Keep machine diagnostic evidence; remove only our fixed executable.
            match std::fs::remove_file(&location.executable) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            }?;
            // Only remove the empty application installation directory, never user data or diagnostics.
            match std::fs::remove_dir(
                location
                    .executable
                    .parent()
                    .ok_or_else(|| io::Error::other("fixed service path has no parent"))?,
            ) {
                Ok(()) => Ok(()),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
                    ) =>
                {
                    Ok(())
                }
                Err(error) => Err(error),
            }
        }
    })();
    if matches!(
        action,
        ServiceAction::Install | ServiceAction::Update | ServiceAction::Uninstall
    ) {
        // Elevated helper errors otherwise disappear with its hidden console. Retain the exact stage
        // and rollback result beside service diagnostics; desktop users do not need write access here.
        if let Some(location) = ServiceLocation::resolve()
            .ok()
            .filter(|location| location.diagnostics.join("logs").is_dir())
        {
            let _ = record_maintenance(&location.diagnostics, action, &result, &query());
        }
    }
    result
}

fn record_maintenance(
    machine_root: &Path,
    action: ServiceAction,
    result: &io::Result<()>,
    state: &io::Result<ServiceState>,
) -> io::Result<()> {
    let mut log = crate::diagnostics::RunLog::start_maintenance(machine_root)?;
    let _diagnostics = log.enter();
    let details = format!("action={action:?} result={result:?} actual_state={state:?}");
    log.record(crate::diagnostics::Event {
        level: if result.is_ok() {
            crate::diagnostics::Level::Info
        } else {
            crate::diagnostics::Level::Error
        },
        module: "maintenance",
        operation: "maintenance",
        result: if result.is_ok() {
            "completed"
        } else {
            "failed"
        },
        windows_error: result.as_ref().err().and_then(io::Error::raw_os_error),
        details: &details,
    })?;
    log.normal_exit()
}
fn record_recovery_policy(machine_root: &Path, result: &io::Result<()>) -> io::Result<()> {
    let mut log = crate::diagnostics::RunLog::start_maintenance(machine_root)?;
    let _diagnostics = log.enter();
    log.record(crate::diagnostics::Event {
        level: if result.is_ok() { crate::diagnostics::Level::Info } else { crate::diagnostics::Level::Error },
        module: "maintenance", operation: "recovery_policy",
        result: if result.is_ok() { "applied" } else { "failed" },
        windows_error: result.as_ref().err().and_then(io::Error::raw_os_error),
        details: if result.is_ok() {
            "service=TrafficMonitorRsCollector; restart_delays_ms=[2000,10000,60000]; last_action_repeats=true; retained_on_binary_rollback=true"
        } else {
            "service=TrafficMonitorRsCollector; requested_restart_delays_ms=[2000,10000,60000]; policy_update_not_confirmed=true"
        },
    })?;
    log.normal_exit()
}
fn stop(service: &Owned<ServiceHandle>) -> io::Result<()> {
    let state = status(service)?;
    if matches!(
        state,
        ServiceState::Stopped | ServiceState::StoppedAfterFailure { .. }
    ) {
        return Ok(());
    }
    let mut value = SERVICE_STATUS::default();
    // SAFETY: application service handle and writable output; no other service can be selected.
    if state != ServiceState::Stopping {
        unsafe {
            ControlService(
                service.raw,
                SERVICE_CONTROL_STOP.cast_unsigned(),
                &raw mut value,
            )
        }
        .ok()
        .map_err(win)?;
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if matches!(
            status(service)?,
            ServiceState::Stopped | ServiceState::StoppedAfterFailure { .. }
        ) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "collector did not stop within 15 seconds",
    ))
}
fn verify_registration(service: &Owned<ServiceHandle>) -> io::Result<()> {
    let mut needed = 0;
    // SAFETY: first call only measures the variable-length configuration buffer.
    let _ = unsafe { QueryServiceConfigW(service.raw, None, 0, &raw mut needed) };
    if needed == 0 || needed > 65536 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid SCM configuration size",
        ));
    }
    let mut storage = vec![0_u64; (needed as usize).div_ceil(8)];
    let pointer = storage.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    // SAFETY: aligned storage covers the native config and all embedded strings until copied.
    unsafe { QueryServiceConfigW(service.raw, Some(pointer), needed, &raw mut needed) }
        .ok()
        .map_err(win)?;
    // SAFETY: successful SCM query initialized the struct and its buffer-owned terminated strings.
    let command = unsafe { (*pointer).lpBinaryPathName.to_string() }.map_err(io::Error::other)?;
    if command != ServiceLocation::resolve()?.command_line() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "service name belongs to a different executable",
        ));
    }
    Ok(())
}
fn secured_directory(path: &Path) -> io::Result<Owned<HANDLE>> {
    use windows::Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Authorization::{ConvertSidToStringSidW, GetSecurityInfo, SE_FILE_OBJECT},
        Storage::FileSystem::{
            CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
            FILE_SHARE_WRITE, OPEN_EXISTING, READ_CONTROL,
        },
    };
    let descriptor =
        Descriptor::new("O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FRFX;;;BU)")?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: descriptor.0.0,
        bInheritHandle: false.into(),
    };
    reject_reparse_ancestors(path)?;
    let name = wide(&path.to_string_lossy());
    // SAFETY: fixed path and descriptor remain live; the new directory has a protected DACL from creation.
    match unsafe { CreateDirectoryW(PCWSTR(name.as_ptr()), Some(&raw const attributes)) } {
        Ok(()) => {}
        Err(error) if error.code() == ERROR_ALREADY_EXISTS.to_hresult() => {}
        Err(error) => return Err(win(error)),
    }
    reject_reparse_ancestors(path)?;
    // Hold the directory without delete sharing throughout installation, preventing rename substitution.
    // SAFETY: fixed directory path, no asynchronous operation or inherited handle.
    let directory = unsafe {
        Owned::new(
            CreateFileW(
                PCWSTR(name.as_ptr()),
                READ_CONTROL.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                None,
            )
            .map_err(win)?,
        )
    };
    let mut owner = windows::Win32::Security::PSID::default();
    let mut security = windows::Win32::Security::PSECURITY_DESCRIPTOR::default();
    // SAFETY: output SID points inside the returned LocalFree-owned descriptor.
    unsafe {
        GetSecurityInfo(
            *directory,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut security),
        )
    }
    .ok()
    .map_err(win)?;
    let security = Descriptor(security);
    let mut owner_text = windows_strings::PWSTR::null();
    // SAFETY: descriptor keeps SID live; the converted SID string is copied then freed.
    unsafe { ConvertSidToStringSidW(owner, &raw mut owner_text) }.map_err(win)?;
    let owner_value = unsafe { owner_text.to_string() }.map_err(io::Error::other);
    // SAFETY: ConvertSidToStringSidW allocated this string with LocalAlloc.
    unsafe {
        LocalFree(Some(HLOCAL(owner_text.0.cast())));
    }
    drop(security);
    if !matches!(owner_value?.as_str(), "S-1-5-18" | "S-1-5-32-544") {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "existing service directory is not owned by SYSTEM or Administrators",
        ));
    }
    // SAFETY: applies administrator ownership and protected ACL to the fixed machine directory.
    unsafe {
        SetFileSecurityW(
            PCWSTR(name.as_ptr()),
            OWNER_SECURITY_INFORMATION
                | DACL_SECURITY_INFORMATION
                | PROTECTED_DACL_SECURITY_INFORMATION,
            descriptor.0,
        )
    }
    .ok()
    .map_err(win)?;
    Ok(directory)
}
fn reject_reparse_ancestors(path: &Path) -> io::Result<()> {
    for ancestor in path.ancestors() {
        if ancestor.as_os_str().is_empty() {
            continue;
        }
        let name = wide(&ancestor.to_string_lossy());
        // SAFETY: terminated path, read-only attribute lookup.
        let attributes = unsafe { GetFileAttributesW(PCWSTR(name.as_ptr())) };
        if attributes == INVALID_FILE_ATTRIBUTES {
            let error = win(windows_result::Error::from_thread());
            if error.kind() == io::ErrorKind::NotFound {
                continue;
            }
            return Err(error);
        }
        if attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "service paths must not contain reparse points",
            ));
        }
    }
    Ok(())
}
fn install() -> io::Result<()> {
    // Acquire permission before creating files, so ordinary invocation has no machine side effects.
    let scm = manager((SC_MANAGER_CREATE_SERVICE | SC_MANAGER_CONNECT).cast_unsigned())?;
    let location = ServiceLocation::resolve()?;
    if query()? != ServiceState::Missing {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "collector is installed; use the explicit update operation",
        ));
    }
    let directory = location
        .executable
        .parent()
        .expect("fixed executable parent");
    let _program_directory = secured_directory(directory)?;
    let _machine_directory = secured_directory(&location.diagnostics)?;
    let _log_directory = secured_directory(&location.diagnostics.join("logs"))?;
    let _crash_directory = secured_directory(&location.diagnostics.join("crashes"))?;
    reject_reparse_ancestors(&location.executable)?;
    // create_new avoids following a pre-existing executable or hardlink during elevated copying.
    let mut source = std::fs::File::open(std::env::current_exe()?)?;
    let mut destination = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&location.executable)?;
    let copied = std::io::copy(&mut source, &mut destination).and_then(|_| destination.sync_all());
    drop(destination);
    if let Err(error) = copied {
        let _ = std::fs::remove_file(&location.executable);
        return Err(error);
    }
    let command = wide(&location.command_line());
    // SAFETY: fixed, quoted binary path; LocalSystem default; service cannot interact with desktop.
    let service = unsafe {
        ServiceHandle::own_created(CreateServiceW(
            scm.raw,
            NAME,
            w!("TrafficMonitor Rust Collection"),
            SERVICE_ALL_ACCESS.cast_unsigned(),
            SERVICE_WIN32_OWN_PROCESS.cast_unsigned(),
            SERVICE_AUTO_START.cast_unsigned(),
            SERVICE_ERROR_NORMAL.cast_unsigned(),
            PCWSTR(command.as_ptr()),
            None,
            None,
            None,
            None,
            None,
        ))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&location.executable);
        })?
    };
    let configured = configure(&service);
    if configured.is_err() {
        // SAFETY: rollback only the service just created by this invocation.
        let _ = unsafe { DeleteService(service.raw) };
        let _ = std::fs::remove_file(location.executable);
    }
    configured
}

fn update() -> io::Result<()> {
    // The permission check precedes staging, so ordinary direct invocation cannot modify machine files.
    let service = open(SERVICE_ALL_ACCESS.cast_unsigned())?;
    verify_registration(&service)?;
    let running = match status(&service)? {
        ServiceState::Running { .. } => true,
        ServiceState::Stopped | ServiceState::StoppedAfterFailure { .. } => false,
        state => {
            return Err(io::Error::other(format!(
                "cannot update a service in transitional state {state:?}; refresh and retry"
            )));
        }
    };
    let location = ServiceLocation::resolve()?;
    let _directory = secured_directory(
        location
            .executable
            .parent()
            .expect("fixed executable parent"),
    )?;
    reject_reparse_ancestors(&location.executable)?;
    // Older registered versions used a repeated two-second failure action. Migrate the
    // installed service's policy before replacing its binary, with existing update consent.
    // A later binary rollback deliberately retains this safer bounded restart policy.
    configure_recovery(&service)?;
    update_binary(
        &std::env::current_exe()?,
        &location.executable,
        running,
        || stop(&service),
        || start_and_wait(&service),
    )
}

fn start_and_wait(service: &Owned<ServiceHandle>) -> io::Result<()> {
    // SAFETY: verified application service; no external service arguments are accepted.
    unsafe { StartServiceW(service.raw, 0, None) }
        .ok()
        .map_err(win)?;
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        match status(service)? {
            ServiceState::Running { .. } => return Ok(()),
            ServiceState::Starting => std::thread::sleep(Duration::from_millis(100)),
            state => {
                return Err(io::Error::other(format!(
                    "collector failed to start; actual state {state:?}"
                )));
            }
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "collector did not reach Running within 15 seconds",
    ))
}

// The transaction owns only its two unique sibling files. The previous EXE is kept if recovery fails.
fn update_binary(
    source: &Path,
    installed: &Path,
    running: bool,
    stop_service: impl Fn() -> io::Result<()>,
    start_service: impl Fn() -> io::Result<()>,
) -> io::Result<()> {
    let suffix = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos()
    );
    let staged = installed.with_file_name(format!("service-new-{suffix}.exe"));
    let backup = installed.with_file_name(format!("service-previous-{suffix}.exe"));
    let mut destination = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)?;
    let result = (|| {
        let mut input = std::fs::File::open(source)?;
        std::io::copy(&mut input, &mut destination)?;
        destination.sync_all()
    })();
    drop(destination);
    let result = result.and_then(|()| stop_service());
    if let Err(error) = result {
        let _ = std::fs::remove_file(&staged);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(installed, &backup) {
        let _ = std::fs::remove_file(&staged);
        let recovery = if running { start_service() } else { Ok(()) };
        return Err(io::Error::other(format!(
            "update could not preserve previous binary: {error}; restart previous build: {recovery:?}"
        )));
    }
    let replace = std::fs::rename(&staged, installed);
    let candidate_installed = replace.is_ok();
    let result = replace.and_then(|()| if running { start_service() } else { Ok(()) });
    if let Err(error) = result {
        let recovery = (|| {
            if candidate_installed {
                stop_service()?;
                std::fs::rename(installed, &staged)?;
            }
            std::fs::rename(&backup, installed)?;
            if running {
                start_service()?;
            }
            Ok::<(), io::Error>(())
        })();
        let _ = std::fs::remove_file(&staged);
        return Err(io::Error::other(format!(
            "update failed: {error}; restore previous build: {recovery:?}; retained backup if recovery failed: {}",
            backup.display()
        )));
    }
    std::fs::remove_file(backup)
}
fn configure(service: &Owned<ServiceHandle>) -> io::Result<()> {
    let descriptor = Descriptor::new("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;CCLCSWRPWPLOCRRC;;;IU)")?;
    // SAFETY: live owned service and valid descriptor; IU gets query/start/stop, never reconfiguration.
    unsafe { SetServiceObjectSecurity(service.raw, DACL_SECURITY_INFORMATION.0, descriptor.0.0) }
        .ok()
        .map_err(win)?;
    configure_recovery(service)
}

fn configure_recovery(service: &Owned<ServiceHandle>) -> io::Result<()> {
    let mut actions = [2000, 10_000, 60_000].map(|delay| SC_ACTION {
        Type: SC_ACTION_RESTART,
        Delay: delay,
    });
    let mut recovery = SERVICE_FAILURE_ACTIONSW {
        dwResetPeriod: 86400,
        cActions: 3,
        lpsaActions: actions.as_mut_ptr(),
        ..Default::default()
    };
    // SAFETY: SCM copies the descriptor and action array synchronously.
    let result = unsafe {
        ChangeServiceConfig2W(
            service.raw,
            SERVICE_CONFIG_FAILURE_ACTIONS.cast_unsigned(),
            Some((&raw mut recovery).cast()),
        )
    }
    .ok()
    .map_err(win);
    if let Ok(location) = ServiceLocation::resolve() {
        let _ = record_recovery_policy(&location.diagnostics, &result);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_service_status_preserves_unknown_unsigned_states() {
        for state in [0, 0x8000_0000, u32::MAX] {
            let status = SERVICE_STATUS_PROCESS {
                dwCurrentState: state,
                ..Default::default()
            };
            assert_eq!(decode_status(&status), ServiceState::Other(state));
        }
    }

    #[test]
    fn generated_null_service_handle_keeps_the_creating_threads_error() {
        use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, SetLastError};
        // SAFETY: this fixture sets only its thread's last error and passes no owned handle.
        let error = unsafe {
            SetLastError(ERROR_ACCESS_DENIED);
            ServiceHandle::own_created(std::ptr::null_mut())
                .err()
                .unwrap()
        };
        assert_eq!(
            error.raw_os_error(),
            Some(ERROR_ACCESS_DENIED.0.cast_signed())
        );
    }

    #[test]
    fn native_stopped_status_preserves_failure_and_initial_activation_boundary() {
        for code in [0, ERROR_SERVICE_NEVER_STARTED.0] {
            let status = SERVICE_STATUS_PROCESS {
                dwCurrentState: SERVICE_STOPPED.cast_unsigned(),
                dwWin32ExitCode: code,
                ..Default::default()
            };
            assert_eq!(decode_status(&status), ServiceState::Stopped);
        }
        for (windows_error, service_error) in [(1067, 0), (1066, 42)] {
            let status = SERVICE_STATUS_PROCESS {
                dwCurrentState: SERVICE_STOPPED.cast_unsigned(),
                dwWin32ExitCode: windows_error,
                dwServiceSpecificExitCode: service_error,
                ..Default::default()
            };
            assert_eq!(
                decode_status(&status),
                ServiceState::StoppedAfterFailure {
                    windows_error,
                    service_error
                }
            );
        }
    }

    #[test]
    fn successful_and_failed_maintenance_preserve_the_live_collector_marker() {
        let directory = std::env::temp_dir().join(format!(
            "traffic-monitor-maintenance-marker-{}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let collector = crate::diagnostics::RunLog::start_service(&directory).unwrap();
        let marker = directory.join("last-service-run");
        let original = std::fs::read(&marker).unwrap();
        let collector_id = collector.run_id().to_owned();
        for result in [Ok(()), Err(io::Error::from_raw_os_error(1053))] {
            record_recovery_policy(&directory, &result).unwrap();
            record_maintenance(
                &directory,
                ServiceAction::Update,
                &result,
                &Ok(ServiceState::Running { pid: 42 }),
            )
            .unwrap();
            assert_eq!(std::fs::read(&marker).unwrap(), original);
            assert!(
                std::fs::read_to_string(directory.join("last-maintenance-run"))
                    .unwrap()
                    .starts_with("normal ")
            );
        }
        let records: Vec<_> = std::fs::read_dir(directory.join("logs"))
            .unwrap()
            .map(Result::unwrap)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("maintenance-")
            })
            .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
            .collect();
        assert_eq!(records.len(), 4);
        assert!(
            records
                .iter()
                .any(|text| text.contains("operation=recovery_policy")
                    && text.contains("result=applied")
                    && text.contains("restart_delays_ms=[2000,10000,60000]")
                    && text.contains("retained_on_binary_rollback=true"))
        );
        assert!(
            records
                .iter()
                .any(|text| text.contains("operation=recovery_policy")
                    && text.contains("result=failed windows_error=1053"))
        );
        assert!(records.iter().any(
            |text| text.contains("module=maintenance operation=maintenance")
                && text.contains("result=completed")
        ));
        assert!(records.iter().any(
            |text| text.contains("module=maintenance operation=maintenance")
                && text.contains("result=failed windows_error=1053")
        ));
        assert!(
            records
                .iter()
                .all(|text| !text.contains("operation=previous_exit"))
        );
        // No collector normal exit was recorded: maintenance must not hide this observation.
        drop(collector);
        let mut reopened = crate::diagnostics::RunLog::start_service(&directory).unwrap();
        assert_eq!(
            reopened.previous_unfinished_run(),
            Some(collector_id.as_str())
        );
        reopened.normal_exit().unwrap();
        drop(reopened);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_new_service_start_restores_the_previous_binary_and_restarts_it() {
        let directory =
            std::env::temp_dir().join(format!("traffic-monitor-update-{}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        let installed = directory.join("service.exe");
        let source = directory.join("package.exe");
        std::fs::write(&installed, b"previous build").unwrap();
        std::fs::write(&source, b"new build").unwrap();
        let starts = std::cell::Cell::new(0);
        let result = update_binary(
            &source,
            &installed,
            true,
            || Ok(()),
            || {
                starts.set(starts.get() + 1);
                if starts.get() == 1 {
                    assert_eq!(std::fs::read(&installed).unwrap(), b"new build");
                    Err(io::Error::from_raw_os_error(1053))
                } else {
                    assert_eq!(std::fs::read(&installed).unwrap(), b"previous build");
                    Ok(())
                }
            },
        );
        assert!(result.is_err());
        assert_eq!(starts.get(), 2);
        assert_eq!(std::fs::read(&installed).unwrap(), b"previous build");
        assert_eq!(std::fs::read(&source).unwrap(), b"new build");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
        std::fs::remove_file(installed).unwrap();
        std::fs::remove_file(source).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn stopped_service_update_replaces_only_its_executable_without_starting_it() {
        let directory = std::env::temp_dir().join(format!(
            "traffic-monitor-update-stopped-{}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let installed = directory.join("service.exe");
        let source = directory.join("package.exe");
        let history = directory.join("history.dat");
        std::fs::write(&installed, b"previous build").unwrap();
        std::fs::write(&source, b"new build").unwrap();
        std::fs::write(&history, b"user history must survive").unwrap();
        update_binary(
            &source,
            &installed,
            false,
            || Ok(()),
            || panic!("stopped service must stay stopped"),
        )
        .unwrap();
        assert_eq!(std::fs::read(&installed).unwrap(), b"new build");
        assert_eq!(
            std::fs::read(&history).unwrap(),
            b"user history must survive"
        );
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 3);
        for path in [installed, source, history] {
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn stop_failure_keeps_installed_binary_and_does_not_start_or_leave_staged_files() {
        let directory = std::env::temp_dir().join(format!(
            "traffic-monitor-update-stop-failed-{}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let installed = directory.join("service.exe");
        let source = directory.join("package.exe");
        std::fs::write(&installed, b"previous build").unwrap();
        std::fs::write(&source, b"new build").unwrap();
        let error = update_binary(
            &source,
            &installed,
            true,
            || Err(io::Error::from_raw_os_error(5)),
            || panic!("must not restart after failing to stop"),
        )
        .unwrap_err();
        assert_eq!(error.raw_os_error(), Some(5));
        assert_eq!(std::fs::read(&installed).unwrap(), b"previous build");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
        std::fs::remove_file(installed).unwrap();
        std::fs::remove_file(source).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}
