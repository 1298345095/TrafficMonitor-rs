//! Display fields edited by the settings window and merged on the controller thread.
use super::SavedSettings;
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    localization::{LanguageSettings, text as tr},
    monitor::CpuUsageMethod,
};

#[derive(Clone)]
pub(crate) struct DisplayDraft {
    pub(crate) items: Vec<MonitorItem>,
    pub(crate) network_unit: NetworkUnit,
    pub(crate) memory_unit: MemoryUnit,
    pub(crate) refresh_ms: Option<f64>,
    pub(crate) cpu_usage_method: CpuUsageMethod,
    pub(crate) gpu: Option<String>,
    pub(crate) gpu_session: Option<String>,
    pub(crate) disk: Option<String>,
    pub(crate) taskbar: Option<traffic_monitor_rs::taskbar_target::TaskbarTargetPreference>,
    pub(crate) native_taskbar_position: traffic_monitor_rs::display_settings::NativeTaskbarPosition,
}

impl DisplayDraft {
    pub(crate) fn new(settings: &DisplaySettings, gpu_session: Option<&str>) -> Self {
        Self {
            items: settings.items().to_vec(),
            network_unit: settings.network_unit(),
            memory_unit: settings.memory_unit(),
            refresh_ms: Some(f64::from(settings.refresh_ms())),
            cpu_usage_method: settings.cpu_usage_method(),
            gpu: settings.gpu_device().map(str::to_owned),
            gpu_session: gpu_session.map(str::to_owned),
            disk: settings.disk_device().map(str::to_owned),
            taskbar: settings.taskbar_target().cloned(),
            native_taskbar_position: settings.native_taskbar_position(),
        }
    }

    pub(crate) fn candidate(&self) -> Result<DisplaySettings, String> {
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

    /// Keep local edits (including incomplete input), adopting untouched fields from the owner.
    pub(crate) fn rebase(&mut self, baseline: &Self, latest: Self) {
        fn adopt<T: PartialEq>(edited: &mut T, baseline: &T, latest: T) {
            if edited == baseline {
                *edited = latest;
            }
        }
        adopt(&mut self.items, &baseline.items, latest.items);
        adopt(
            &mut self.network_unit,
            &baseline.network_unit,
            latest.network_unit,
        );
        adopt(
            &mut self.memory_unit,
            &baseline.memory_unit,
            latest.memory_unit,
        );
        adopt(
            &mut self.refresh_ms,
            &baseline.refresh_ms,
            latest.refresh_ms,
        );
        adopt(
            &mut self.cpu_usage_method,
            &baseline.cpu_usage_method,
            latest.cpu_usage_method,
        );
        // A session LUID identifies a particular instance of the chosen hardware key.
        if self.gpu == baseline.gpu && self.gpu_session == baseline.gpu_session {
            self.gpu = latest.gpu;
            self.gpu_session = latest.gpu_session;
        }
        adopt(&mut self.disk, &baseline.disk, latest.disk);
        adopt(&mut self.taskbar, &baseline.taskbar, latest.taskbar);
        adopt(
            &mut self.native_taskbar_position,
            &baseline.native_taskbar_position,
            latest.native_taskbar_position,
        );
    }
}

struct DisplayEdit {
    baseline: DisplayDraft,
    edited: DisplayDraft,
}

pub(crate) struct SettingsRequest {
    display: Option<DisplayEdit>,
    language: Option<LanguageSettings>,
    silent_startup: Option<bool>,
}

impl SettingsRequest {
    pub(crate) fn new(
        baseline: &DisplaySettings,
        baseline_session: Option<&str>,
        edited: &DisplayDraft,
        language: Option<LanguageSettings>,
        silent_startup: Option<bool>,
    ) -> Result<Self, String> {
        let display_changed =
            edited.candidate()? != *baseline || edited.gpu_session.as_deref() != baseline_session;
        Ok(Self {
            display: display_changed.then(|| DisplayEdit {
                baseline: DisplayDraft::new(baseline, baseline_session),
                edited: edited.clone(),
            }),
            language,
            silent_startup,
        })
    }

    pub(crate) fn resolve(
        self,
        current: &DisplaySettings,
        current_session: Option<&str>,
    ) -> Result<SavedSettings, String> {
        let (display, gpu_session) = if let Some(mut edit) = self.display {
            edit.edited
                .rebase(&edit.baseline, DisplayDraft::new(current, current_session));
            (edit.edited.candidate()?, edit.edited.gpu_session)
        } else {
            (current.clone(), current_session.map(str::to_owned))
        };
        Ok((display, gpu_session, self.language, self.silent_startup))
    }
}
