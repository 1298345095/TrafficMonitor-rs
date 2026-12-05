//! Settings editing rules independent of Reactor, window handles, and monitor snapshots.
use super::super::{DeviceChoice, DisplayDraft, SavedSettings, SettingsRequest};
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MonitorItem},
    localization::{LanguageSettings, LanguageStore, text as tr},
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
    pub(super) display: DisplayDraft,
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
        draft.display.gpu_session = gpu_session.map(str::to_owned);
        draft
            .baseline_gpu_session
            .clone_from(&draft.display.gpu_session);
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
            display: DisplayDraft::new(settings, None),
        }
    }

    /// Freeze the edited values and only the optional preferences that actually changed.
    pub(super) fn save_request(&self) -> Result<SettingsRequest, String> {
        SettingsRequest::new(
            &self.baseline,
            self.baseline_gpu_session.as_deref(),
            &self.display,
            self.language_change(),
            (self.silent_startup != self.baseline_silent_startup).then_some(self.silent_startup),
        )
    }

    /// Update untouched controls from the applied values, retaining edits made after Apply.
    pub(super) fn acknowledge_saved(
        &mut self,
        submitted: &DisplayDraft,
        saved: SavedSettings,
    ) -> bool {
        let (settings, gpu_session, language, silent_startup) = saved;
        self.display.rebase(
            submitted,
            DisplayDraft::new(&settings, gpu_session.as_deref()),
        );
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

    /// Refresh each control from the newest snapshot unless the user has edited it.
    pub(super) fn refresh(
        &mut self,
        display: &DisplaySettings,
        silent_startup: bool,
        gpu_session: Option<&str>,
        root: Option<&std::path::Path>,
    ) {
        if self.baseline == *display
            && self.baseline_silent_startup == silent_startup
            && self.baseline_gpu_session.as_deref() == gpu_session
        {
            return;
        }
        if self.language == self.baseline_language {
            self.reload_language(root);
        }
        self.display.rebase(
            &DisplayDraft::new(&self.baseline, self.baseline_gpu_session.as_deref()),
            DisplayDraft::new(display, gpu_session),
        );
        self.baseline.clone_from(display);
        self.baseline_gpu_session = gpu_session.map(str::to_owned);
        if self.silent_startup == self.baseline_silent_startup {
            self.silent_startup = silent_startup;
        }
        self.baseline_silent_startup = silent_startup;
    }

    pub(super) fn dirty(&self) -> bool {
        self.display.candidate().as_ref() != Ok(&self.baseline)
            || self.silent_startup != self.baseline_silent_startup
            || self.display.gpu_session != self.baseline_gpu_session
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
        if let Some(index) = self.display.items.iter().position(|value| *value == item) {
            let destination = if up {
                index.checked_sub(1)
            } else {
                index
                    .checked_add(1)
                    .filter(|next| *next < self.display.items.len())
            };
            if let Some(destination) = destination {
                self.display.items.swap(index, destination);
            }
        }
    }

    pub(super) fn set_item(&mut self, item: MonitorItem, selected: bool) {
        if selected && !self.display.items.contains(&item) {
            self.display.items.push(item);
        }
        if !selected {
            self.display.items.retain(|value| *value != item);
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
    use traffic_monitor_rs::monitor::CpuUsageMethod;

    fn save_against_baseline(draft: &Draft) -> SavedSettings {
        draft
            .save_request()
            .unwrap()
            .resolve(&draft.baseline, draft.baseline_gpu_session.as_deref())
            .unwrap()
    }

    #[test]
    fn draft_roundtrip_and_invalid_input_preserve_settings() {
        let original = DisplaySettings::default()
            .with_cpu_usage_method(CpuUsageMethod::Pdh)
            .with_gpu_device(Some("gpu".into()))
            .with_disk_device(Some("disk".into()));
        let mut draft = Draft::new(&original);
        assert_eq!(draft.display.candidate().unwrap(), original);
        assert!(!draft.dirty());
        draft.display.refresh_ms = Some(750.0);
        let candidate = draft.display.candidate().unwrap();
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
            draft.display.refresh_ms = invalid;
            assert!(draft.display.candidate().is_err());
            assert_eq!(draft.baseline, original);
        }
    }

    #[test]
    fn cpu_usage_method_is_a_revertible_unsaved_draft_choice() {
        let original = DisplaySettings::default();
        let mut draft = Draft::new(&original);
        draft.display.cpu_usage_method = CpuUsageMethod::Pdh;
        assert!(draft.dirty());
        assert_eq!(
            draft.display.candidate().unwrap().cpu_usage_method(),
            CpuUsageMethod::Pdh
        );
        assert_eq!(draft.baseline, original);
        let reverted = Draft::new(&draft.baseline);
        assert!(!reverted.dirty());
        assert_eq!(
            reverted.display.candidate().unwrap().cpu_usage_method(),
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
            draft.display.refresh_ms = Some(750.0);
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
        draft.display.refresh_ms = Some(750.0);
        assert!(draft.display.candidate().is_ok());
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
        let original = draft.display.items.clone();
        draft.set_item(original[0], true);
        assert_eq!(draft.display.items, original);
        for item in original {
            draft.set_item(item, false);
        }
        assert!(draft.display.candidate().is_err());
        draft.set_item(MonitorItem::Memory, true);
        draft.set_item(MonitorItem::Upload, true);
        assert_eq!(
            draft.display.candidate().unwrap().items(),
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
        let first = draft.display.items[0];
        let second = draft.display.items[1];
        draft.move_item(first, true);
        assert!(!draft.dirty());
        draft.move_item(second, true);
        assert_eq!(draft.display.items[0], second);
        assert!(draft.dirty());
        draft.display.refresh_ms = Some(750.0);
        assert_eq!(
            draft.display.candidate().unwrap().taskbar_target(),
            display.taskbar_target()
        );
        assert_eq!(draft.display.gpu_session.as_deref(), Some("session-luid"));
        let reverted = Draft::load(&display, true, Some("session-luid"), None);
        assert!(!reverted.dirty());
        assert_eq!(
            reverted.display.gpu_session.as_deref(),
            Some("session-luid")
        );
    }

    #[test]
    fn taskbar_checkboxes_survive_acknowledgment_and_reject_no_selection() {
        use traffic_monitor_rs::taskbar_target::TaskbarTargetPreference as Target;
        let mut draft = Draft::load(&DisplaySettings::default(), true, None, None);
        let both = Target::Primary.with_checked(&Target::Device("missing".into()), true);
        draft.display.taskbar = Some(both.clone());
        let sent = draft.display.clone();
        let applied = save_against_baseline(&draft);
        draft.display.taskbar = Some(both.with_checked(&Target::Primary, false));
        draft.acknowledge_saved(&sent, applied);
        assert!(draft.dirty());
        assert!(
            draft
                .display
                .candidate()
                .unwrap()
                .taskbar_target()
                .unwrap()
                .includes(&Target::Device("missing".into()))
        );
        draft.display.taskbar = Some(
            draft
                .display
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
        draft.display.native_taskbar_position = Position::BeforeNotificationArea;
        assert!(draft.dirty());
        let sent = draft.display.clone();
        let applied = save_against_baseline(&draft);
        assert_eq!(
            applied.0.native_taskbar_position(),
            Position::BeforeNotificationArea
        );
        draft.display.native_taskbar_position = Position::Left;
        draft.acknowledge_saved(&sent, applied);
        assert!(draft.dirty());
        assert_eq!(
            draft.display.candidate().unwrap().native_taskbar_position(),
            Position::Left
        );
        let saved = display.with_native_taskbar_position(Position::BeforeNotificationArea);
        let mut reopened = Draft::load(&saved, true, None, None);
        assert!(!reopened.dirty());
        reopened.display.refresh_ms = Some(750.0);
        assert_eq!(
            reopened
                .display
                .candidate()
                .unwrap()
                .native_taskbar_position(),
            Position::BeforeNotificationArea
        );
    }

    #[test]
    fn save_acknowledgment_preserves_edits_made_while_saving() {
        let display = DisplaySettings::default();
        let mut draft = Draft::load(&display, true, None, None);
        draft.display.refresh_ms = Some(750.0);
        draft.silent_startup = false;
        draft.language = Some(LanguageSettings::for_language("en-US").unwrap());
        draft.display.gpu = Some("selected-gpu".into());
        draft.display.gpu_session = Some("first-session".into());
        let sent = draft.display.clone();
        let applied = save_against_baseline(&draft);

        draft.display.refresh_ms = Some(1250.0);
        draft.silent_startup = true;
        draft.language = Some(LanguageSettings::for_language("zh-CN").unwrap());
        draft.display.gpu_session = Some("second-session".into());
        assert!(draft.acknowledge_saved(&sent, applied));

        assert!(draft.dirty());
        let (display, session, language, silent_startup) = save_against_baseline(&draft);
        assert_eq!(display.refresh_ms(), 1250);
        assert_eq!(display.gpu_device(), Some("selected-gpu"));
        assert_eq!(session.as_deref(), Some("second-session"));
        assert_eq!(language.unwrap().requested(), "zh-CN");
        assert_eq!(silent_startup, Some(true));
    }

    #[test]
    fn external_settings_refresh_preserves_only_the_edited_fields() {
        let display = DisplaySettings::default();
        let external = display.clone().with_cpu_usage_method(CpuUsageMethod::Pdh);
        let mut draft = Draft::load(&display, true, None, None);
        draft.refresh(&external, false, Some("new-session"), None);
        assert!(!draft.dirty());
        assert_eq!(draft.display.candidate().unwrap(), external);
        assert!(!draft.silent_startup);
        assert_eq!(draft.display.gpu_session.as_deref(), Some("new-session"));

        draft.display.refresh_ms = Some(750.0);
        draft.refresh(&display, true, None, None);
        assert!(draft.dirty());
        assert_eq!(draft.display.candidate().unwrap().refresh_ms(), 750);
        assert_eq!(draft.display.cpu_usage_method, display.cpu_usage_method());
        assert!(draft.silent_startup);
        assert_eq!(draft.display.gpu_session, None);
    }
    #[test]
    fn language_and_login_only_saves_preserve_the_latest_display_and_gpu_session() {
        let original = DisplaySettings::default().with_gpu_device(Some("graphics".into()));
        let latest = original.with_items(vec![MonitorItem::Cpu]).unwrap();
        for edit_language in [false, true] {
            let mut draft = Draft::load(&original, true, Some("first"), None);
            if edit_language {
                draft.language = Some(LanguageSettings::for_language("en-US").unwrap());
            } else {
                draft.silent_startup = false;
            }
            // The owner's shortcut changed display items after the request was sent.
            let sent = draft.display.clone();
            let applied = draft
                .save_request()
                .unwrap()
                .resolve(&latest, Some("second"))
                .unwrap();
            assert_eq!(applied.0, latest);
            assert_eq!(applied.1.as_deref(), Some("second"));
            assert_eq!(applied.2.is_some(), edit_language);
            assert_eq!(applied.3, (!edit_language).then_some(false));
            draft.acknowledge_saved(&sent, applied);
            assert!(!draft.dirty());
            assert_eq!(draft.display.items, [MonitorItem::Cpu]);
            assert_eq!(draft.display.gpu_session.as_deref(), Some("second"));
        }
    }

    #[test]
    fn save_merges_racing_display_edits_and_preserves_a_revert_while_saving() {
        let original = DisplaySettings::default().with_gpu_device(Some("shared".into()));
        let mut draft = Draft::load(&original, true, Some("old"), None);
        draft.display.refresh_ms = Some(750.0);
        draft.display.gpu_session = Some("chosen".into());
        let sent = draft.display.clone();
        let request = draft.save_request().unwrap();
        // The shortcut and import run on the owner before it processes Apply.
        let latest = original
            .with_items(vec![MonitorItem::Memory])
            .unwrap()
            .with_disk_device(Some("disk".into()))
            .with_gpu_device(Some("external".into()));
        let applied = request.resolve(&latest, None).unwrap();
        assert_eq!(applied.0.items(), [MonitorItem::Memory]);
        assert_eq!(applied.0.disk_device(), Some("disk"));
        assert_eq!(applied.0.refresh_ms(), 750);
        assert_eq!(
            (applied.0.gpu_device(), applied.1.as_deref()),
            (Some("shared"), Some("chosen"))
        );
        // Even a return to the pre-save value is a new edit relative to the submitted form.
        draft.display.refresh_ms = Some(f64::from(original.refresh_ms()));
        draft.acknowledge_saved(&sent, applied);
        let (next, session, _, _) = save_against_baseline(&draft);
        assert!(draft.dirty());
        assert_eq!(next.refresh_ms(), original.refresh_ms());
        assert_eq!(next.items(), [MonitorItem::Memory]);
        assert_eq!(next.disk_device(), Some("disk"));
        assert_eq!(session.as_deref(), Some("chosen"));
    }

    #[test]
    fn partial_save_acknowledges_only_the_stores_that_succeeded() {
        let original = DisplaySettings::default();
        let mut draft = Draft::load(&original, false, None, None);
        draft.display.refresh_ms = Some(750.0);
        draft.language = Some(LanguageSettings::for_language("en-US").unwrap());
        draft.silent_startup = true;
        let sent = draft.display.clone();
        let (display, session, language, _) = save_against_baseline(&draft);
        draft.display.refresh_ms = Some(f64::from(original.refresh_ms()));
        // Language and display were written before the login store failed.
        draft.acknowledge_saved(&sent, (display, session, language, None));
        let (display, _, language, silent_startup) = save_against_baseline(&draft);
        assert_eq!(display.refresh_ms(), original.refresh_ms());
        assert!(language.is_none());
        assert_eq!(silent_startup, Some(true));
    }

    #[test]
    fn refreshing_an_incomplete_draft_adopts_independent_changes() {
        let original = DisplaySettings::default();
        let mut draft = Draft::load(&original, false, None, None);
        draft.display.refresh_ms = None;
        let latest = original.with_disk_device(Some("disk".into()));
        draft.refresh(&latest, true, None, None);
        assert_eq!(draft.display.refresh_ms, None);
        assert_eq!(draft.display.disk.as_deref(), Some("disk"));
        assert!(draft.silent_startup);
        assert!(draft.save_request().is_err());
    }
}
