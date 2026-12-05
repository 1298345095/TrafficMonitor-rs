//! Owned values exchanged by the desktop controller and settings UI.
//!
//! Native command routing and Reactor window lifetimes stay with their adapters.
use std::sync::{Arc, mpsc};
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    floating::FloatingSettings,
    host_shortcuts::{Host, ShortcutChoice},
    localization::{LanguageSettings, text as tr},
    login::LoginSettings,
    monitor::NetworkSelection,
    notifications::NotificationSettings,
    process_ranking::ProcessRankingSettings,
    service::ServiceAction,
};

#[path = "ui_protocol/settings.rs"]
mod settings;
pub(super) use settings::{DisplayDraft, SettingsRequest};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DeviceChoice {
    pub key: Option<String>,
    pub session: Option<String>,
    pub label: String,
}

#[derive(Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "read-only projection of independent monitoring, logging and startup preferences"
)]
pub(super) struct Snapshot {
    /// Date-sensitive projections must refresh even if all sampler values are unchanged.
    pub local_date: traffic_monitor_rs::history::LocalDate,
    pub display: DisplaySettings,
    pub silent_startup: bool,
    pub root: Option<std::path::PathBuf>,
    pub monitor: Option<traffic_monitor_rs::process_monitor::ProcessMonitorHandle>,
    pub base: Option<Arc<traffic_monitor_rs::monitor::BaseSnapshot>>,
    pub history: Option<Arc<traffic_monitor_rs::monitor::HistorySnapshot>>,
    pub geo: Option<traffic_monitor_rs::geolocation::update::GeoUpdateStatus>,
    pub geo_enabled: bool,
    pub geo_database_revision: u64,
    pub diagnostics: String,
    pub process: Option<Arc<traffic_monitor_rs::process_monitor::ProcessMonitorView>>,
    pub process_settings: Option<traffic_monitor_rs::process_details::ProcessDetailsSettings>,
    pub process_theme: traffic_monitor_rs::process_ranking::RankingColorMode,
    pub ranking_settings: traffic_monitor_rs::process_ranking::ProcessRankingSettings,
    pub floating: FloatingSettings,
    pub metrics: Vec<(String, String)>,
    pub networks: Vec<(NetworkSelection, String)>,
    pub network: NetworkSelection,
    pub gpus: Arc<[DeviceChoice]>,
    pub disks: Arc<[DeviceChoice]>,
    pub collection: bool,
    pub debug: bool,
    pub gpu_session: Option<String>,
    pub taskbars: Vec<(
        traffic_monitor_rs::taskbar_target::TaskbarTargetPreference,
        String,
    )>,
}

pub(super) enum Action {
    Hover(HoverAction),
    Dialog(Box<Command>, Reply),
    Close,
    Save(Box<SettingsRequest>),
    Network(NetworkSelection),
    Floating(FloatingPreference, bool),
    Debug(bool),
    Command(DesktopCommand),
    Failed(String),
}

#[derive(Clone, Copy)]
pub(super) enum HoverAction {
    Pin(bool),
    Details,
    Close,
}

/// Desktop intentions shared by native and modern entry points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DesktopCommand {
    Open(Feature),
    OpenLogs,
    Collection(bool),
    RecoverFloating,
    FloatingOpacity(u8),
}

/// The window preferences that the UI can set without knowing Win32 menu IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FloatingPreference {
    Visible,
    AlwaysOnTop,
    Locked,
    ClickThrough,
    HideFullscreen,
    TaskbarVisible,
}

pub(super) type SavedSettings = (
    DisplaySettings,
    Option<String>,
    Option<LanguageSettings>,
    Option<bool>,
);

/// A later preference store can fail after earlier changes have been applied.
pub(super) struct SettingsSaveError {
    pub message: String,
    pub applied: Option<Box<SavedSettings>>,
}

impl From<String> for SettingsSaveError {
    fn from(message: String) -> Self {
        Self {
            message,
            applied: None,
        }
    }
}

