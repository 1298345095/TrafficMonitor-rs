//! Settings editing rules independent of Reactor, window handles, and monitor snapshots.
use super::super::{DeviceChoice, SavedSettings};
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    localization::{LanguageSettings, LanguageStore, text as tr},
    monitor::CpuUsageMethod,
};

/// Draft ownership stays with the window; sampling and navigation never rebuild it.
#[derive(Clone)]
pub(super) struct Draft {
    baseline: DisplaySettings,
    baseline_silent_startup: bool,
    pub(super) silent_startup: bool,
    baseline_gpu_session: Option<String>,
    baseline_language: Option<LanguageSettings>,
    pub(super) language: Option<LanguageSettings>,
    pub(super) language_error: Option<String>,
    pub(super) items: Vec<MonitorItem>,
    pub(super) network_unit: NetworkUnit,
    pub(super) memory_unit: MemoryUnit,
    pub(super) refresh_ms: Option<f64>,
    pub(super) cpu_usage_method: CpuUsageMethod,
    pub(super) gpu: Option<String>,
    pub(super) gpu_session: Option<String>,
    pub(super) disk: Option<String>,
    pub(super) taskbar: Option<traffic_monitor_rs::taskbar_target::TaskbarTargetPreference>,
    pub(super) native_taskbar_position: traffic_monitor_rs::display_settings::NativeTaskbarPosition,
}

impl Draft {
    pub(super) fn load(
        display: &DisplaySettings,
        silent_startup: bool,
        gpu_session: Option<&str>,
        root: Option<&std::path::Path>,
    ) -> Self {
        let mut draft = Self::new(display);
        draft.baseline_silent_startup = silent_startup;
        draft.silent_startup = silent_startup;
        draft.gpu_session = gpu_session.map(str::to_owned);
        draft.baseline_gpu_session.clone_from(&draft.gpu_session);
        draft.reload_language(root);
        draft
    }

    fn new(settings: &DisplaySettings) -> Self {
        Self {
            baseline: settings.clone(),
            baseline_silent_startup: false,
            silent_startup: false,
            baseline_gpu_session: None,
            baseline_language: Some(LanguageSettings::default()),
            language: Some(LanguageSettings::default()),
            language_error: None,
            items: settings.items().to_vec(),
            network_unit: settings.network_unit(),
            memory_unit: settings.memory_unit(),
            refresh_ms: Some(f64::from(settings.refresh_ms())),
            cpu_usage_method: settings.cpu_usage_method(),
            gpu: settings.gpu_device().map(str::to_owned),
            gpu_session: None,
            disk: settings.disk_device().map(str::to_owned),
            taskbar: settings.taskbar_target().cloned(),
            native_taskbar_position: settings.native_taskbar_position(),
        }
    }

