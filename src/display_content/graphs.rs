//! Graph samples belong to display observations, independently of repaints and units.
use crate::{
    display_settings::MonitorItem,
    monitor::{BaseSnapshot, MemoryReading, Reading},
    taskbar_appearance::{Appearance, ThemeState, item_index},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskbarFrame {
    pub appearance: Appearance,
    pub observation: u64,
    pub theme: ThemeState,
    values: [Option<u16>; 11],
}
impl TaskbarFrame {
    pub(super) fn from_snapshot(
        appearance: &Appearance,
        snapshot: Option<&BaseSnapshot>,
        observation: u64,
        theme: ThemeState,
    ) -> Self {
        let mut values = [None; 11];
        if let Some(snapshot) = snapshot {
            if appearance.graph.network {
                if let Reading::Available(rate) = snapshot.network {
                    let maximum = f64::from(appearance.graph.network_max)
                        * if appearance.graph.network_mib {
                            1_048_576.0
                        } else {
                            1024.0
                        };
                    values[item_index(MonitorItem::Upload)] =
                        ratio(rate.upload_bytes_per_second / maximum * 100.0);
                    values[item_index(MonitorItem::Download)] =
                        ratio(rate.download_bytes_per_second / maximum * 100.0);
                    values[item_index(MonitorItem::TotalSpeed)] = rate
                        .total_bytes_per_second()
                        .and_then(|bytes| ratio(bytes / maximum * 100.0));
                }
            }
            if appearance.graph.utilization {
                for (item, reading) in [
                    (MonitorItem::Cpu, &snapshot.cpu_percent),
                    (MonitorItem::Gpu, &snapshot.gpu.percent),
                    (MonitorItem::Disk, &snapshot.disk.percent),
                ] {
                    if let Reading::Available(percent) = reading {
                        values[item_index(item)] = ratio(*percent);
                    }
                }
                if let MemoryReading::Available {
                    used_bytes,
                    total_bytes,
                } = snapshot.memory
                {
                    if total_bytes > 0 {
                        values[item_index(MonitorItem::Memory)] =
                            memory_ratio(used_bytes, total_bytes);
                    }
                }
            }
        }
        Self {
            appearance: appearance.clone(),
            observation,
            theme,
            values,
        }
    }

    #[must_use]
    pub fn value(&self, item: MonitorItem) -> Option<u16> {
        self.values[item_index(item)]
    }
}
#[derive(Clone, Debug, Default)]
pub struct GraphHistory {
    last: Option<u64>,
    scale: Option<(u16, bool)>,
    samples: std::collections::VecDeque<[Option<u16>; 11]>,
}
impl GraphHistory {
    pub fn observe(&mut self, frame: &TaskbarFrame) {
        let scale = (
            frame.appearance.graph.network_max,
            frame.appearance.graph.network_mib,
        );
        if self.scale != Some(scale) {
            self.samples.clear();
            self.last = None;
            self.scale = Some(scale);
        }
        // A stale/invalid projection may replace the current publication's value with a gap.
        // Updating that bucket never manufactures another observation on repaint/settings changes.
        if self.last == Some(frame.observation) {
            if let Some(last) = self.samples.back_mut() {
                *last = frame.values;
            }
            return;
        }
        self.last = Some(frame.observation);
        self.samples.push_back(frame.values);
        if self.samples.len() > 512 {
            self.samples.pop_front();
        }
    }
    #[must_use]
    pub fn series(&self, item: MonitorItem) -> Vec<Option<u16>> {
        self.samples
            .iter()
            .map(|sample| sample[item_index(item)])
            .collect()
    }
}
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "finite clamped percentage is at most 10000 basis points"
)]
fn ratio(percent: f64) -> Option<u16> {
    (percent.is_finite() && percent >= 0.0).then(|| (percent.min(100.0) * 100.0).round() as u16)
}
#[allow(
    clippy::cast_precision_loss,
    reason = "graph is approximate and bounded to native pixels"
)]
fn memory_ratio(used: u64, total: u64) -> Option<u16> {
    ratio(used as f64 / total as f64 * 100.0)
}
