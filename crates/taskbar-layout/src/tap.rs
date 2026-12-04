#![allow(
    clippy::inline_always,
    reason = "generated windows-core COM implementation"
)]
use crate::{bindings::IXamlDiagnostics, protocol::Attach, session::Session};
use std::{
    ffi::c_void,
    sync::{Arc, Mutex},
};
use windows::Win32::{
    Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, S_FALSE},
    System::{
        Com::{IClassFactory, IClassFactory_Impl},
        LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN,
            GetModuleHandleExW,
        },
        Ole::{IObjectWithSite, IObjectWithSite_Impl},
        Threading::GetCurrentProcessId,
    },
};
use windows_core::{AgileReference, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};
use windows_strings::PCWSTR;

pub const TAP_CLASS: GUID = GUID::from_u128(0x398acc76_c26f_45dc_a4f8_7d686d8442e6);

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        result: *mut *mut c_void,
    ) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        if iid.is_null() || result.is_null() {
            return Err(E_POINTER.into());
        }
        let object: IObjectWithSite = Tap {
            session: Mutex::new(None),
            site: Mutex::new(None),
        }
        .into();
        // SAFETY: the COM caller supplies writable output and a valid IID; query transfers a ref.
        unsafe { object.query(iid, result).ok() }
    }
    fn LockServer(&self, _: windows_core::BOOL) -> Result<()> {
        Ok(())
    }
}

#[implement(IObjectWithSite)]
struct Tap {
    session: Mutex<Option<Arc<Session>>>,
    site: Mutex<Option<AgileReference<IUnknown>>>,
}

impl IObjectWithSite_Impl for Tap_Impl {
    fn SetSite(&self, site: Ref<IUnknown>) -> Result<()> {
        let Some(site) = site.as_ref() else {
            if let Some(session) = self.session.lock().map_err(|_| E_FAIL)?.take() {
                session.detach();
            }
            *self.site.lock().map_err(|_| E_FAIL)? = None;
            return Ok(());
        };
        let diagnostics: IXamlDiagnostics = site.cast()?;
        // SAFETY: XAML supplies its live diagnostics site during SetSite on a COM UI thread.
        let initialization = unsafe { diagnostics.GetInitializationData()? };
        let attach: Attach =
            serde_json::from_str(&initialization.display().to_string()).map_err(|_| E_FAIL)?;
        // SAFETY: a read-only process identity query; the explicit request must target this process.
        if attach.process_id != unsafe { GetCurrentProcessId() } {
            return Err(E_FAIL.into());
        }
        // Pin the TAP's code while XAML may call its COM vtables or native UI window procedures.
        let mut module = windows::Win32::Foundation::HMODULE::default();
        // SAFETY: this function address is inside the currently loaded module. PIN lasts to exit.
        unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                PCWSTR((DllGetClassObject as *const ()).cast::<u16>()),
                &raw mut module,
            )?;
        }
        let session = Session::connect(site, &attach)?;
        *self.site.lock().map_err(|_| E_FAIL)? = Some(AgileReference::new(site)?);
        *self.session.lock().map_err(|_| E_FAIL)? = Some(session);
        Ok(())
    }

    fn GetSite(&self, iid: *const GUID, result: *mut *mut c_void) -> Result<()> {
        if iid.is_null() || result.is_null() {
            return Err(E_POINTER.into());
        }
        let site = self
            .site
            .lock()
            .map_err(|_| E_FAIL)?
            .as_ref()
            .ok_or(E_FAIL)?
            .resolve()?;
        // SAFETY: the caller supplies a valid requested interface and writable COM output.
        unsafe { site.query(iid, result).ok() }
    }
}

/// # Safety
/// COM supplies valid class/IID pointers and writable interface output storage.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    class: *const GUID,
    iid: *const GUID,
    result: *mut *mut c_void,
) -> HRESULT {
    if class.is_null() || iid.is_null() || result.is_null() {
        return E_POINTER;
    }
    // SAFETY: the COM loader supplies valid pointers after the null checks.
    unsafe {
        *result = std::ptr::null_mut();
    }
    // SAFETY: class is the loader's live CLSID argument.
    if unsafe { *class } != TAP_CLASS {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory.into();
    // SAFETY: query transfers a factory reference to the loader's writable result.
    unsafe { factory.query(iid, result) }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