    fn candidate(&self) -> Result<DisplaySettings, String> {
        if let Some(target) = &self.taskbar {
            target.validate()?;
        }
        let interval = self
            .refresh_ms
            .filter(|v| v.is_finite() && v.fract() == 0.0 && (250.0..=3000.0).contains(v))
            .ok_or_else(|| {
                tr("ui.the_interval_must_be_an_integer_from_250_to_3000_ms").to_owned()
            })?;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "finite integral milliseconds validated above"
        )]
        DisplaySettings::new(
            self.items.clone(),
            self.network_unit,
            self.memory_unit,
            interval as u32,
        )
        .map(|value| {
            value
                .with_cpu_usage_method(self.cpu_usage_method)
                .with_gpu_device(self.gpu.clone())
                .with_disk_device(self.disk.clone())
                .with_taskbar_target(self.taskbar.clone())
                .with_native_taskbar_position(self.native_taskbar_position)
        })
    }

    /// Freeze the edited values and only the optional preferences that actually changed.
    pub(super) fn save_request(&self) -> Result<SavedSettings, String> {
        Ok((
            self.candidate()?,
            self.gpu_session.clone(),
            self.language_change(),
            (self.silent_startup != self.baseline_silent_startup).then_some(self.silent_startup),
        ))
    }

    /// Advance the saved baseline while preserving edits made after the request was sent.
    pub(super) fn acknowledge_saved(&mut self, saved: SavedSettings) -> bool {
        let (settings, gpu_session, language, silent_startup) = saved;
        self.baseline = settings;
        self.baseline_gpu_session = gpu_session;
        if let Some(enabled) = silent_startup {
            self.baseline_silent_startup = enabled;
        }
        let language_changed = language.is_some();
        if let Some(language) = language {
            self.baseline_language = Some(language);
            self.language_error = None;
        }
        language_changed
    }

    /// Adopt externally saved preferences only when no local edits would be lost.
    pub(super) fn refresh(
        &mut self,
        display: &DisplaySettings,
        silent_startup: bool,
        gpu_session: Option<&str>,
        root: Option<&std::path::Path>,
    ) {
        if !self.dirty()
            && (self.baseline != *display
                || self.baseline_silent_startup != silent_startup
                || self.baseline_gpu_session.as_deref() != gpu_session)
        {
            *self = Self::load(display, silent_startup, gpu_session, root);
        }
    }

    pub(super) fn dirty(&self) -> bool {
        self.candidate().as_ref() != Ok(&self.baseline)
            || self.silent_startup != self.baseline_silent_startup
            || self.gpu_session != self.baseline_gpu_session
            || self.language != self.baseline_language
    }

    pub(super) fn reload_language(&mut self, root: Option<&std::path::Path>) {
        match root.map(|root| LanguageStore::new(root).load()).transpose() {
            Ok(language) => {
                self.language = Some(language.unwrap_or_default());
                self.language_error = None;
            }
            Err(error) => {
                self.language = None;
                self.language_error = Some(error.to_string());
            }
        }
        self.baseline_language.clone_from(&self.language);
    }

    pub(super) fn language_choices(&self) -> Vec<LanguageSettings> {
        let mut choices = vec![
            LanguageSettings::default(),
            LanguageSettings::for_language("zh-CN").expect("built-in language"),
            LanguageSettings::for_language("en-US").expect("built-in language"),
        ];
        // Keep imported tags and their legacy metadata until explicitly replaced by the user.
        for saved in self.baseline_language.iter().chain(&self.language) {
            if let Some(choice) = choices
                .iter_mut()
                .find(|choice| choice.requested() == saved.requested())
            {
                *choice = saved.clone();
            } else {
                choices.push(saved.clone());
            }
        }
        choices
    }

    fn language_change(&self) -> Option<LanguageSettings> {
        (self.language != self.baseline_language)
            .then(|| self.language.clone())
            .flatten()
    }

    pub(super) fn move_item(&mut self, item: MonitorItem, up: bool) {
        if let Some(index) = self.items.iter().position(|value| *value == item) {
            let destination = if up {
                index.checked_sub(1)
            } else {
                index.checked_add(1).filter(|next| *next < self.items.len())
            };
            if let Some(destination) = destination {
                self.items.swap(index, destination);
            }
        }
    }

    pub(super) fn set_item(&mut self, item: MonitorItem, selected: bool) {
        if selected && !self.items.contains(&item) {
            self.items.push(item);
        }
        if !selected {
            self.items.retain(|value| *value != item);
        }
    }
}

