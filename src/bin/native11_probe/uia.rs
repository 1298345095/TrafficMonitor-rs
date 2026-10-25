//! All COM references are created, used, and released on the observer's windowless MTA.
#![allow(unsafe_code)]
use crate::{
    model::{Event, Failure, Identity, Limits, Node, Rect, Stage},
    walk::{self, Tree},
};
use std::{
    ffi::c_void,
    sync::{atomic::AtomicBool, mpsc::SyncSender},
};
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::Accessibility::{
            CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationTreeWalker,
        },
    },
    core::{HRESULT, Interface},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances the successful initialization on this same worker thread.
        unsafe {
            CoUninitialize();
        }
    }
}
pub(super) fn capture(
    identity: Identity,
    limits: Limits,
    sender: &SyncSender<Event>,
    cancel: &AtomicBool,
) {
    let mut stage = Stage::Initialize;
    let result = (|| -> windows::core::Result<()> {
        // New threads use the process DPI default, not the snapshot caller's override.
        // Enter before COM/UIA can create helper windows or query provider geometry.
        let dpi = super::DpiContext::enter();
        if !dpi.verified() {
            return Err(windows::core::Error::from_hresult(
                windows::Win32::Foundation::E_FAIL,
            ));
        }
        if sender.send(Event::CoordinateSpaceVerified).is_err() {
            return Ok(());
        }
        // SAFETY: called only on the fresh, windowless observer thread; no COM pointer escapes it.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let _apartment = Apartment;
            let automation: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            automation.SetConnectionTimeout(200)?;
            automation.SetTransactionTimeout(200)?;
            stage = Stage::ConnectRoot;
            if sender.send(Event::Stage(stage)).is_err() {
                return Ok(());
            }
            let root = automation.ElementFromHandle(HWND(identity.hwnd as *mut _))?;
            let tree = RawTree(automation.RawViewWalker()?);
            walk::walk(&tree, root, identity.pid, limits, sender, cancel);
        }
        Ok(())
    })();
    if let Err(error) = result {
        let _ = sender.send(Event::Error(Failure {
            stage,
            hresult: error.code().0,
        }));
    }
}
struct RawTree(IUIAutomationTreeWalker);
impl Tree for RawTree {
    type Element = IUIAutomationElement;
    fn properties(
        &self,
        node: &Self::Element,
        path: Vec<u16>,
        expected_pid: u32,
    ) -> Result<Option<Node>, i32> {
        // SAFETY: borrowed UIA interfaces belong to this MTA; only numeric allowlisted properties are queried.
        unsafe {
            (|| -> windows::core::Result<Option<Node>> {
                let pid = u32::try_from(node.CurrentProcessId()?).map_err(|_| {
                    windows::core::Error::from_hresult(windows::Win32::Foundation::E_INVALIDARG)
                })?;
                if pid != expected_pid {
                    return Ok(None);
                }
                let bounds = node.CurrentBoundingRectangle()?;
                Ok(Some(Node {
                    path,
                    pid,
                    role: node.CurrentControlType()?.0,
                    hwnd: node.CurrentNativeWindowHandle()?.0 as u64,
                    bounds: Rect {
                        left: bounds.left,
                        top: bounds.top,
                        right: bounds.right,
                        bottom: bounds.bottom,
                    },
                    offscreen: node.CurrentIsOffscreen()?.as_bool(),
                }))
            })()
            .map_err(|error| error.code().0)
        }
    }
    fn first_child(&self, node: &Self::Element) -> Result<Option<Self::Element>, i32> {
        // SAFETY: ABI declared by the locked Microsoft SDK; helper preserves a successful null result.
        unsafe {
            optional_element(
                self.0.as_raw(),
                node.as_raw(),
                self.0.vtable().GetFirstChildElement,
            )
        }
    }
    fn next_sibling(&self, node: &Self::Element) -> Result<Option<Self::Element>, i32> {
        // SAFETY: same MTA-owned interfaces and exact SDK vtable signature as first_child.
        unsafe {
            optional_element(
                self.0.as_raw(),
                node.as_raw(),
                self.0.vtable().GetNextSiblingElement,
            )
        }
    }
}
type WalkCall = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
unsafe fn optional_element(
    walker: *mut c_void,
    node: *mut c_void,
    call: WalkCall,
) -> Result<Option<IUIAutomationElement>, i32> {
    let mut result = std::ptr::null_mut();
    // SAFETY: valid borrowed COM arguments and writable out pointer. Success transfers one reference.
    unsafe { call(walker, node, &raw mut result) }
        .ok()
        .map_err(|error| error.code().0)?;
    if result.is_null() {
        Ok(None)
    } else {
        // SAFETY: successful UIA out parameter transfers ownership of the returned interface reference.
        Ok(Some(unsafe { IUIAutomationElement::from_raw(result) }))
    }
}
