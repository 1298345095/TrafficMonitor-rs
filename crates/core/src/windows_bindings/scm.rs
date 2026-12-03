#[inline]
pub unsafe fn ChangeServiceConfig2W(
    hservice: SC_HANDLE,
    dwinfolevel: DWORD,
    lpinfo: Option<LPVOID>,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn ChangeServiceConfig2W(hservice : SC_HANDLE, dwinfolevel : DWORD, lpinfo : LPVOID) -> windows_core::BOOL);
    unsafe {
        ChangeServiceConfig2W(
            hservice,
            dwinfolevel,
            lpinfo.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
#[inline]
pub unsafe fn CloseServiceHandle(hscobject: SC_HANDLE) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn CloseServiceHandle(hscobject : SC_HANDLE) -> windows_core::BOOL);
    unsafe { CloseServiceHandle(hscobject) }
}
#[inline]
pub unsafe fn ControlService(
    hservice: SC_HANDLE,
    dwcontrol: DWORD,
    lpservicestatus: LPSERVICE_STATUS,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn ControlService(hservice : SC_HANDLE, dwcontrol : DWORD, lpservicestatus : LPSERVICE_STATUS) -> windows_core::BOOL);
    unsafe { ControlService(hservice, dwcontrol, lpservicestatus as _) }
}
#[must_use]
#[inline]
pub unsafe fn CreateServiceW<P1, P2, P7, P8, P10, P11, P12>(
    hscmanager: SC_HANDLE,
    lpservicename: P1,
    lpdisplayname: P2,
    dwdesiredaccess: DWORD,
    dwservicetype: DWORD,
    dwstarttype: DWORD,
    dwerrorcontrol: DWORD,
    lpbinarypathname: P7,
    lploadordergroup: P8,
    lpdwtagid: Option<LPDWORD>,
    lpdependencies: P10,
    lpservicestartname: P11,
    lppassword: P12,
) -> SC_HANDLE
where
    P1: windows_core::Param<windows_core::PCWSTR>,
    P2: windows_core::Param<windows_core::PCWSTR>,
    P7: windows_core::Param<windows_core::PCWSTR>,
    P8: windows_core::Param<windows_core::PCWSTR>,
    P10: windows_core::Param<windows_core::PCWSTR>,
    P11: windows_core::Param<windows_core::PCWSTR>,
    P12: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("advapi32.dll" "system" fn CreateServiceW(hscmanager : SC_HANDLE, lpservicename : windows_core::PCWSTR, lpdisplayname : windows_core::PCWSTR, dwdesiredaccess : DWORD, dwservicetype : DWORD, dwstarttype : DWORD, dwerrorcontrol : DWORD, lpbinarypathname : windows_core::PCWSTR, lploadordergroup : windows_core::PCWSTR, lpdwtagid : LPDWORD, lpdependencies : windows_core::PCWSTR, lpservicestartname : windows_core::PCWSTR, lppassword : windows_core::PCWSTR) -> SC_HANDLE);
    unsafe {
        CreateServiceW(
            hscmanager,
            lpservicename.param().abi(),
            lpdisplayname.param().abi(),
            dwdesiredaccess,
            dwservicetype,
            dwstarttype,
            dwerrorcontrol,
            lpbinarypathname.param().abi(),
            lploadordergroup.param().abi(),
            lpdwtagid.unwrap_or(core::mem::zeroed()) as _,
            lpdependencies.param().abi(),
            lpservicestartname.param().abi(),
            lppassword.param().abi(),
        )
    }
}
#[inline]
pub unsafe fn DeleteService(hservice: SC_HANDLE) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn DeleteService(hservice : SC_HANDLE) -> windows_core::BOOL);
    unsafe { DeleteService(hservice) }
}
#[must_use]
#[inline]
pub unsafe fn OpenSCManagerW<P0, P1>(
    lpmachinename: P0,
    lpdatabasename: P1,
    dwdesiredaccess: DWORD,
) -> SC_HANDLE
where
    P0: windows_core::Param<windows_core::PCWSTR>,
    P1: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("advapi32.dll" "system" fn OpenSCManagerW(lpmachinename : windows_core::PCWSTR, lpdatabasename : windows_core::PCWSTR, dwdesiredaccess : DWORD) -> SC_HANDLE);
    unsafe {
        OpenSCManagerW(
            lpmachinename.param().abi(),
            lpdatabasename.param().abi(),
            dwdesiredaccess,
        )
    }
}
#[must_use]
#[inline]
pub unsafe fn OpenServiceW<P1>(
    hscmanager: SC_HANDLE,
    lpservicename: P1,
    dwdesiredaccess: DWORD,
) -> SC_HANDLE
where
    P1: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("advapi32.dll" "system" fn OpenServiceW(hscmanager : SC_HANDLE, lpservicename : windows_core::PCWSTR, dwdesiredaccess : DWORD) -> SC_HANDLE);
    unsafe { OpenServiceW(hscmanager, lpservicename.param().abi(), dwdesiredaccess) }
}
#[inline]
pub unsafe fn QueryServiceConfigW(
    hservice: SC_HANDLE,
    lpserviceconfig: Option<LPQUERY_SERVICE_CONFIGW>,
    cbbufsize: DWORD,
    pcbbytesneeded: LPDWORD,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn QueryServiceConfigW(hservice : SC_HANDLE, lpserviceconfig : LPQUERY_SERVICE_CONFIGW, cbbufsize : DWORD, pcbbytesneeded : LPDWORD) -> windows_core::BOOL);
    unsafe {
        QueryServiceConfigW(
            hservice,
            lpserviceconfig.unwrap_or(core::mem::zeroed()) as _,
            cbbufsize,
            pcbbytesneeded as _,
        )
    }
}
#[inline]
pub unsafe fn QueryServiceStatusEx(
    hservice: SC_HANDLE,
    infolevel: SC_STATUS_TYPE,
    lpbuffer: Option<LPBYTE>,
    cbbufsize: DWORD,
    pcbbytesneeded: LPDWORD,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn QueryServiceStatusEx(hservice : SC_HANDLE, infolevel : SC_STATUS_TYPE, lpbuffer : LPBYTE, cbbufsize : DWORD, pcbbytesneeded : LPDWORD) -> windows_core::BOOL);
    unsafe {
        QueryServiceStatusEx(
            hservice,
            infolevel,
            lpbuffer.unwrap_or(core::mem::zeroed()) as _,
            cbbufsize,
            pcbbytesneeded as _,
        )
    }
}
#[must_use]
#[inline]
pub unsafe fn RegisterServiceCtrlHandlerExW<P0>(
    lpservicename: P0,
    lphandlerproc: LPHANDLER_FUNCTION_EX,
    lpcontext: Option<LPVOID>,
) -> SERVICE_STATUS_HANDLE
where
    P0: windows_core::Param<windows_core::PCWSTR>,
{
    windows_core::link!("advapi32.dll" "system" fn RegisterServiceCtrlHandlerExW(lpservicename : windows_core::PCWSTR, lphandlerproc : LPHANDLER_FUNCTION_EX, lpcontext : LPVOID) -> SERVICE_STATUS_HANDLE);
    unsafe {
        RegisterServiceCtrlHandlerExW(
            lpservicename.param().abi(),
            lphandlerproc,
            lpcontext.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
#[inline]
pub unsafe fn SetServiceObjectSecurity(
    hservice: SC_HANDLE,
    dwsecurityinformation: SECURITY_INFORMATION,
    lpsecuritydescriptor: PSECURITY_DESCRIPTOR,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn SetServiceObjectSecurity(hservice : SC_HANDLE, dwsecurityinformation : SECURITY_INFORMATION, lpsecuritydescriptor : PSECURITY_DESCRIPTOR) -> windows_core::BOOL);
    unsafe { SetServiceObjectSecurity(hservice, dwsecurityinformation, lpsecuritydescriptor) }
}
#[inline]
pub unsafe fn SetServiceStatus(
    hservicestatus: SERVICE_STATUS_HANDLE,
    lpservicestatus: LPSERVICE_STATUS,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn SetServiceStatus(hservicestatus : SERVICE_STATUS_HANDLE, lpservicestatus : LPSERVICE_STATUS) -> windows_core::BOOL);
    unsafe { SetServiceStatus(hservicestatus, lpservicestatus) }
}
#[inline]
pub unsafe fn StartServiceCtrlDispatcherW(
    lpservicestarttable: *const SERVICE_TABLE_ENTRYW,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn StartServiceCtrlDispatcherW(lpservicestarttable : *const SERVICE_TABLE_ENTRYW) -> windows_core::BOOL);
    unsafe { StartServiceCtrlDispatcherW(lpservicestarttable) }
}
#[inline]
pub unsafe fn StartServiceW(
    hservice: SC_HANDLE,
    dwnumserviceargs: DWORD,
    lpserviceargvectors: Option<*const windows_core::PCWSTR>,
) -> windows_core::BOOL {
    windows_core::link!("advapi32.dll" "system" fn StartServiceW(hservice : SC_HANDLE, dwnumserviceargs : DWORD, lpserviceargvectors : *const windows_core::PCWSTR) -> windows_core::BOOL);
    unsafe {
        StartServiceW(
            hservice,
            dwnumserviceargs,
            lpserviceargvectors.unwrap_or(core::mem::zeroed()) as _,
        )
    }
}
pub const DACL_SECURITY_INFORMATION: i32 = 4;
pub type DWORD = u32;
pub type LPBYTE = *mut u8;
pub type LPDWORD = *mut u32;
pub type LPHANDLER_FUNCTION_EX = Option<
    unsafe extern "system" fn(
        dwcontrol: DWORD,
        dweventtype: DWORD,
        lpeventdata: LPVOID,
        lpcontext: LPVOID,
    ) -> DWORD,