pub(super) fn retained_choices(
    choices: &[DeviceChoice],
    key: Option<&str>,
    session: Option<&str>,
) -> Vec<DeviceChoice> {
    let mut choices = choices.to_vec();
    if !choices
        .iter()
        .any(|choice| choice.key.as_deref() == key && choice.session.as_deref() == session)
    {
        choices.push(DeviceChoice {
            key: key.map(str::to_owned),
            session: session.map(str::to_owned),
            label: tr("ui.selected_device_unavailable_selection_retained").into(),
        });
    }
    choices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_roundtrip_and_invalid_input_preserve_settings() {
        let original = DisplaySettings::default()
            .with_cpu_usage_method(CpuUsageMethod::Pdh)
            .with_gpu_device(Some("gpu".into()))
            .with_disk_device(Some("disk".into()));
        let mut draft = Draft::new(&original);
        assert_eq!(draft.candidate().unwrap(), original);
        assert!(!draft.dirty());
        draft.refresh_ms = Some(750.0);
        let candidate = draft.candidate().unwrap();
        assert_eq!(candidate.refresh_ms(), 750);
        assert_eq!(candidate.cpu_usage_method(), CpuUsageMethod::Pdh);
        assert_eq!(candidate.gpu_device(), Some("gpu"));
        assert_eq!(candidate.disk_device(), Some("disk"));
        for invalid in [
            None,
            Some(f64::NAN),
            Some(249.0),
            Some(3001.0),
            Some(1000.5),
        ] {
            draft.refresh_ms = invalid;
            assert!(draft.candidate().is_err());
            assert_eq!(draft.baseline, original);
        }
    }

    #[test]
    fn cpu_usage_method_is_a_revertible_unsaved_draft_choice() {
        let original = DisplaySettings::default();
        let mut draft = Draft::new(&original);
        draft.cpu_usage_method = CpuUsageMethod::Pdh;
        assert!(draft.dirty());
        assert_eq!(
            draft.candidate().unwrap().cpu_usage_method(),
            CpuUsageMethod::Pdh
        );
        assert_eq!(draft.baseline, original);
        let reverted = Draft::new(&draft.baseline);
        assert!(!reverted.dirty());
        assert_eq!(
            reverted.candidate().unwrap().cpu_usage_method(),
            CpuUsageMethod::CpuTime
        );
    }

    #[test]
    fn general_settings_retain_imported_language_until_explicitly_saved() {
        let root = std::env::temp_dir().join(format!("tm-inline-language-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let store = LanguageStore::new(&root);
        for source in ["fr-FR|Français|Translator", "en-US|English|Translator"] {
            let saved = LanguageSettings::from_legacy(source).unwrap();
            store.save(&saved).unwrap();
            let original = std::fs::read(store.path()).unwrap();
            let display = DisplaySettings::default();
            let mut draft = Draft::load(&display, true, None, Some(&root));
            assert!(!draft.dirty());
            assert_eq!(draft.language, Some(saved.clone()));
            let choices = draft.language_choices();
            assert_eq!(
                choices
                    .iter()
                    .filter(|choice| choice.requested() == saved.requested())
                    .count(),
                1
            );
            assert!(choices.contains(&saved));
            draft.refresh_ms = Some(750.0);
            assert!(draft.dirty());
            assert!(draft.language_change().is_none());
            draft.language = Some(LanguageSettings::default());
            assert_eq!(draft.language_change(), Some(LanguageSettings::default()));
            assert_eq!(std::fs::read(store.path()).unwrap(), original);
            let reverted = Draft::load(&display, true, None, Some(&root));
            assert!(!reverted.dirty());
            assert_eq!(reverted.language, Some(saved.clone()));
            // An in-flight save acknowledgment can change the baseline after a further edit.
            draft.baseline_language = Some(LanguageSettings::default());
            draft.language = Some(saved.clone());
            assert!(draft.language_choices().contains(&saved));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unreadable_language_does_not_block_other_settings_or_get_silently_replaced() {
        let root =
            std::env::temp_dir().join(format!("tm-inline-language-invalid-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let store = LanguageStore::new(&root);
        std::fs::write(store.path(), b"invalid language file").unwrap();
        let display = DisplaySettings::default();
        let mut draft = Draft::load(&display, true, None, Some(&root));
        assert!(draft.language_error.is_some());
        assert!(draft.language.is_none());
        assert!(!draft.dirty());
        draft.refresh_ms = Some(750.0);
        assert!(draft.candidate().is_ok());
        assert!(draft.language_change().is_none());
        draft.language = Some(LanguageSettings::default());
        assert_eq!(draft.language_change(), Some(LanguageSettings::default()));
        assert_eq!(
            std::fs::read(store.path()).unwrap(),
            b"invalid language file"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn item_edits_preserve_order_and_reject_empty_selection() {
        let mut draft = Draft::new(&DisplaySettings::default());
        let original = draft.items.clone();
        draft.set_item(original[0], true);
        assert_eq!(draft.items, original);
        for item in original {
            draft.set_item(item, false);
        }
        assert!(draft.candidate().is_err());
        draft.set_item(MonitorItem::Memory, true);
        draft.set_item(MonitorItem::Upload, true);
        assert_eq!(
            draft.candidate().unwrap().items(),
            &[MonitorItem::Memory, MonitorItem::Upload]
        );
    }

    #[test]
    fn device_inventory_gaps_retain_explicit_session_choice() {
        let automatic = DeviceChoice {
            key: None,
            session: None,
            label: "auto".into(),
        };
        let choices = retained_choices(&[automatic], Some("gpu"), Some("luid"));
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[1].session.as_deref(), Some("luid"));
    }

    #[test]
    fn reordering_and_revert_preserve_explicit_gpu_session_and_taskbar() {
        use traffic_monitor_rs::taskbar_target::TaskbarTargetPreference;
        let display = DisplaySettings::default()
            .with_gpu_device(Some("duplicate-gpu".into()))
            .with_taskbar_target(Some(TaskbarTargetPreference::Device(
                "missing-monitor".into(),
            )));
        let mut draft = Draft::load(&display, true, Some("session-luid"), None);
        assert!(!draft.dirty());
        let first = draft.items[0];
        let second = draft.items[1];
        draft.move_item(first, true);
        assert!(!draft.dirty());
        draft.move_item(second, true);
        assert_eq!(draft.items[0], second);
        assert!(draft.dirty());
        draft.refresh_ms = Some(750.0);
        assert_eq!(
            draft.candidate().unwrap().taskbar_target(),
            display.taskbar_target()
        );
        assert_eq!(draft.gpu_session.as_deref(), Some("session-luid"));
        let reverted = Draft::load(&display, true, Some("session-luid"), None);
        assert!(!reverted.dirty());
        assert_eq!(reverted.gpu_session.as_deref(), Some("session-luid"));
    }

    #[test]
    fn taskbar_checkboxes_survive_acknowledgment_and_reject_no_selection() {
        use traffic_monitor_rs::taskbar_target::TaskbarTargetPreference as Target;
        let mut draft = Draft::load(&DisplaySettings::default(), true, None, None);
        let both = Target::Primary.with_checked(&Target::Device("missing".into()), true);
        draft.taskbar = Some(both.clone());
        let request = draft.save_request().unwrap();
        draft.taskbar = Some(both.with_checked(&Target::Primary, false));
        draft.acknowledge_saved(request);
        assert!(draft.dirty());
        assert!(
            draft
                .candidate()
                .unwrap()
                .taskbar_target()
                .unwrap()
                .includes(&Target::Device("missing".into()))
        );
        draft.taskbar = Some(
            draft
                .taskbar
                .clone()
                .unwrap()
                .with_checked(&Target::Device("missing".into()), false),
        );
        assert!(draft.save_request().is_err());
    }

    #[test]
    fn native_position_tracks_edits_across_save_acknowledgment_and_revert() {
        use traffic_monitor_rs::display_settings::NativeTaskbarPosition as Position;
        let display = DisplaySettings::default();
        let mut draft = Draft::load(&display, true, None, None);
        draft.native_taskbar_position = Position::BeforeNotificationArea;
        assert!(draft.dirty());
        let request = draft.save_request().unwrap();
        assert_eq!(
            request.0.native_taskbar_position(),
            Position::BeforeNotificationArea
        );
        draft.native_taskbar_position = Position::Left;
        draft.acknowledge_saved(request);
        assert!(draft.dirty());
        assert_eq!(
            draft.candidate().unwrap().native_taskbar_position(),
            Position::Left
        );
        let saved = display.with_native_taskbar_position(Position::BeforeNotificationArea);
        let mut reopened = Draft::load(&saved, true, None, None);
        assert!(!reopened.dirty());
        reopened.refresh_ms = Some(750.0);
        assert_eq!(
            reopened.candidate().unwrap().native_taskbar_position(),
            Position::BeforeNotificationArea
        );
    }

    #[test]
    fn save_acknowledgment_preserves_edits_made_while_saving() {
        let display = DisplaySettings::default();
        let mut draft = Draft::load(&display, true, None, None);
        draft.refresh_ms = Some(750.0);
        draft.silent_startup = false;
        draft.language = Some(LanguageSettings::for_language("en-US").unwrap());
        draft.gpu = Some("selected-gpu".into());
        draft.gpu_session = Some("first-session".into());
        let request = draft.save_request().unwrap();

        draft.refresh_ms = Some(1250.0);
        draft.silent_startup = true;
        draft.language = Some(LanguageSettings::for_language("zh-CN").unwrap());
        draft.gpu_session = Some("second-session".into());
        assert!(draft.acknowledge_saved(request));

        assert!(draft.dirty());
        let (display, session, language, silent_startup) = draft.save_request().unwrap();
        assert_eq!(display.refresh_ms(), 1250);
        assert_eq!(display.gpu_device(), Some("selected-gpu"));
        assert_eq!(session.as_deref(), Some("second-session"));
        assert_eq!(language.unwrap().requested(), "zh-CN");
        assert_eq!(silent_startup, Some(true));
    }

    #[test]
    fn external_settings_refresh_only_replaces_a_clean_draft() {
        let display = DisplaySettings::default();
        let external = display.clone().with_cpu_usage_method(CpuUsageMethod::Pdh);
        let mut draft = Draft::load(&display, true, None, None);
        draft.refresh(&external, false, Some("new-session"), None);
        assert!(!draft.dirty());
        assert_eq!(draft.candidate().unwrap(), external);
        assert!(!draft.silent_startup);
        assert_eq!(draft.gpu_session.as_deref(), Some("new-session"));

        draft.refresh_ms = Some(750.0);
        draft.refresh(&display, true, None, None);
        assert!(draft.dirty());
        assert_eq!(draft.candidate().unwrap().refresh_ms(), 750);
        assert_eq!(draft.cpu_usage_method, CpuUsageMethod::Pdh);
        assert!(!draft.silent_startup);
        assert_eq!(draft.gpu_session.as_deref(), Some("new-session"));
    }
}
