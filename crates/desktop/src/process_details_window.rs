//! UI-thread-owned virtual process table; the desktop owns collection and retained activity.
#![allow(
    unsafe_code,
    reason = "audited native common-control and window ownership"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use actions::NativeActionDialogs;
use resources::DpiContext;
use std::{cell::RefCell, path::PathBuf, rc::Rc};
use traffic_monitor_rs::{
    diagnostics::RunLog,
    geolocation::update::GeoUpdateManager,
    process_actions::ActionWorker,
    process_details::{ProcessDetailsModel, ProcessDetailsSettings},
    process_monitor::ProcessMonitorHandle,
    process_ranking::RankingColorMode,
};
use windows::Win32::{
    Foundation::HWND,
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{
            DestroyWindow, IsDialogMessageW, IsWindow, KillTimer, MSG, SW_RESTORE,
            SetForegroundWindow, ShowWindow,
        },
    },
};

#[path = "process_details_window/actions.rs"]
mod actions;
#[path = "process_details_window/connection_projection.rs"]
mod connection_projection;
#[path = "process_details_window/connections.rs"]
mod connections;
#[path = "process_details_window/controls.rs"]
mod controls;
#[path = "process_details_window/creation.rs"]
mod creation;
#[path = "process_details_window/geometry.rs"]
mod geometry;
#[path = "process_details_window/layout.rs"]
mod layout;
#[path = "process_details_window/messages.rs"]
mod messages;
#[path = "process_details_window/refresh.rs"]
mod refresh;
#[path = "process_details_window/resources.rs"]
mod resources;
#[path = "process_details_window/signatures.rs"]
mod signatures;
#[path = "process_details_window/state.rs"]
mod state;
#[path = "process_details_window/table.rs"]
mod table;
#[path = "process_details_window/theme.rs"]
mod theme;

pub use actions::ActionDialogs;
#[cfg(test)]
#[allow(
    unused_imports,
    reason = "focused theme fixture seam remains available to standalone view hosts"
)]
pub use resources::with_theme_brush_failure_for_test;
use state::State;
pub(crate) use traffic_monitor_rs::native_metric_label as metric_label;

pub const OPEN_PROCESS_DETAILS: u16 = 41700;
const LIST: i32 = 2800;
const STATUS: i32 = 2801;
const ENABLE: usize = 2802;
const DISABLE: usize = 2803;
const CONNECTION_TOGGLE: usize = 2804;
const CONNECTION_INFO: i32 = 2805;
const CONNECTION_LIST: i32 = 2806;
const GEO_TOGGLE: usize = 2808;
const ACTION_STATUS: i32 = 2807;
const HISTORY_RANGE: i32 = 2809;
const REFRESH_TIMER: usize = 2810;
// Desktop lifecycle commands persist the user's preference before changing the shared lease.
const ENABLE_COLLECTION: usize = 42102;
const DISABLE_COLLECTION: usize = 42103;

