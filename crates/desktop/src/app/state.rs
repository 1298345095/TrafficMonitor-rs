//! Desktop ownership groups. Mutable guards stay narrow to allow native reentry.

use super::{modern_backend, modern_ui, ui_protocol};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, SettingsStore},
    floating::{FloatingSettingsStore, FloatingWindow},
    host_settings::HostSettingsStore,
    login::LoginSettings,
    monitor::{BaseSnapshot, MemoryReading, MonitorWorker, NetworkSelection},
    process_ranking::ProcessRankingSettings,
    skins::{SkinSettings, SkinSettingsStore, SkinThemeSettings, SkinThemeStore},
    taskbar::TaskbarDisplay,
    taskbar_appearance::Appearance,
    tray::{TrayRegistration, TraySettings, native::TrayIcons},
    user_data::RunLog,
};
use windows::Win32::UI::WindowsAndMessaging::{HICON, HMENU};

pub(super) struct WindowState {
    pub(super) modern: ModernSession,
    pub(super) notifications: RefCell<traffic_monitor_rs::notifications::NotificationEngine>,
    pub(super) updates: RefCell<Option<traffic_monitor_rs::updates::UpdateCheck>>,
    pub(super) preferences: DesktopPreferences,
    pub(super) process: ProcessState,
    pub(super) geolocation: GeolocationState,
    pub(super) floating: FloatingState,
    pub(super) sampling: SamplingState,
    pub(super) tray: TrayState,
    pub(super) taskbar: TaskbarState,
    pub(super) data_root: std::path::PathBuf,
    pub(super) ending: Cell<bool>,
    pub(super) run_log: Rc<RefCell<RunLog>>,
    pub(super) shell_revision: Cell<u64>,
    pub(super) failure: RefCell<Option<String>>,
    pub(super) popup: HMENU,
    pub(super) icon: HICON,
    pub(super) taskbar_created: u32,
}

/// Cross-thread UI endpoint and pending import replies.
pub(super) struct ModernSession {
    pub(super) ui: RefCell<Option<modern_ui::ModernUi>>,
    pub(super) history_import: RefCell<Option<ui_protocol::Reply>>,
    pub(super) details_settings:
        RefCell<Option<traffic_monitor_rs::process_details::ProcessDetailsSettings>>,
    pub(super) process_import: RefCell<Option<modern_backend::ProcessJob>>,
    pub(super) exit_after_import: Cell<bool>,
}

/// Loaded preferences together with the stores that commit them.
pub(super) struct DesktopPreferences {
    pub(super) skin_store: SkinSettingsStore,
    pub(super) skin: RefCell<SkinSettings>,
    pub(super) skin_theme: RefCell<SkinThemeSettings>,
    pub(super) skin_theme_store: SkinThemeStore,
    pub(super) floating_store: FloatingSettingsStore,
    pub(super) host_settings_store: HostSettingsStore,
    pub(super) display: RefCell<DisplaySettings>,
    pub(super) taskbar_appearance: Rc<RefCell<Appearance>>,
    pub(super) display_store: SettingsStore,
    pub(super) status: String,
    pub(super) login: Cell<LoginSettings>,
}

/// Process collection and the last projections accepted by desktop views.
pub(super) struct ProcessState {
    pub(super) hover: RefCell<Option<super::ranking_hover::RankingHover>>,
    pub(super) monitor: traffic_monitor_rs::process_monitor::ProcessMonitorController,
    pub(super) ranking_preferences: Rc<RefCell<ProcessRankingSettings>>,
    pub(super) base_selection: Cell<NetworkSelection>,
}

/// Geolocation worker ownership and its last published status.
pub(super) struct GeolocationState {
    pub(super) updates:
        Rc<RefCell<Option<traffic_monitor_rs::geolocation::update::GeoUpdateManager>>>,
    pub(super) last_status:
        RefCell<Option<traffic_monitor_rs::geolocation::update::GeoUpdateStatus>>,
}

/// Floating presentation and its retained-activation fence.
pub(super) struct FloatingState {
    pub(super) window: RefCell<Option<FloatingWindow>>,
    pub(super) activation_pending: Cell<bool>,
}

/// Base sampling owner and the observation currently displayed.
pub(super) struct SamplingState {
    pub(super) worker: MonitorWorker,
    pub(super) snapshot: RefCell<Option<BaseSnapshot>>,
    pub(super) publication: Cell<Option<std::time::Instant>>,
    pub(super) observation: Cell<u64>,
    pub(super) memory: Cell<MemoryReading>,
    pub(super) connections: RefCell<Vec<(NetworkSelection, String)>>,
    pub(super) history_error: RefCell<Option<String>>,
}

/// Notification-area registration, icon resources and the current failure.
pub(super) struct TrayState {
    pub(super) registration: Cell<TrayRegistration>,
    pub(super) settings: Cell<TraySettings>,
    pub(super) icons: Option<TrayIcons>,
    pub(super) menu: HMENU,
    pub(super) error: RefCell<Option<String>>,
}

/// Taskbar presentation and Explorer outage bookkeeping.
pub(super) struct TaskbarState {
    pub(super) choices: RefCell<
        Vec<(
            traffic_monitor_rs::taskbar_target::TaskbarTargetPreference,
            String,
        )>,
    >,
    pub(super) display: RefCell<Option<TaskbarDisplay>>,
    pub(super) result: RefCell<String>,
    pub(super) unavailable_since: Cell<Option<std::time::Instant>>,
}
