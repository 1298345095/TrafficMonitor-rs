//! Connection selection, metadata lookups, and the connection pane's display state.
use super::{
    GEO_TOGGLE, State,
    connection_projection::{ConnectionProjection, connection_cells, retained_selection},
    wide,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    geolocation::{
        GeoCache, GeoLanguage, GeoPaths, GeoResult, GeoSettings, update::GeoUpdateManager,
    },
    localization as l10n,
    process_monitor::{ConnectionRow, ProcessIdentity},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Graphics::Gdi::InvalidateRect,
        UI::{
            Controls::{LVM_SETITEMCOUNT, LVSICF_NOINVALIDATEALL, LVSICF_NOSCROLL},
            WindowsAndMessaging::{
                BM_GETCHECK, BM_SETCHECK, GetDlgItem, SendMessageW, SetWindowTextW,
            },
        },
    },
    core::PCWSTR,
};

pub(super) struct ConnectionState {
    pub open: Cell<bool>,
    pub identity: RefCell<Option<ProcessIdentity>>,
    pub rows: RefCell<Vec<ConnectionRow>>,
    pub info_text: RefCell<String>,
    cells: RefCell<Vec<[String; 5]>>,
    pub geo: GeolocationState,
}
pub(super) struct GeolocationState {
    pub settings: Cell<GeoSettings>,
    pub update_owner: RefCell<Option<Rc<RefCell<Option<GeoUpdateManager>>>>>,
    pub cache: RefCell<Option<GeoCache>>,
    pub worker_error: Option<String>,
    pub selection: RefCell<Option<(ProcessIdentity, ConnectionRow)>>,
    pub diagnostic: RefCell<Option<String>>,
}
impl ConnectionState {
    pub fn new(
        settings: GeoSettings,
        cache: Option<GeoCache>,
        worker_error: Option<String>,
    ) -> Self {
        Self {
            open: Cell::new(false),
            identity: RefCell::new(None),
            rows: RefCell::new(Vec::new()),
            info_text: RefCell::new(String::new()),
            cells: RefCell::new(Vec::new()),
            geo: GeolocationState {
                settings: Cell::new(settings),
                update_owner: RefCell::new(None),
                cache: RefCell::new(cache),
                worker_error,
                selection: RefCell::new(None),
                diagnostic: RefCell::new(None),
            },
        }
    }
    pub fn text(&self, row: i32, column: i32) -> Option<String> {
        let row = usize::try_from(row).ok()?;
        let cells = self.cells.borrow();
        let cells = cells.get(row)?;
        Some(
            usize::try_from(column)
                .ok()
                .and_then(|index| cells.get(index))
                .cloned()
                .unwrap_or_default(),
        )
    }
    pub fn close(&self) {
        self.open.set(false);
        self.identity.replace(None);
    }

    pub fn clear_rows(&self) {
        self.rows.borrow_mut().clear();
        self.cells.borrow_mut().clear();
    }
}
pub(super) fn geo_language() -> GeoLanguage {
    if l10n::is_chinese() {
        GeoLanguage::Chinese
    } else {
        GeoLanguage::English
    }
}

/// Frozen native update: the complete row frame is committed before owner-data callbacks run.
pub(super) struct ConnectionUpdate {
    count: usize,
    info: Option<String>,
}

impl State {
    pub(super) fn render_connections(&self) {
        let update = self.prepare_connections();
        self.apply_connections(&update);
    }

    pub(super) fn prepare_connections(&self) -> ConnectionUpdate {
        let identity = self.connections.identity.borrow().clone();
        let mut projection = ConnectionProjection::new(&self.model.borrow(), identity.as_ref());
        let locations =
            self.connection_locations(identity.as_ref(), &projection.rows, &mut projection.info);
        let cells = connection_cells(&projection.rows, &locations, geo_language());
        let info = if *self.connections.info_text.borrow() != projection.info {
            self.connections.info_text.replace(projection.info.clone());
            Some(projection.info)
        } else {
            None
        };
        let count = projection.rows.len();
        self.connections.rows.replace(projection.rows);
        self.connections.cells.replace(cells);
        ConnectionUpdate { count, info }
    }

