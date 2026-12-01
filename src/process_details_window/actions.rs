//! Frozen process actions and their native confirmation boundary.
use super::{State, wide};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    localization as l10n,
    process_actions::{
        Action, ActionOutcome, ActionRequest, ActionResult, ActionTarget, ActionWorker,
    },
    process_details::format_process_start,
};
use windows::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, IDYES, MB_DEFBUTTON2, MB_ICONWARNING,
            MB_YESNO, MF_GRAYED, MF_SEPARATOR, MF_STRING, MessageBoxW, TPM_RETURNCMD,
            TPM_RIGHTBUTTON, TrackPopupMenu,
        },
    },
    core::PCWSTR,
};

/// Native menu and confirmation are external UI boundaries, replaced only by controlled fixtures.
pub trait ActionDialogs {
    fn choose(&self, hwnd: HWND, target: &ActionTarget, point: POINT) -> Option<Action>;
    fn confirm_end(&self, hwnd: HWND, target: &ActionTarget) -> bool;
}
pub(super) struct NativeActionDialogs;
struct OwnedMenu(HMENU);
impl Drop for OwnedMenu {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns its popup menu and destroys it after tracking ends.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}
impl ActionDialogs for NativeActionDialogs {
    fn choose(&self, hwnd: HWND, target: &ActionTarget, point: POINT) -> Option<Action> {
        // SAFETY: UI thread owns parent/menu; owned target and UTF-16 strings survive modal dispatch.
        unsafe {
            let menu = OwnedMenu(CreatePopupMenu().ok()?);
            let title = wide(&format!(
                "{} — PID {}",
                target.identity.name, target.identity.pid
            ));
            AppendMenuW(menu.0, MF_STRING | MF_GRAYED, 0, PCWSTR(title.as_ptr())).ok()?;
            AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null()).ok()?;
            AppendMenuW(
                menu.0,
                MF_STRING,
                1,
                PCWSTR(wide(l10n::text("ui.open_file_location")).as_ptr()),
            )
            .ok()?;
            AppendMenuW(
                menu.0,
                MF_STRING,
                2,
                PCWSTR(wide(l10n::text("ui.properties")).as_ptr()),
            )
            .ok()?;
            AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null()).ok()?;
            let (flags, label) = if target.identity.started_at_100ns.is_some() {
                (MF_STRING, "结束此进程实例…")
            } else {
                (MF_STRING | MF_GRAYED, "结束进程（创建身份不可用）")
            };
            let label = wide(l10n::text(label));
            AppendMenuW(menu.0, flags, 3, PCWSTR(label.as_ptr())).ok()?;
            match TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                None,
                hwnd,
                None,
            )
            .0
            {
                1 => Some(Action::LocateFile),
                2 => Some(Action::Properties),
                3 => Some(Action::Terminate { confirmed: false }),
                _ => None,
            }
        }
    }
    fn confirm_end(&self, hwnd: HWND, target: &ActionTarget) -> bool {
        let text = wide(&l10n::format(
            "ui.end_this_process_instance_of_pid_started_unsaved_data_may_be_lost",
            &[
                &target.identity.name,
                &target.identity.pid.to_string(),
                &format_process_start(target.identity.started_at_100ns),
            ],
        ));
        // SAFETY: UI-owned parent and frozen owned target; no RefCell borrow crosses MessageBox's loop.
        unsafe {
            MessageBoxW(
                Some(hwnd),
                PCWSTR(text.as_ptr()),
                PCWSTR(wide(l10n::text("ui.end_selected_process")).as_ptr()),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            ) == IDYES
        }
    }
}

