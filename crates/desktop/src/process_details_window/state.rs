//! Composition of native view state; collection remains owned by the desktop.
use super::{
    actions::{ActionDialogs, ActionState},
    connections::ConnectionState,
    controls::Controls,
    layout::Layout,
    resources::ThemeResources,
    signatures::SignatureState,
    table::ProcessTable,
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};
use traffic_monitor_rs::{
    diagnostics::RunLog,
    geolocation::{GeoCache, GeoPaths, GeoSettings},
    localization as l10n,
    process_actions::ActionWorker,
    process_details::{ProcessDetailsModel, ProcessDetailsSettings},
    process_monitor::ProcessMonitorHandle,
    process_ranking::ProcessRankingSettings,
};

pub(super) struct State {
    pub model: Rc<RefCell<ProcessDetailsModel>>,
    pub monitor: ProcessMonitorHandle,
    pub settings: RefCell<ProcessDetailsSettings>,
    pub root: PathBuf,
    pub table: ProcessTable,
    pub connections: ConnectionState,
    pub signatures: SignatureState,
    pub actions: ActionState,
    pub controls: Controls,
    pub theme: ThemeResources,
    pub background: RefCell<traffic_monitor_rs::native_background::Renderer>,
    pub presentation: Presentation,
    pub log: RefCell<Option<Rc<RefCell<RunLog>>>>,
}
#[derive(Default)]
pub(super) struct Presentation {
    #[cfg(test)]
    pub background_frames: Cell<usize>,
    #[cfg(test)]
    pub background_color: Cell<Option<u32>>,
    pub visible: Cell<bool>,
    pub error: RefCell<Option<String>>,
    pub status_text: RefCell<String>,
    pub last_layout: Cell<Option<Layout>>,
    pub adjusting_connection_bounds: Cell<bool>,
}
impl State {
    pub fn load(
        root: PathBuf,
        model: Rc<RefCell<ProcessDetailsModel>>,
        monitor: ProcessMonitorHandle,
        actions: ActionWorker,
        action_dialogs: Rc<dyn ActionDialogs>,
    ) -> Self {
        let loaded = ProcessDetailsSettings::load(&root);
        let mut error = loaded
            .as_ref()
            .err()
            .map(|e| l10n::format("ui.could_not_read_settings", &[&e.to_string()]));
        let settings = loaded.unwrap_or_default();
        let theme_loaded = ProcessRankingSettings::load(&root);
        if let Err(failure) = &theme_loaded {
            let detail = l10n::format(
                "ui.could_not_read_the_process_theme_following_the_system_for_now",
                &[&failure.to_string()],
            );
            error = Some(
                error.map_or_else(|| detail.clone(), |previous| format!("{previous} {detail}")),
            );
        }
        let color_mode = theme_loaded.unwrap_or_default().color_mode;
        let theme = ThemeResources::new(color_mode);
        let geo_loaded = GeoSettings::load(&root);
        if let Err(failure) = &geo_loaded {
            let detail = l10n::format(
                "ui.could_not_read_location_settings",
                &[&failure.to_string()],
            );
            error = Some(
                error.map_or_else(|| detail.clone(), |previous| format!("{previous} {detail}")),
            );
        }
        let geo_settings = geo_loaded.unwrap_or(GeoSettings { enabled: false });
        let geolocation = GeoCache::start(GeoPaths::in_root(&root), geo_settings.enabled);
        let geo_worker_error = geolocation.as_ref().err().map(ToString::to_string);
        Self {
            model,
            monitor,
            root,
            settings: RefCell::new(settings),
            table: ProcessTable::default(),
            connections: ConnectionState::new(geo_settings, geolocation.ok(), geo_worker_error),
            signatures: SignatureState::default(),
            actions: ActionState::new(actions, action_dialogs),
            controls: Controls::default(),
            theme,
            background: RefCell::new(traffic_monitor_rs::native_background::Renderer::default()),
            presentation: Presentation {
                error: RefCell::new(error),
                ..Presentation::default()
            },
            log: RefCell::new(None),
        }
    }
}
