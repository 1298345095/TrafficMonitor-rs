#![allow(
    clippy::inline_always,
    reason = "generated windows-core COM implementation"
)]
use crate::{
    bindings::{
        Add, IDesktopWindowXamlSourceNative, IVisualTreeService3, IVisualTreeServiceCallback_Impl,
        IVisualTreeServiceCallback2, IVisualTreeServiceCallback2_Impl, IXamlDiagnostics,
        ParentChildRelation, VisualElement, VisualElementState, VisualMutationType,
    },
    protocol::Attach,
    ui,
};
use std::{
    collections::{HashMap, HashSet},
    fs::{File, OpenOptions},
    io::Write,
    mem::ManuallyDrop,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::Win32::{
    Foundation::{E_FAIL, HWND, LPARAM, S_OK, WPARAM},
    System::{
        Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE},
};
use windows_core::{AgileReference, IUnknown, Interface, implement};
use windows_result::{HRESULT, Result};
use windows_strings::PCWSTR;

pub(crate) struct Session {
    service: Mutex<Option<AgileReference<IVisualTreeService3>>>,
    callback: Mutex<Option<AgileReference<IVisualTreeServiceCallback2>>>,
    pub(crate) windows: Mutex<HashMap<u32, isize>>,
    taskbars: Mutex<HashSet<u64>>,
    restored: Mutex<HashSet<u32>>,
    pub(crate) nodes: Mutex<HashMap<u64, Node>>,
    log: Mutex<Option<File>>,
    pub(crate) owner_process_id: u32,
    detached: AtomicBool,
    unsubscribing: AtomicBool,
    advised: AtomicBool,
}

#[derive(Clone)]
pub(crate) struct Node {
    pub thread: u32,
    pub parent: u64,
    pub kind: String,
    pub name: String,
    pub children: u32,
}

impl Session {
    pub(crate) fn connect(site: &IUnknown, attach: &Attach) -> Result<Arc<Self>> {
        let service: IVisualTreeService3 = site.cast()?;
        let log = attach
            .log_path
            .as_ref()
            .map(|path| OpenOptions::new().create(true).append(true).open(path))
            .transpose()
            .map_err(|_| E_FAIL)?;
        let session = Arc::new(Self {
            service: Mutex::new(Some(AgileReference::new(&service)?)),
            callback: Mutex::new(None),
            windows: Mutex::new(HashMap::new()),
            taskbars: Mutex::new(HashSet::new()),
            restored: Mutex::new(HashSet::new()),
            nodes: Mutex::new(HashMap::new()),
            log: Mutex::new(log),
            owner_process_id: attach.owner_process_id,
            detached: AtomicBool::new(false),
            unsubscribing: AtomicBool::new(false),
            advised: AtomicBool::new(false),
        });
        let callback: IVisualTreeServiceCallback2 = Watcher {
            session: Arc::clone(&session),
        }
        .into();
        let callback = AgileReference::new(&callback)?;
        *session.callback.lock().map_err(|_| E_FAIL)? = Some(callback.clone());
        let worker = Arc::clone(&session);
        std::thread::Builder::new().name("taskbar-xaml-advise".into()).spawn(move || {
            // SAFETY: this is a fresh owned worker; all COM proxies resolve in its MTA.
            let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() };
            if let Err(error) = result { worker.record(&serde_json::json!({"event":"com_error","error":error.to_string()})); return; }
            let result = (|| -> Result<()> {
                let service = worker.service()?;
                let callback = callback.resolve()?;
                // SAFETY: both proxies are valid in this MTA; SetSite does not wait for UI work.
                unsafe { service.AdviseVisualTreeChange(&callback).ok() }
            })();
            worker.record(&serde_json::json!({"event":"advised","result":result.as_ref().map(|()|"ok").map_err(ToString::to_string)}));
            if result.is_ok() {
                worker.advised.store(true, Ordering::Release);
                if worker.detached.load(Ordering::Acquire) { worker.close_windows(); }
            }
            // SAFETY: balances this worker's successful COM initialization after proxies drop.
            unsafe { CoUninitialize(); }
        }).map_err(|_| E_FAIL)?;
        if attach.owner_process_id != 0 {
            let owner = attach.owner_process_id;
            let weak = Arc::downgrade(&session);
            std::thread::Builder::new().name("taskbar-xaml-owner".into()).spawn(move || {
                use windows::Win32::{Foundation::WAIT_TIMEOUT, System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE}};
                // SAFETY: a query/wait-only handle is opened and closed on this worker.
                let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, owner) }.map(|handle| unsafe { windows_core::Owned::new(handle) });
                loop {
                    let Some(session) = weak.upgrade() else { break; };
                    if session.detached.load(Ordering::Acquire) { break; }
                    let alive = process.as_ref().is_ok_and(|process| unsafe { WaitForSingleObject(**process, 1000) } == WAIT_TIMEOUT);
                    if !alive { session.detach(); break; }
                }
            }).map_err(|_| E_FAIL)?;
        }
        Ok(session)
    }

    pub(crate) fn service(&self) -> Result<IVisualTreeService3> {
        let reference = self
            .service
            .lock()
            .map_err(|_| E_FAIL)?
            .clone()
            .ok_or(E_FAIL)?;
        reference.resolve()
    }

    pub(crate) fn taskbar_element(&self, root: HWND, thread: u32) -> Result<u64> {
        use windows::Win32::{
            Foundation::ERROR_NOT_READY,
            UI::WindowsAndMessaging::{GA_ROOT, GetAncestor},
        };
        let nodes = self.nodes.lock().map_err(|_| E_FAIL)?.clone();
        let service = self.service()?;
        let diagnostics: IXamlDiagnostics = service.cast()?;
        let mut matches = Vec::new();
        for (&handle, node) in &nodes {
            if node.thread != thread
                || node.kind != "Microsoft.UI.Xaml.Controls.ItemsRepeater"
                || node.name != "TaskbarFrameRepeater"
            {
                continue;
            }
            let Some(grid) = nodes.get(&node.parent) else {
                continue;
            };
            if grid.kind != "Windows.UI.Xaml.Controls.Grid"
                || grid.name != "RootGrid"
                || nodes
                    .get(&grid.parent)
                    .is_none_or(|frame| frame.kind != "Taskbar.TaskbarFrame")
            {
                continue;
            }
            let mut ancestor = handle;
            while let Some(parent) = nodes.get(&ancestor).filter(|node| node.parent != 0) {
                ancestor = parent.parent;
            }
            if nodes
                .get(&ancestor)
                .is_none_or(|node| node.kind != "Windows.UI.Xaml.Hosting.DesktopWindowXamlSource")
            {
                continue;
            }
            // SAFETY: all these objects belong to this mailbox's XAML thread. The public native
            // hosting interface maps the exact XAML root to its HWND, including secondary monitors.
            let native: IDesktopWindowXamlSourceNative =
                unsafe { diagnostics.GetIInspectableFromHandle(ancestor)? }.cast()?;
            let window = unsafe { native.WindowHandle()? };
            if unsafe { GetAncestor(HWND(window.cast()), GA_ROOT) } != root {
                continue;
            }
            // Some builds place the system tray in the repeater. That shape needs another strategy.
            for (&other, node) in &nodes {
                if !node.kind.starts_with("SystemTray.") {
                    continue;
                }
                let mut parent = other;
                while let Some(node) = nodes.get(&parent) {
                    if node.parent == handle {
                        return Err(E_FAIL.into());
                    }
                    if node.parent == 0 {
                        break;
                    }
                    parent = node.parent;
                }
            }
            matches.push(handle);
        }
        match matches.as_slice() {
            [handle] => Ok(*handle),
            [] => Err(ERROR_NOT_READY.into()),
            _ => Err(E_FAIL.into()),
        }
    }

    pub(crate) fn record(&self, value: &serde_json::Value) {
        if let Ok(mut log) = self.log.lock() {
            let Some(log) = log.as_mut() else {
                return;
            };
            if serde_json::to_writer(&mut *log, value).is_ok() {
                let _ = log.write_all(b"\n");
            }
        }
    }

    pub(crate) fn notification_width(&self, repeater: u64) -> Result<f64> {
        fn root(nodes: &HashMap<u64, Node>, mut element: u64) -> u64 {
            while let Some(node) = nodes.get(&element).filter(|node| node.parent != 0) {
                element = node.parent;
            }
            element
        }
        let nodes = self.nodes.lock().map_err(|_| E_FAIL)?.clone();
        let host = root(&nodes, repeater);
        let matches: Vec<_> = nodes
            .iter()
            .filter(|(handle, node)| {
                node.kind == "SystemTray.SystemTrayFrame" && root(&nodes, **handle) == host
            })
            .map(|(handle, _)| *handle)
            .collect();
        let [tray] = matches.as_slice() else {
            return Err(E_FAIL.into());
        };
        let service = self.service()?;
        let alignment = crate::property::get(&service, *tray, "HorizontalAlignment")?;
        if !matches!(alignment.value.as_str(), "2" | "Right") {
            return Err(E_FAIL.into());
        }
        let margin = crate::property::get(&service, *tray, "Margin")?;
        let sides = margin
            .value
            .split(',')
            .map(str::parse::<f64>)
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|_| E_FAIL)?;
        if sides.len() != 4 || sides.iter().any(|value| !value.is_finite() || *value < 0.0) {
            return Err(E_FAIL.into());
        }
        let width = crate::property::number(&service, *tray, "ActualWidth")? + sides[0] + sides[2];
        if !width.is_finite() || width <= 0.0 {
            return Err(E_FAIL.into());
        }
        Ok(width)
    }

    pub(crate) fn claim_taskbar(&self, root: u64) -> Result<()> {
        if !self.taskbars.lock().map_err(|_| E_FAIL)?.insert(root) {
            return Err(E_FAIL.into());
        }
        Ok(())
    }

    pub(crate) fn release_taskbar(self: &Arc<Self>, root: u64) -> Result<()> {
        let empty = {
            let mut taskbars = self.taskbars.lock().map_err(|_| E_FAIL)?;
            taskbars.remove(&root);
            taskbars.is_empty()
        };
        if empty {
            self.detach();
        }
        Ok(())
    }

    pub(crate) fn detach(self: &Arc<Self>) {
        self.detached.store(true, Ordering::Release);
        self.record(&serde_json::json!({"event":"detach_requested"}));
        self.close_windows();
    }

    pub(crate) fn is_detached(&self) -> bool {
        self.detached.load(Ordering::Acquire)
    }

    pub(crate) fn window_restored(self: &Arc<Self>, thread: u32) {
        let complete = (|| {
            let windows = self.windows.lock().ok()?;
            let mut restored = self.restored.lock().ok()?;
            restored.insert(thread);
            Some(windows.keys().all(|thread| restored.contains(thread)))
        })()
        .unwrap_or(false);
        if complete {
            self.unsubscribe();
        }
    }

    fn close_windows(self: &Arc<Self>) {
        let windows: Vec<_> = self.windows.lock().map_or_else(
            |_| Vec::new(),
            |windows| windows.values().copied().collect(),
        );
        if windows.is_empty() {
            self.unsubscribe();
        }
        for window in windows {
            // SAFETY: these are the session's own UI mailboxes; the scalar close restores first.
            let _ = unsafe {
                PostMessageW(Some(HWND(window as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0))
            };
        }
    }

    pub(crate) fn window_closed(self: &Arc<Self>, thread: u32) {
        let empty = self.windows.lock().is_ok_and(|mut windows| {
            windows.remove(&thread);
            windows.is_empty()
        });
        if empty && self.detached.load(Ordering::Acquire) {
            self.unsubscribe();
        }
    }

    fn unsubscribe(self: &Arc<Self>) {
        if !self.advised.load(Ordering::Acquire) || self.unsubscribing.swap(true, Ordering::AcqRel)
        {
            return;
        }
        let session = Arc::clone(self);
        let _ = std::thread::Builder::new().name("taskbar-xaml-unadvise".into()).spawn(move || {
            // SAFETY: the fresh worker owns this COM initialization and resolves proper proxies.
            if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }.is_err() { return; }
            let result = (|| -> Result<()> {
                let service = session.service()?;
                let callback = session.callback.lock().map_err(|_| E_FAIL)?.take().ok_or(E_FAIL)?.resolve()?;
                // SAFETY: unsubscription uses the same callback identity through its marshaled proxy.
                unsafe { service.UnadviseVisualTreeChange(&callback).ok() }
            })();
            session.record(&serde_json::json!({"event":"unadvised","result":result.as_ref().map(|()|"ok").map_err(ToString::to_string)}));
            if result.is_ok() {
                // Retire the diagnostics site before publishing release completion. A later
                // connection must not overlap the old site's shared-cache teardown.
                let reference = session.service.lock().ok().and_then(|mut service| service.take());
                drop(reference);
            }
            if result.is_ok() && let Ok(windows) = session.windows.lock() {
                    for &window in windows.values() {
                        // SAFETY: all these mailboxes restored their leases before unsubscription.
                        let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), ui::DESTROY_MESSAGE, WPARAM(0), LPARAM(0)) };
                    }
            }
            // SAFETY: the worker no longer owns any local COM proxy.
            unsafe { CoUninitialize(); }
        });
    }

    fn changed(
        self: &Arc<Self>,
        relation: &ParentChildRelation,
        element: &VisualElement,
        mutation: VisualMutationType,
    ) -> Result<()> {
        if self.detached.load(Ordering::Acquire) {
            return Ok(());
        }
        // SAFETY: this callback executes on the originating XAML thread.
        let thread = unsafe { GetCurrentThreadId() };
        let needs_window = !self
            .windows
            .lock()
            .map_err(|_| E_FAIL)?
            .contains_key(&thread);
        if needs_window {
            ui::create(self, thread)?;
        }
        if mutation == Add {
            let node = Node {
                thread,
                parent: relation.Parent,
                kind: element.Type.display().to_string(),
                name: element.Name.display().to_string(),
                children: element.NumChildren,
            };
            self.record(&serde_json::json!({"event":"node","thread":thread,"handle":element.Handle,"parent":node.parent,"kind":node.kind,"name":node.name,"children":node.children}));
            self.nodes
                .lock()
                .map_err(|_| E_FAIL)?
                .insert(element.Handle, node);
        } else {
            self.nodes
                .lock()
                .map_err(|_| E_FAIL)?
                .remove(&element.Handle);
        }
        Ok(())
    }
}