pub struct ProcessDetailsWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl ProcessDetailsWindow {
    #[allow(
        dead_code,
        reason = "the desktop attaches its updater; standalone fixtures may omit it"
    )]
    pub fn set_geo_updates(&self, owner: Rc<RefCell<Option<GeoUpdateManager>>>) {
        self.state.connections.geo.update_owner.replace(Some(owner));
    }
    /// Called by the desktop after applying settings or installing a current database generation.
    #[allow(
        dead_code,
        reason = "the desktop synchronizes its updater; standalone fixtures may omit it"
    )]
    pub fn sync_geolocation(&self, enabled: bool, reload: bool) {
        self.state.sync_geolocation(self.hwnd, enabled, reload);
    }
    /// Borrowed native window handle, valid until this owner is dropped.
    #[allow(
        dead_code,
        reason = "standalone hosts use the handle to bound their own window lifetime"
    )]
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
    #[allow(
        dead_code,
        reason = "desktop attaches its run log; standalone window fixtures may omit it"
    )]
    pub fn set_log(&self, log: Rc<RefCell<RunLog>>) {
        self.state.log.replace(Some(log));
    }
    pub fn create(
        parent: HWND,
        root: PathBuf,
        model: Rc<RefCell<ProcessDetailsModel>>,
        monitor: ProcessMonitorHandle,
    ) -> windows_result::Result<Self> {
        let actions = ActionWorker::start().map_err(|error| {
            windows_result::Error::new(windows::Win32::Foundation::E_FAIL, error.to_string())
        })?;
        Self::create_with_actions(
            parent,
            root,
            model,
            monitor,
            actions,
            Rc::new(NativeActionDialogs),
        )
    }
    pub fn create_with_actions(
        parent: HWND,
        root: PathBuf,
        model: Rc<RefCell<ProcessDetailsModel>>,
        monitor: ProcessMonitorHandle,
        actions: ActionWorker,
        action_dialogs: Rc<dyn ActionDialogs>,
    ) -> windows_result::Result<Self> {
        creation::create(parent, root, model, monitor, actions, action_dialogs)
    }
    pub fn show(&self) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        self.state.presentation.visible.set(true);
        self.refresh();
        let status = self.state.controls.status_label.borrow().clone();
        if let Some(status) = status
            && let Err(error) = status.prepare_frame()
        {
            tracing::warn!(%error,"initial details status frame failed");
        }
        // SAFETY: HWND is owned and live on this UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn refresh(&self) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        if self.state.presentation.visible.get() {
            self.state.render(self.hwnd);
        }
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "the shared window module is included by fixtures that do not exercise pixel rendering"
    )]
    pub(crate) fn disable_process_lookups_for_test(&self) {
        self.state.signatures.cache.replace(None);
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "focused wrapping fixture measures the production DirectWrite layout"
    )]
    pub fn measured_status_height_for_test(&self, width: i32) -> i32 {
        self.state.status_height(width, 0)
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "focused background fixtures inspect successful GPU submissions"
    )]
    pub fn background_for_test(&self) -> (usize, Option<u32>) {
        (
            self.state.presentation.background_frames.get(),
            self.state.presentation.background_color.get(),
        )
    }
    /// Apply the one already saved process theme without changing collection or view state.
    pub fn apply_color_mode(&self, mode: RankingColorMode) -> windows_result::Result<()> {
        self.state.apply_color_mode(self.hwnd, mode)
    }
    #[allow(
        dead_code,
        reason = "desktop import uses the actual destination window DPI; standalone view fixtures may omit imports"
    )]
    pub fn dpi(&self) -> u32 {
        // SAFETY: this UI thread owns the live destination HWND.
        unsafe { GetDpiForWindow(self.hwnd).max(96) }
    }
    #[allow(
        dead_code,
        reason = "desktop applies confirmed import preferences; standalone view fixtures may omit imports"
    )]
    pub fn reload_settings(&self) -> std::io::Result<()> {
        let settings = ProcessDetailsSettings::load(&self.state.root)?;
        self.apply_settings(&settings)
    }
    #[allow(
        dead_code,
        reason = "desktop applies already loaded worker results without filesystem operations on dispatch"
    )]
    pub fn apply_settings(&self, settings: &ProcessDetailsSettings) -> std::io::Result<()> {
        self.state.apply_settings(self.hwnd, settings)
    }
    pub fn handle_message(&self, message: &MSG) -> bool {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return false;
        };
        // SAFETY: dialog navigation is synchronous for this owned live top-level HWND.
        self.state.presentation.visible.get()
            && unsafe { IsDialogMessageW(self.hwnd, message) }.as_bool()
    }
    fn layout(&self) {
        self.state.layout(self.hwnd);
    }
}
impl Drop for ProcessDetailsWindow {
    fn drop(&mut self) {
        // SAFETY: this wrapper destroys its HWND before its boxed callback state is released.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = KillTimer(Some(self.hwnd), REFRESH_TIMER);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
