//! Coordinates the floating window, visibility preferences and recovery access.

use super::{native::show_error, state::WindowState};
use traffic_monitor_rs::{
    display_settings::DisplayContent,
    floating::{
        ALLOW_OUTSIDE_FLOATING, FULLSCREEN_FLOATING, FloatingWindow, LOCK_FLOATING,
        MOUSE_THROUGH_FLOATING, OPACITY_CHOICES, OPACITY_FLOATING, RECOVER_FLOATING, SHOW_FLOATING,
        SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    history::LocalDate,
    host_shortcuts, localization,
    taskbar_appearance::ThemeState,
    tray::RecoveryAccess,
};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsWindowVisible};

impl WindowState {
    pub(super) fn floating_content(&self) -> DisplayContent {
        let items = self
            .floating
            .window
            .borrow()
            .as_ref()
            .and_then(FloatingWindow::skin_items);
        if let Some(items) = items {
            self.preferences
                .display
                .borrow()
                .content_for_items(self.sampling.snapshot.borrow().as_ref(), &items)
                .with_today_traffic(self.today_bytes(LocalDate::now()))
        } else {
            let settings = self.preferences.display.borrow();
            let preferences = self.process.ranking_preferences.borrow();
            let content = host_shortcuts::floating_content(
                &settings,
                self.sampling.snapshot.borrow().as_ref(),
                &self.process.ranking.borrow(),
                preferences.show_process_name,
                self.preferences.skin.borrow().large,
            )
            .with_today_traffic(self.today_bytes(LocalDate::now()));
            self.preferences.taskbar_appearance.borrow().content(
                content,
                self.sampling.snapshot.borrow().as_ref(),
                self.sampling.observation.get(),
                ThemeState::read(),
            )
        }
    }

    pub(super) fn floating_command(&self, hwnd: HWND, command: u16) {
        let result = {
            let floating = self.floating.window.borrow();
            let Some(view) = floating.as_ref() else {
                return;
            };
            let mut settings = view.settings();
            match command {
                SHOW_FLOATING => settings.visible = !settings.visible,
                TOPMOST_FLOATING => settings.always_on_top = !settings.always_on_top,
                LOCK_FLOATING => settings.locked = !settings.locked,
                MOUSE_THROUGH_FLOATING => settings.click_through = !settings.click_through,
                FULLSCREEN_FLOATING => settings.hide_fullscreen = !settings.hide_fullscreen,
                SHOW_TASKBAR => settings.taskbar_visible = !settings.taskbar_visible,
                ALLOW_OUTSIDE_FLOATING => {
                    settings.allow_outside = Some(!settings.allow_outside.unwrap_or(false));
                }
                c if (OPACITY_FLOATING..OPACITY_FLOATING + 4).contains(&c) => {
                    settings.opacity = Some(OPACITY_CHOICES[usize::from(c - OPACITY_FLOATING)]);
                }
                RECOVER_FLOATING => {
                    settings.visible = true;
                    settings.click_through = false;
                    settings.locked = false;
                    settings.position = None;
                }
                _ => return,
            }
            (if command == RECOVER_FLOATING {
                view.recover()
            } else {
                view.apply(settings)
            })
            .map_err(|e| e.to_string())
            .and_then(|()| {
                self.preferences
                    .floating_store
                    .save(&view.settings())
                    .map_err(|e| {
                        localization::format(
                            "ui.applied_to_the_current_floating_window_but_could_not_save_to",
                            &[
                                &self.preferences.floating_store.path().display().to_string(),
                                &e.to_string(),
                            ],
                        )
                    })
            })
        };
        if let Err(error) = result {
            self.failure("floating_settings", &error);
            show_error(&localization::format(
                "ui.could_not_save_or_apply_floating_window_settings",
                &[&error],
            ));
        } else {
            self.floating.activation_pending.set(false);
        }
        if command == SHOW_TASKBAR {
            if let Err(error) = self.apply_floating_taskbar_visibility(hwnd) {
                self.failure("detach_taskbar", error);
            }
        }
        self.reconcile_tray(hwnd);
    }

    pub(super) fn apply_floating_taskbar_visibility(&self, hwnd: HWND) -> Result<(), String> {
        let enabled = self
            .floating
            .window
            .borrow()
            .as_ref()
            .is_none_or(|v| v.settings().taskbar_visible);
        let detached = if enabled {
            Ok(())
        } else {
            self.taskbar.unavailable_since.set(None);
            let mut slot = self.taskbar.display.borrow_mut();
            let released = slot
                .as_mut()
                .map_or(Ok(()), |taskbar| taskbar.try_detach().map(|_| ()));
            if released.is_ok() {
                slot.take();
            }
            released
        };
        self.reconcile_taskbar(hwnd);
        detached
    }

    pub(super) fn save_floating(&self) {
        if self.floating.activation_pending.get() {
            return;
        }
        let result = self
            .floating
            .window
            .borrow()
            .as_ref()
            .map(|view| self.preferences.floating_store.save(&view.settings()));
        if let Some(Err(error)) = result {
            self.failure("save_floating", error);
        }
    }

    pub(super) fn floating_menu(&self) {
        use windows::Win32::UI::WindowsAndMessaging::{
            CheckMenuItem, MF_BYCOMMAND, MF_CHECKED, MF_UNCHECKED,
        };
        if let Some(view) = self.floating.window.borrow().as_ref() {
            let s = view.settings();
            if let Some(options) = self.windows.options.borrow().as_ref() {
                options.update_window(&s);
            }
            for (command, checked) in [
                (SHOW_FLOATING, s.visible),
                (TOPMOST_FLOATING, s.always_on_top),
                (LOCK_FLOATING, s.locked),
                (MOUSE_THROUGH_FLOATING, s.click_through),
                (FULLSCREEN_FLOATING, s.hide_fullscreen),
                (SHOW_TASKBAR, s.taskbar_visible),
                (ALLOW_OUTSIDE_FLOATING, s.allow_outside.unwrap_or(false)),
                (OPACITY_FLOATING, s.opacity.unwrap_or(100) == 100),
                (OPACITY_FLOATING + 1, s.opacity == Some(80)),
                (OPACITY_FLOATING + 2, s.opacity == Some(60)),
                (OPACITY_FLOATING + 3, s.opacity == Some(40)),
            ] {
                // SAFETY: the controller owns its live popup menu; these are value-only item updates.
                unsafe {
                    CheckMenuItem(
                        self.popup,
                        u32::from(command),
                        (MF_BYCOMMAND | if checked { MF_CHECKED } else { MF_UNCHECKED }).0,
                    );
                }
            }
        }
        self.update_tray_menu();
    }

    pub(super) fn recovery_access(&self) -> RecoveryAccess {
        let taskbar_operable = self.taskbar.display.borrow().as_ref().is_some_and(|view| {
            view.status()
                .is_ok_and(|status| status.visible && status.is_child)
        });
        let floating_operable = self.floating.window.borrow().as_ref().is_some_and(|view| {
            // Locked windows still expose their context menu; click-through and hidden windows do not.
            // SAFETY: this is the floating view's live HWND; the query does not mutate the view.
            !view.settings().click_through && unsafe { IsWindowVisible(view.hwnd()).as_bool() }
        });
        RecoveryAccess {
            taskbar_operable,
            floating_operable,
        }
    }
}