    pub(super) fn apply_connections(&self, update: &ConnectionUpdate) {
        // SAFETY: children belong to this UI thread. The prepared frame is committed and
        // all model/cache/selection borrows are released before native calls can reenter.
        unsafe {
            if let Some(text) = &update.info {
                let text = wide(text);
                let _ = SetWindowTextW(self.controls.connection_info.get(), PCWSTR(text.as_ptr()));
            }
            SendMessageW(
                self.controls.connection_list.get(),
                LVM_SETITEMCOUNT,
                Some(WPARAM(update.count)),
                Some(LPARAM(
                    isize::try_from(LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL).expect("flags"),
                )),
            );
            let _ = InvalidateRect(Some(self.controls.connection_list.get()), None, false);
        }
    }

    fn connection_locations(
        &self,
        identity: Option<&ProcessIdentity>,
        rows: &[ConnectionRow],
        text: &mut String,
    ) -> Vec<GeoResult> {
        let addresses: Vec<_> = rows
            .iter()
            .filter_map(|row| row.remote)
            .map(|endpoint| endpoint.ip())
            .collect();
        let results =
            {
                let mut cache = self.connections.geo.cache.borrow_mut();
                if let Some(cache) = cache.as_mut() {
                    cache.refresh(&addresses);
                }
                rows.iter()
                    .map(|row| {
                        if !self.connections.geo.settings.get().enabled || row.remote.is_none() {
                            return GeoResult::Disabled;
                        }
                        let address = row.remote.expect("checked endpoint").ip();
                        cache.as_ref().map_or_else(
                            || GeoResult::Unavailable {
                                error: self.connections.geo.worker_error.clone().unwrap_or_else(
                                    || l10n::text("ui.background_lookup_unavailable").into(),
                                ),
                            },
                            |cache| cache.result(address),
                        )
                    })
                    .collect::<Vec<_>>()
            };
        self.record_geolocation(&results);
        let selected = retained_selection(
            self.connections.geo.selection.borrow().as_ref(),
            identity,
            rows,
        );
        if self.connections.geo.settings.get().enabled {
            if let Some((_, row, index)) =
                selected.as_ref().filter(|(_, row, _)| row.remote.is_some())
            {
                text.push_str(&l10n::format(
                    "ui.remote_location",
                    &[&row.remote_text(), &results[*index].text(geo_language())],
                ));
            }
        }
        self.connections
            .geo
            .selection
            .replace(selected.map(|(owner, row, _)| (owner, row)));
        results
    }
    pub(super) fn record_geolocation(&self, results: &[GeoResult]) {
        if results
            .iter()
            .all(|result| matches!(result, GeoResult::Pending | GeoResult::Disabled))
        {
            return;
        }
        let failures: BTreeSet<_> = results
            .iter()
            .filter(|result| {
                matches!(
                    result,
                    GeoResult::FamilyMissing(_)
                        | GeoResult::InvalidDatabase { .. }
                        | GeoResult::Unavailable { .. }
                )
            })
            .map(|result| result.text(GeoLanguage::Chinese))
            .collect();
        let status = if failures.is_empty() {
            "离线归属地可用".into()
        } else {
            failures.iter().cloned().collect::<Vec<_>>().join("; ")
        };
        if self.connections.geo.diagnostic.borrow().as_ref() == Some(&status) {
            return;
        }
        let paths = GeoPaths::in_root(&self.root);
        if self.record_geo_event(Event {
            level: if failures.is_empty() {
                Level::Info
            } else {
                Level::Warning
            },
            module: "connection-geolocation",
            operation: "lookup",
            result: if failures.is_empty() {
                "ready"
            } else {
                "unavailable"
            },
            windows_error: None,
            details: &format!(
                "{status}; ipv4={} ipv6={}",
                paths.ipv4.display(),
                paths.ipv6.display()
            ),
        }) {
            self.connections.geo.diagnostic.replace(Some(status));
        }
    }
    pub(super) fn record_geo_event(&self, event: Event<'_>) -> bool {
        let log = self.log.borrow();
        let Some(log) = log.as_ref() else {
            return false;
        };
        let Ok(mut log) = log.try_borrow_mut() else {
            return false;
        };
        log.record(event).is_ok()
    }
    pub(super) fn select_geolocation(&self, index: isize) {
        let selected = usize::try_from(index)
            .ok()
            .and_then(|index| self.connections.rows.borrow().get(index).cloned());
        let selection = self.connections.identity.borrow().clone().zip(selected);
        if *self.connections.geo.selection.borrow() == selection {
            return;
        }
        self.connections.geo.selection.replace(selection);
        self.render_connections();
    }
    pub(super) fn toggle_geolocation(&self, hwnd: HWND) {
        // SAFETY: this UI-owned checkbox supplies only a scalar state; no RefCell borrow crosses native calls.
        let enabled = unsafe {
            GetDlgItem(Some(hwnd), i32::try_from(GEO_TOGGLE).expect("control id"))
                .is_ok_and(|control| SendMessageW(control, BM_GETCHECK, None, None).0 == 1)
        };
        let candidate = GeoSettings { enabled };
        let owner = self.connections.geo.update_owner.borrow().clone();
        let result = if let Some(owner) = owner {
            let mut owner = owner.borrow_mut();
            if let Some(manager) = owner.as_mut() {
                let mut settings = manager.settings().clone();
                settings.enabled = enabled;
                manager.save_settings(settings)
            } else {
                candidate.save(&self.root)
            }
        } else {
            candidate.save(&self.root)
        };
        match result {
            Ok(()) => {
                self.connections.geo.settings.set(candidate);
                if let Some(cache) = self.connections.geo.cache.borrow_mut().as_mut() {
                    cache.set_enabled(enabled);
                }
                self.connections.geo.diagnostic.replace(None);
                self.record_geo_event(Event {
                    level: Level::Info,
                    module: "connection-geolocation",
                    operation: "display_switch",
                    result: "saved",
                    windows_error: None,
                    details: &format!("enabled={enabled}"),
                });
            }
            Err(error) => {
                self.record_geo_event(Event {
                    level: Level::Error,
                    module: "connection-geolocation",
                    operation: "display_switch",
                    result: "failed",
                    windows_error: error.raw_os_error(),
                    details: &error.to_string(),
                });
                self.presentation.error.replace(Some(l10n::format(
                    "ui.could_not_save_location_settings",
                    &[&error.to_string()],
                )));
                // SAFETY: restore the checkbox to the actual retained setting after persistence failed.
                unsafe {
                    if let Ok(control) =
                        GetDlgItem(Some(hwnd), i32::try_from(GEO_TOGGLE).expect("control id"))
                    {
                        SendMessageW(
                            control,
                            BM_SETCHECK,
                            Some(WPARAM(usize::from(
                                self.connections.geo.settings.get().enabled,
                            ))),
                            None,
                        );
                    }
                }
            }
        }
        self.apply_dpi(hwnd);
        self.render(hwnd);
    }
    pub(super) fn sync_geolocation(&self, hwnd: HWND, enabled: bool, reload: bool) {
        let changed = self.connections.geo.settings.get().enabled != enabled;
        if !changed && !reload {
            return;
        }
        self.connections.geo.settings.set(GeoSettings { enabled });
        {
            let mut cache = self.connections.geo.cache.borrow_mut();
            if let Some(cache) = cache.as_mut() {
                cache.set_enabled(enabled);
                if reload {
                    cache.reload(GeoPaths::in_root(&self.root));
                }
            }
        }
        self.connections.geo.diagnostic.replace(None);
        // SAFETY: no updater/cache/model borrow remains while the owned checkbox or layout reenters.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(hwnd), i32::try_from(GEO_TOGGLE).expect("id")) {
                SendMessageW(
                    control,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(enabled))),
                    None,
                );
            }
        }
        if changed {
            self.apply_dpi(hwnd);
        }
        if self.presentation.visible.get() {
            self.render(hwnd);
        }
    }
}
