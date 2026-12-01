//! Applies skin preferences to the floating presentation.

use super::state::WindowState;
use crate::skin_window::{APPLY_SKIN, SkinWindow};
use traffic_monitor_rs::{
    localization,
    skins::{CHOOSE_SKIN, LARGE_SKIN, LegacySkin, RESET_SKIN, SkinSettings, SkinThemeSettings},
};

impl WindowState {
    pub(super) fn apply_skin(&self, mut settings: SkinSettings, save: bool) -> Result<(), String> {
        settings.validate().map_err(|error| error.to_string())?;
        let effective = self
            .preferences
            .skin_theme
            .borrow()
            .selection(
                &settings,
                traffic_monitor_rs::taskbar_appearance::ThemeState::read().light,
            )
            .map_err(|e| e.to_string())?;
        let model = effective
            .directory
            .as_ref()
            .map(|path| LegacySkin::read(path))
            .transpose()
            .map_err(|e| e.to_string())?;
        let relative_choice = settings
            .directory
            .as_ref()
            .is_some_and(|path| path.is_relative());
        if let Some(model) = model
            .as_ref()
            .filter(|_| relative_choice && !self.preferences.skin_theme.borrow().auto_adapt)
        {
            settings.directory = Some(model.directory.clone());
        }
        let warnings = model
            .as_ref()
            .map_or_else(String::new, |skin| skin.warnings.join("\r\n"));
        // Validate preferences before replacing live native resources.
        if let Some(font) = &settings.font {
            if !(1..=200).contains(&font.points) || font.style > 15 || font.name.is_empty() {
                return Err(localization::text(
                    "ui.font_size_must_be_1_200_style_0_15_and_the_name_must_not_be_empty",
                )
                .into());
            }
        }
        if let Some(view) = self.floating.window.borrow().as_ref() {
            view.set_skin(model, effective).map_err(|e| {
                localization::format(
                    "ui.could_not_load_the_background_or_apply_the_skin",
                    &[&e.to_string()],
                )
            })?;
        }
        self.preferences.skin.replace(settings.clone());
        if save {
            self.preferences.skin_store.save(&settings).map_err(|e| {
                localization::format(
                    "ui.appearance_applied_but_could_not_be_saved",
                    &[&e.to_string()],
                )
            })?;
        }
        if let Some(view) = self.floating.window.borrow().as_ref() {
            view.update(self.floating_content())
                .map_err(|e| e.to_string())?;
        }
        if let Some(window) = self.windows.skin.borrow().as_ref() {
            window.result(&localization::format(
                if save {
                    "ui.applied_and_saved_with_details"
                } else {
                    "ui.applied_with_details"
                },
                &[&warnings],
            ));
        }
        Ok(())
    }

    pub(super) fn skin_command(&self, command: u16) {
        if command == CHOOSE_SKIN {
            if let Some(window) = self.windows.skin.borrow().as_ref() {
                window.set_theme(&self.preferences.skin_theme.borrow());
                window.show(&self.preferences.skin.borrow());
            }
            return;
        }
        let candidate = match command {
            APPLY_SKIN => self.windows.skin.borrow().as_ref().map_or_else(
                || Err(localization::text("ui.the_skin_settings_window_is_unavailable").into()),
                SkinWindow::candidate,
            ),
            LARGE_SKIN => {
                let mut settings = self.preferences.skin.borrow().clone();
                settings.large = !settings.large;
                Ok(settings)
            }
            RESET_SKIN => Ok(SkinSettings::default()),
            _ => return,
        };
        let settings = match candidate {
            Ok(settings) => settings,
            Err(error) => {
                if let Some(window) = self.windows.skin.borrow().as_ref() {
                    window.result(&error);
                }
                return;
            }
        };
        if matches!(command, APPLY_SKIN | RESET_SKIN) {
            let theme = if command == RESET_SKIN {
                SkinThemeSettings::default()
            } else {
                let window = self.windows.skin.borrow();
                let Some(window) = window.as_ref() else {
                    return;
                };
                window.theme_candidate()
            };
            if let Err(error) = self.preferences.skin_theme_store.save(&theme) {
                self.failure("skin_theme_save", error.to_string());
                if let Some(window) = self.windows.skin.borrow().as_ref() {
                    window.result(&localization::format(
                        "ui.theme_skin_choices_were_not_saved_or_applied",
                        &[&error.to_string()],
                    ));
                }
                return;
            }
            self.preferences.skin_theme.replace(theme);
        }
        if let Err(error) = self.apply_skin(settings, true) {
            self.failure("skin_apply", &error);
            if let Some(window) = self.windows.skin.borrow().as_ref() {
                window.result(&localization::format(
                    "ui.the_skin_operation_did_not_complete_you_can_edit_the_path_or_restore_the_default_appeara",
                    &[&error],
                ));
            }
        }
    }

    pub(super) fn skin_theme_changed(&self) {
        if !self.preferences.skin_theme.borrow().auto_adapt {
            return;
        }
        let settings = self.preferences.skin.borrow().clone();
        if let Err(error) = self.apply_skin(settings, false) {
            self.failure("skin_theme_apply", &error);
            if let Some(window) = self.windows.skin.borrow().as_ref() {
                window.result(&localization::format(
                    "ui.the_theme_target_could_not_be_loaded_the_current_appearance_is_retained_edit_the_folder",
                    &[&error],
                ));
            }
        }
    }
}
