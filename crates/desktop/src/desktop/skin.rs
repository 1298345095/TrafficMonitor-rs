//! Applies skin preferences to the floating presentation.

use super::state::WindowState;
use traffic_monitor_rs::{
    localization,
    skins::{LARGE_SKIN, LegacySkin, RESET_SKIN, SkinSettings, SkinThemeSettings},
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
        // Validate preferences before replacing live native resources.
        if let Some(font) = &settings.font
            && (!(1..=200).contains(&font.points) || font.style > 15 || font.name.is_empty())
        {
            return Err(localization::text(
                "ui.font_size_must_be_1_200_style_0_15_and_the_name_must_not_be_empty",
            )
            .into());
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
        Ok(())
    }

    pub(super) fn skin_command(&self, command: u16) {
        let mut settings = self.preferences.skin.borrow().clone();
        match command {
            LARGE_SKIN => settings.large = !settings.large,
            RESET_SKIN => {
                settings = SkinSettings::default();
                let theme = SkinThemeSettings::default();
                if let Err(error) = self.preferences.skin_theme_store.save(&theme) {
                    self.failure("skin_theme_save", error);
                    return;
                }
                self.preferences.skin_theme.replace(theme);
            }
            _ => return,
        }
        if let Err(error) = self.apply_skin(settings, true) {
            self.failure("skin_apply", error);
        }
    }
    pub(super) fn skin_theme_changed(&self) {
        if !self.preferences.skin_theme.borrow().auto_adapt {
            return;
        }
        let settings = self.preferences.skin.borrow().clone();
        if let Err(error) = self.apply_skin(settings, false) {
            self.failure("skin_theme_apply", &error);
        }
    }
}
