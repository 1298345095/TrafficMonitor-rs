//! Serial history ownership and nonblocking publication for desktop readers.
use super::{
    DailyTraffic, HISTORY_FILE, HistoryRecorder, LegacyHistoryImport, LegacyImportResult,
    LocalDate, MeasuredTraffic, windows_error,
};
use arc_swap::ArcSwapOption;
use std::{
    io,
    path::Path,
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
};

#[derive(Clone, Debug)]
pub struct HistorySnapshot {
    pub rows: Vec<DailyTraffic>,
    pub status: String,
    pub error: Option<String>,
}
impl HistorySnapshot {
    /// Ready empty days are zero; failed history reads/writes remain unavailable.
    #[must_use]
    pub fn today_bytes(&self, date: LocalDate) -> Option<u64> {
        self.error.is_none().then(|| {
            self.rows
                .iter()
                .find(|row| row.date == date)
                .map_or(0, DailyTraffic::total_bytes)
        })
    }
}

pub struct HistoryEvent {
    pub operation: &'static str,
    pub error: Option<String>,
    /// Native filesystem error; format and validation failures have no Windows code.
    pub windows_error: Option<i32>,
    pub details: String,
}

/// Cached projections and completion notices; this side never opens a history file.
pub(crate) struct HistoryReader {
    snapshot: Arc<ArcSwapOption<HistorySnapshot>>,
    events: Receiver<HistoryEvent>,
    import_result: Receiver<Result<LegacyImportResult, String>>,
}
impl HistoryReader {
    pub(crate) fn snapshot(&self) -> Option<Arc<HistorySnapshot>> {
        self.snapshot.load_full()
    }

    pub(crate) fn events(&self) -> Vec<HistoryEvent> {
        self.events.try_iter().collect()
    }

    pub(crate) fn take_import_result(&self) -> Option<Result<LegacyImportResult, String>> {
        self.import_result.try_recv().ok()
    }
}

/// Moved to the existing sampling thread before any history I/O is performed.
pub(crate) struct HistoryPublisher {
    snapshot: Arc<ArcSwapOption<HistorySnapshot>>,
    events: Sender<HistoryEvent>,
    import_result: Sender<Result<LegacyImportResult, String>>,
}
impl HistoryPublisher {
    fn publish(&self, snapshot: HistorySnapshot) {
        self.snapshot.store(Some(Arc::new(snapshot)));
    }

    fn event(&self, event: HistoryEvent) {
        let _ = self.events.send(event);
    }

    fn import_result(&self, result: io::Result<LegacyImportResult>) {
        let _ = self
            .import_result
            .send(result.map_err(|error| error.to_string()));
    }
}

pub(crate) fn channel() -> (HistoryPublisher, HistoryReader) {
    let snapshot = Arc::new(ArcSwapOption::empty());
    let (import_result, import_results) = mpsc::channel();
    let (sender, events) = mpsc::channel();
    (
        HistoryPublisher {
            snapshot: Arc::clone(&snapshot),
            events: sender,
            import_result,
        },
        HistoryReader {
            snapshot,
            events,
            import_result: import_results,
        },
    )
}

/// Owns the only recorder for this desktop session. Sampling and import commands
/// call it serially; display readers only receive its already-published state.
pub(crate) struct HistoryOwner {
    recorder: Option<HistoryRecorder>,
    publisher: HistoryPublisher,
    previous_error: Option<String>,
}
impl HistoryOwner {
    pub(crate) fn open(root: Option<&Path>, publisher: HistoryPublisher) -> Self {
        let recorder = root.and_then(|root| {
            let result = HistoryRecorder::open(root);
            let windows_error = result.as_ref().err().and_then(windows_error);
            let error = result.as_ref().err().map(ToString::to_string);
            let imported = result
                .as_ref()
                .ok()
                .and_then(HistoryRecorder::import_summary)
                .unwrap_or_default();
            let recovery = result
                .as_ref()
                .ok()
                .and_then(HistoryRecorder::recovery_status)
                .unwrap_or_default();
            publisher.publish(HistorySnapshot {
                rows: result
                    .as_ref()
                    .map_or_else(|_| Vec::new(), HistoryRecorder::rows),
                status: error.as_ref().map_or_else(
                    || {
                        format!(
                            "历史已读取：{}\n{imported}\n{recovery}",
                            root.join(HISTORY_FILE).display()
                        )
                    },
                    |error| {
                        format!(
                            "读取历史失败；为保留原文件，已停止历史写入。请检查文件后重启：{error}"
                        )
                    },
                ),
                error: error.clone(),
            });
            publisher.event(HistoryEvent {
                operation: "load",
                error,
                windows_error,
                details: format!("{} {recovery}", root.join(HISTORY_FILE).display()),
            });
            result.ok()
        });
        Self {
            recorder,
            publisher,
            previous_error: None,
        }
    }

    pub(crate) fn observe(&mut self, interval: Option<MeasuredTraffic>, date: LocalDate) {
        let Some(recorder) = self.recorder.as_mut() else {
            return;
        };
        let save_error = recorder.observe(interval, date).err();
        let windows_error = save_error.as_ref().and_then(windows_error);
        let error = save_error.map(|error| error.to_string());
        if error != self.previous_error {
            self.publisher.event(HistoryEvent {
                operation: "save",
                error: error.clone(),
                windows_error,
                details: "native traffic saved".into(),
            });
            self.previous_error.clone_from(&error);
        }
        self.publisher.publish(HistorySnapshot {
            rows: recorder.rows(),
            status: error.as_ref().map_or_else(
                || {
                    format!(
                        "历史记录正常；有效采样自动保存。文件：{}\n{}\n{}",
                        recorder.path.display(),
                        recorder.import_summary().unwrap_or_default(),
                        recorder.recovery_status().unwrap_or_default()
                    )
                },
                |error| {
                    format!(
                        "保存失败；新增流量暂存在内存，下次采样重试。请检查目录权限和可用空间：{error}"
                    )
                },
            ),
            error,
        });
    }

    pub(crate) fn import(&mut self, import: &LegacyHistoryImport) {
        let result = self.recorder.as_mut().map_or_else(
            || Err(io::Error::other("历史存储不可用；请先修复读取错误并重启")),
            |recorder| recorder.import_legacy(import),
        );
        let windows_error = result.as_ref().err().and_then(windows_error);
        let error = result.as_ref().err().map(ToString::to_string);
        let details = result
            .as_ref()
            .map_or_else(|_| import.summary(), |result| result.summary.clone());
        // Commit the cached rows before either completion notice becomes visible.
        // Import readers never need a new sample or a second file reader.
        if result.is_ok()
            && let Some(recorder) = self.recorder.as_ref()
        {
            self.publisher.publish(HistorySnapshot {
                rows: recorder.rows(),
                status: details.clone(),
                error: None,
            });
        }
        self.publisher.event(HistoryEvent {
            operation: "import",
            error,
            windows_error,
            details,
        });
        self.publisher.import_result(result);
    }
}

#[cfg(test)]
mod tests;
