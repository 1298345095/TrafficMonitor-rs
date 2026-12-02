//! Refresh orchestration: query/project first, then update native controls.
use super::{
    State,
    connections::ConnectionUpdate,
    metric_label,
    table::{RowActivation, TableProjection, TableQuery, TableUpdate, select_rows},
    wide,
};
use traffic_monitor_rs::{
    localization as l10n, process_details::ProcessSort, process_history::HistoryRange,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Graphics::Gdi::InvalidateRect,
        UI::{
            Controls::{
                HDF_SORTDOWN, HDF_SORTUP, HDI_FORMAT, HDITEMW, HDM_GETITEMW, HDM_SETITEMW,
                LVCF_TEXT, LVCOLUMNW, LVM_GETHEADER, LVM_SETCOLUMNW, LVM_SETITEMCOUNT,
                LVSICF_NOINVALIDATEALL, LVSICF_NOSCROLL,
            },
            WindowsAndMessaging::{SendMessageW, SetWindowTextW},
        },
    },
    core::{PCWSTR, PWSTR},
};

struct PreparedFrame {
    table: TableUpdate,
    status: Option<String>,
    action: Option<Vec<u16>>,
    connections: ConnectionUpdate,
}

impl State {
    pub(super) fn render(&self, hwnd: HWND) {
        if let Err(error) = self.present_background(hwnd) {
            tracing::warn!(%error, "details background submission failed");
        }
        let frame = self.prepare_frame();
        self.apply_table_update(&frame.table);
        // SAFETY: the frozen frame owns every label buffer, and preparation released all
        // model/cache/selection borrows before these synchronous native updates.
        unsafe {
            if let Some(status) = &frame.status {
                let _ = metric_label::update(self.controls.status.get(), status);
            }
            if let Some(action) = &frame.action {
                let _ = SetWindowTextW(self.controls.action_status.get(), PCWSTR(action.as_ptr()));
            }
        }
        self.apply_connections(&frame.connections);
        self.layout(hwnd);
    }