>;
pub type LPQUERY_SERVICE_CONFIGW = *mut QUERY_SERVICE_CONFIGW;
pub type LPSERVICE_MAIN_FUNCTIONW = Option<
    unsafe extern "system" fn(
        dwnumservicesargs: DWORD,
        lpserviceargvectors: *mut windows_core::PWSTR,
    ),
>;
pub type LPSERVICE_STATUS = *mut SERVICE_STATUS;
pub type LPVOID = *mut core::ffi::c_void;
pub type PSECURITY_DESCRIPTOR = *mut core::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct QUERY_SERVICE_CONFIGW {
    pub dwServiceType: DWORD,
    pub dwStartType: DWORD,
    pub dwErrorControl: DWORD,
    pub lpBinaryPathName: windows_core::PWSTR,
    pub lpLoadOrderGroup: windows_core::PWSTR,
    pub dwTagId: DWORD,
    pub lpDependencies: windows_core::PWSTR,
    pub lpServiceStartName: windows_core::PWSTR,
    pub lpDisplayName: windows_core::PWSTR,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SC_ACTION {
    pub Type: SC_ACTION_TYPE,
    pub Delay: DWORD,
}
pub const SC_ACTION_RESTART: SC_ACTION_TYPE = 1;
pub type SC_ACTION_TYPE = i32;
pub type SC_HANDLE = *mut SC_HANDLE__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SC_HANDLE__ {
    pub unused: i32,
}
pub const SC_MANAGER_CONNECT: i32 = 1;
pub const SC_MANAGER_CREATE_SERVICE: i32 = 2;
pub const SC_STATUS_PROCESS_INFO: SC_STATUS_TYPE = 0;
pub type SC_STATUS_TYPE = i32;
pub type SECURITY_INFORMATION = u32;
pub const SERVICE_ACCEPT_SHUTDOWN: i32 = 4;
pub const SERVICE_ACCEPT_STOP: i32 = 1;
pub const SERVICE_ALL_ACCESS: i32 = 983551;
pub const SERVICE_AUTO_START: i32 = 2;
pub const SERVICE_CONFIG_FAILURE_ACTIONS: i32 = 2;
pub const SERVICE_CONTROL_INTERROGATE: i32 = 4;
pub const SERVICE_CONTROL_SHUTDOWN: i32 = 5;
pub const SERVICE_CONTROL_STOP: i32 = 1;
pub const SERVICE_ERROR_NORMAL: i32 = 1;
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SERVICE_FAILURE_ACTIONSW {
    pub dwResetPeriod: DWORD,
    pub lpRebootMsg: windows_core::PWSTR,
    pub lpCommand: windows_core::PWSTR,
    pub cActions: DWORD,
    pub lpsaActions: *mut SC_ACTION,
}
impl Default for SERVICE_FAILURE_ACTIONSW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const SERVICE_QUERY_CONFIG: i32 = 1;
pub const SERVICE_QUERY_STATUS: i32 = 4;
pub const SERVICE_RUNNING: i32 = 4;
pub const SERVICE_START: i32 = 16;
pub const SERVICE_START_PENDING: i32 = 2;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SERVICE_STATUS {
    pub dwServiceType: DWORD,
    pub dwCurrentState: DWORD,
    pub dwControlsAccepted: DWORD,
    pub dwWin32ExitCode: DWORD,
    pub dwServiceSpecificExitCode: DWORD,
    pub dwCheckPoint: DWORD,
    pub dwWaitHint: DWORD,
}
pub type SERVICE_STATUS_HANDLE = *mut SERVICE_STATUS_HANDLE__;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SERVICE_STATUS_HANDLE__ {
    pub unused: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SERVICE_STATUS_PROCESS {
    pub dwServiceType: DWORD,
    pub dwCurrentState: DWORD,
    pub dwControlsAccepted: DWORD,
    pub dwWin32ExitCode: DWORD,
    pub dwServiceSpecificExitCode: DWORD,
    pub dwCheckPoint: DWORD,
    pub dwWaitHint: DWORD,
    pub dwProcessId: DWORD,
    pub dwServiceFlags: DWORD,
}
pub const SERVICE_STOP: i32 = 32;
pub const SERVICE_STOPPED: i32 = 1;
pub const SERVICE_STOP_PENDING: i32 = 3;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SERVICE_TABLE_ENTRYW {
    pub lpServiceName: windows_core::PWSTR,
    pub lpServiceProc: LPSERVICE_MAIN_FUNCTIONW,
}
pub const SERVICE_WIN32_OWN_PROCESS: i32 = 16;