pub(super) struct ActionState {
    pub worker: RefCell<ActionWorker>,
    pub dialogs: Rc<dyn ActionDialogs>,
    pub feedback: RefCell<String>,
    pub dirty: Cell<bool>,
}
impl ActionState {
    pub fn new(worker: ActionWorker, dialogs: Rc<dyn ActionDialogs>) -> Self {
        Self { worker: RefCell::new(worker), dialogs,
            feedback: RefCell::new(l10n::text("ui.right_click_a_specific_member_to_locate_its_file_view_properties_or_end_that_process_ins").into()),
            dirty: Cell::new(true) }
    }
    pub fn feedback(&self, message: String) {
        self.feedback.replace(message);
        self.dirty.set(true);
    }
}
impl State {
    pub(super) fn action_result(&self, result: &ActionResult) {
        if matches!(
            result.outcome,
            ActionOutcome::Terminated | ActionOutcome::AlreadyExited
        ) {
            self.model
                .borrow_mut()
                .mark_exited(&result.request.target.identity);
        }
        self.actions.feedback.replace(result.text());
        self.actions.dirty.set(true);
        let log = self.log.borrow().clone();
        if let Some(log) = log {
            let (operation, code) = match &result.outcome {
                ActionOutcome::Failed {
                    operation,
                    windows_error,
                    ..
                } => (operation.as_str(), *windows_error),
                _ => (result.request.action.operation(), None),
            };
            let details = format!(
                "pid={} born={:?} native_operation={} path={:?} {}",
                result.request.target.identity.pid,
                result.request.target.identity.started_at_100ns,
                operation,
                result.request.target.path,
                result.outcome.text()
            );
            if let Ok(mut log) = log.try_borrow_mut() {
                let _ = log.record(Event {
                    level: if matches!(
                        result.outcome,
                        ActionOutcome::Failed { .. }
                            | ActionOutcome::IdentityChanged
                            | ActionOutcome::IdentityUnavailable
                            | ActionOutcome::PathUnavailable(_)
                    ) {
                        Level::Warning
                    } else {
                        Level::Info
                    },
                    module: "process-actions",
                    operation: result.request.action.operation(),
                    result: result.outcome.result(),
                    windows_error: code,
                    details: &details,
                });
            }
        }
    }
    pub(super) fn context_menu(&self, hwnd: HWND, index: i32, point: POINT) {
        if self.table.history_range.get().is_some() {
            self.actions.feedback
                .replace(l10n::text("ui.history_is_grouped_by_process_name_process_actions_and_live_connections_are_unavailable").into());
            self.actions.dirty.set(true);
            self.render(hwnd);
            return;
        }
        let row = self.table.row(index);
        let Some(row) = row else {
            return;
        };
        let target = { ActionTarget::from_row(&self.model.borrow(), &row) };
        let target = match target {
            Ok(target) => target,
            Err(message) => {
                self.actions.feedback.replace(message);
                self.actions.dirty.set(true);
                self.render(hwnd);
                return;
            }
        };
        // Both boundaries may pump native messages; only owned values cross these calls.
        let Some(mut action) = self.actions.dialogs.choose(hwnd, &target, point) else {
            return;
        };
        if matches!(action, Action::Terminate { .. }) {
            let confirmed = self.actions.dialogs.confirm_end(hwnd, &target);
            action = Action::Terminate { confirmed };
        }
        let request = ActionRequest { target, action };
        if matches!(action, Action::Terminate { confirmed: false }) {
            self.action_result(&ActionResult {
                request,
                outcome: ActionOutcome::Cancelled,
            });
        } else {
            // Record the frozen user request before the worker can perform its native effect.
            self.action_result(&ActionResult {
                request: request.clone(),
                outcome: ActionOutcome::Requested,
            });
            let submitted = self.actions.worker.borrow_mut().submit(request.clone());
            match submitted {
                Ok(()) => {}
                Err(message) => self.action_result(&ActionResult {
                    request,
                    outcome: ActionOutcome::Failed {
                        operation: "提交后台操作".into(),
                        windows_error: None,
                        message,
                    },
                }),
            }
        }
        self.render(hwnd);
    }
}