#[implement(IVisualTreeServiceCallback2)]
struct Watcher {
    session: Arc<Session>,
}

impl IVisualTreeServiceCallback_Impl for Watcher_Impl {
    fn OnVisualTreeChange(
        &self,
        relation: &ParentChildRelation,
        element: &VisualElement,
        mutation: VisualMutationType,
    ) -> HRESULT {
        let result = self.session.changed(relation, element, mutation);
        // SAFETY: the SDK transfers ownership of these four BSTR fields to the callback. Its
        // generated struct uses ManuallyDrop so ABI pass-by-value does not release them twice.
        unsafe {
            let mut owned = std::ptr::read(element);
            ManuallyDrop::drop(&mut owned.Type);
            ManuallyDrop::drop(&mut owned.Name);
            ManuallyDrop::drop(&mut owned.SrcInfo.FileName);
            ManuallyDrop::drop(&mut owned.SrcInfo.Hash);
        }
        result.into()
    }
}

impl IVisualTreeServiceCallback2_Impl for Watcher_Impl {
    fn OnElementStateChanged(
        &self,
        element: u64,
        state: VisualElementState,
        _: &PCWSTR,
    ) -> HRESULT {
        self.session
            .record(&serde_json::json!({"event":"element_state","handle":element,"state":state}));
        S_OK
    }
}