    fn prepare_frame(&self) -> PreparedFrame {
        let result = self.actions.worker.borrow_mut().poll();
        if let Some(result) = result {
            self.action_result(&result);
        }
        let query = TableQuery::new(&self.settings.borrow(), self.table.history_range.get());
        let history = self.monitor.history_snapshot();
        let selected = select_rows(
            query,
            &self.model.borrow(),
            &self.table.expanded.borrow(),
            history.as_deref(),
        );
        if selected.request_history {
            if let Some(range) = query.history {
                self.monitor
                    .query_history(range, query.sort, query.descending);
            }
        }
        let signatures = if query.history.is_none() {
            self.signature_text(&selected.rows)
        } else {
            Vec::new()
        };
        let projection = TableProjection::new(
            query,
            selected.rows,
            &self.model.borrow(),
            &self.table.expanded.borrow(),
            &signatures,
        );
        let update = self.table.replace(projection);
        let historical = query.history;
        let snapshot = self.monitor.snapshot();
        let mut text = if historical.is_some() {
            l10n::text("ui.process_traffic_history_grouped_by_process_name_average_rates_use_the_selected_calendar")
                .to_owned()
        } else {
            l10n::format(
                "ui.confirmed_identities_with_traffic_remain_for_this_application_run_incomplete_identities",
                &[&snapshot.text],
            )
        };
        if let Some(error) = history.as_ref().and_then(|view| view.error.as_ref()) {
            text.push_str(&l10n::format("ui.history_recording_failed", &[error]));
        }
        if historical.is_some() && history.is_none() {
            text.push_str(l10n::text("ui.history_recording_is_unavailable"));
        }
        if historical.is_some() && snapshot.refresh.lost_intervals > 0 {
            text.push_str(&l10n::format(
                "ui.delivery_lost_intervals_totals_include_only_admitted_data_2",
                &[&snapshot.refresh.lost_intervals.to_string()],
            ));
        }
        if let Some(error) = self.presentation.error.borrow().as_ref() {
            text.push_str(l10n::text("ui.settings_2"));
            text.push_str(error);
        }
        if let Some(error) = self.theme.error.borrow().as_ref() {
            text.push_str(&l10n::format(
                "ui.process_theme_not_applied_using_native_colors_for_now",
                &[error],
            ));
        }
        let status_changed = *self.presentation.status_text.borrow() != text;
        self.presentation.status_text.replace(text.clone());
        let action_text = self
            .actions
            .dirty
            .replace(false)
            .then(|| wide(&self.actions.feedback.borrow()));
        PreparedFrame {
            table: update,
            status: status_changed.then_some(text),
            action: action_text,
            connections: self.prepare_connections(),
        }
    }
    pub(super) fn apply_table_update(&self, update: &TableUpdate) {
        // SAFETY: the table committed its owned frame and released all RefCell guards before
        // native owner-data notifications can synchronously ask for cell text.
        unsafe {
            if update.count_changed {
                SendMessageW(
                    self.controls.list.get(),
                    LVM_SETITEMCOUNT,
                    Some(WPARAM(update.count)),
                    Some(LPARAM(
                        isize::try_from(LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL)
                            .expect("list flags"),
                    )),
                );
            }
            if update.cells_changed {
                let _ = InvalidateRect(Some(self.controls.list.get()), None, false);
            }
        }
        if update.headers_changed {
            self.rate_headers(update.query.history.is_some());
            self.sort_indicator(update.query);
        }
    }
    pub(super) fn rate_headers(&self, historical: bool) {
        let labels = if historical {
            ["ui.average_upload_b_s", "ui.average_download_b_s"]
        } else {
            ["ui.upload_b_s", "ui.download_b_s"]
        };
        for (index, label) in labels.into_iter().enumerate() {
            let mut title = wide(l10n::text(label));
            let column = LVCOLUMNW {
                mask: LVCF_TEXT,
                pszText: PWSTR(title.as_mut_ptr()),
                ..Default::default()
            };
            // SAFETY: UI owns this list and the column text remains live for the synchronous copy.
            unsafe {
                SendMessageW(
                    self.controls.list.get(),
                    LVM_SETCOLUMNW,
                    Some(WPARAM(index + 3)),
                    Some(LPARAM((&raw const column) as isize)),
                );
            }
        }
    }
    pub(super) fn sort_indicator(&self, query: TableQuery) {
        let (sort, descending) = (query.sort, query.descending);
        // SAFETY: synchronous header messages and initialized stack item buffers.
        unsafe {
            let header =
                HWND(SendMessageW(self.controls.list.get(), LVM_GETHEADER, None, None).0 as *mut _);
            for index in 0..9 {
                let mut item = HDITEMW {
                    mask: HDI_FORMAT,
                    ..Default::default()
                };
                SendMessageW(
                    header,
                    HDM_GETITEMW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw mut item) as isize)),
                );
                item.fmt.0 &= !(HDF_SORTUP.0 | HDF_SORTDOWN.0);
                if ProcessSort::ALL.get(index) == Some(&sort) {
                    item.fmt.0 |= if descending {
                        HDF_SORTDOWN.0
                    } else {
                        HDF_SORTUP.0
                    };
                }
                SendMessageW(
                    header,
                    HDM_SETITEMW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw const item) as isize)),
                );
            }
        }
    }
}

impl State {
    pub(super) fn select_history(&self, hwnd: HWND, range: Option<HistoryRange>) {
        self.table.history_range.set(range);
        self.connections.close();
        self.actions.feedback(l10n::text(if range.is_some() {
            "ui.history_is_grouped_by_process_name_process_actions_and_live_connections_are_unavailable"
        } else {
            "ui.right_click_a_specific_member_to_locate_its_file_view_properties_or_end_that_process_ins"
        }).into());
        self.render(hwnd);
    }

    pub(super) fn select_sort(&self, hwnd: HWND, sort: ProcessSort) {
        {
            let mut settings = self.settings.borrow_mut();
            TableQuery::new(&settings, self.table.history_range.get())
                .select_sort(&mut settings, sort);
        }
        self.save(hwnd);
        self.render(hwnd);
    }

    pub(super) fn toggle(&self, hwnd: HWND, index: i32) {
        let Some(activation) = self.table.activate(index) else {
            return;
        };
        if let RowActivation::Process(identity) = activation {
            self.connections.identity.replace(identity);
            self.connections.open.set(true);
        }
        self.render(hwnd);
    }

    pub(super) fn toggle_connections(&self, hwnd: HWND, selected: i32) {
        if self.table.history_range.get().is_some() {
            return;
        }
        if self.connections.open.replace(!self.connections.open.get()) {
            self.connections.identity.replace(None);
        } else {
            self.toggle(hwnd, selected);
        }
        self.render_connections();
        self.layout(hwnd);
    }
}