pub(super) type SettingsSaveResult = Result<SavedSettings, SettingsSaveError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Feature {
    Hover,
    Network,
    History,
    Service,
    Skin,
    Appearance,
    Login,
    Shortcuts,
    Notifications,
    Ranking,
    RankingOptions,
    Details,
    Geo,
    HistoryImport,
    ProcessImport,
    HostImport,
    Help,
    Diagnostics,
}

impl Feature {
    pub const ALL: [Self; 17] = [
        Self::Network,
        Self::History,
        Self::Service,
        Self::Skin,
        Self::Appearance,
        Self::Login,
        Self::Shortcuts,
        Self::Notifications,
        Self::Ranking,
        Self::RankingOptions,
        Self::Details,
        Self::Geo,
        Self::HistoryImport,
        Self::ProcessImport,
        Self::HostImport,
        Self::Help,
        Self::Diagnostics,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Hover => "hover",
            Self::Network => "network",
            Self::History => "history",
            Self::Service => "service",
            Self::Skin => "skin",
            Self::Appearance => "appearance",
            Self::Login => "login",
            Self::Shortcuts => "shortcuts",
            Self::Notifications => "notifications",
            Self::Ranking => "ranking",
            Self::RankingOptions => "ranking-options",
            Self::Details => "details",
            Self::Geo => "geo",
            Self::HistoryImport => "history-import",
            Self::ProcessImport => "process-import",
            Self::HostImport => "host-import",
            Self::Help => "help",
            Self::Diagnostics => "diagnostics",
        }
    }
    pub fn title(self) -> &'static str {
        tr(match self {
            Self::Network => "ui.network_details",
            Self::History => "ui.history",
            Self::Service => "ui.optional_process_collection_service",
            Self::Skin => "ui.skins_and_layout",
            Self::Appearance => "ui.taskbar_appearance",
            Self::Login => "ui.startup_and_process_monitoring",
            Self::Shortcuts => "ui.shortcuts",
            Self::Notifications => "ui.notify",
            Self::Hover | Self::Ranking => "ui.top_5_processes_2",
            Self::RankingOptions => "ui.ranking_settings",
            Self::Details => "ui.live_process_details_2",
            Self::Geo => "ui.ip_geolocation_database",
            Self::HistoryImport => "ui.import_traffic_history",
            Self::ProcessImport => "ui.import_process_history",
            Self::HostImport => "ui.import_original_settings",
            Self::Help => "ui.help_and_version",
            Self::Diagnostics => "ui.diagnostics",
        })
    }
}

pub(crate) enum Command {
    Service(ServiceAction),
    RefreshService,
    ProcessRefresh(u32),
    Login(LoginSettings),
    Shortcut(Host, ShortcutChoice),
    Notifications(NotificationSettings),
    Ranking(ProcessRankingSettings),
    HoverEnabled(
        traffic_monitor_rs::ranking_interactions::RankingTarget,
        bool,
    ),
    HistoryView(traffic_monitor_rs::history_browser::BrowserSettings),
    Geo(
        traffic_monitor_rs::geolocation::update::GeoUpdateSettings,
        bool,
    ),
    Update(traffic_monitor_rs::updates::UpdateSettings),
    ServiceLogs,
    Skin(
        traffic_monitor_rs::skins::SkinSettings,
        traffic_monitor_rs::skins::SkinThemeSettings,
    ),
    Appearance(Box<traffic_monitor_rs::taskbar_appearance::Appearance>),
    DetailsSettings(traffic_monitor_rs::process_details::ProcessDetailsSettings),
    HistoryImport(traffic_monitor_rs::history::LegacyHistoryImport),
    HostImport(
        Box<traffic_monitor_rs::host_settings::HostSettingsImport>,
        traffic_monitor_rs::host_settings::ReimportPolicy,
    ),
    ProcessImport(
        traffic_monitor_rs::process_import::ProcessImportWorker,
        traffic_monitor_rs::process_import::PreparedImport,
    ),
}
pub(crate) type Reply = mpsc::Sender<Result<String, String>>;
