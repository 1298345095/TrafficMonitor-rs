//! Recent process ordering shared by taskbar rows and the Top 5 window.
use crate::process_monitor::{
    CaptureState, Direction, MAX_PROCESSES, ProcessIdentity, ProcessSnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// Independent preferences also provide stable fields for legacy settings import.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessRankingSettings {
    pub version: u32,
    pub show_process_name: bool,
}
impl Default for ProcessRankingSettings {
    fn default() -> Self {
        Self {
            version: 1,
            show_process_name: true,
        }
    }
}
impl ProcessRankingSettings {
    /// # Errors
    /// Reports malformed/unsupported preferences and filesystem failures.
    pub fn load(root: &Path) -> io::Result<Self> {
        let bytes = match fs::read(root.join("process-ranking-settings.json")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let value: Self = serde_json::from_slice(&bytes)?;
        if value.version != 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "进程排行设置版本无效。",
            ));
        }
        Ok(value)
    }
    /// # Errors
    /// Reports the actual write/replace failure, preserving the previous file.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        let path = root.join("process-ranking-settings.json");
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut created = false;
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &path)
        })();
        if result.is_err() && created {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

/// Rates belong to the current valid interval; smoothing affects ordering only.
#[derive(Clone, Debug)]
pub struct RankedProcess {
    pub identity: ProcessIdentity,
    pub upload_bytes_per_second: f64,
    pub download_bytes_per_second: f64,
    ema_upload: f64,
    ema_download: f64,
    idle_rounds: u32,
}
impl RankedProcess {
    #[must_use]
    pub const fn rate(&self, direction: Direction) -> f64 {
        match direction {
            Direction::Upload => self.upload_bytes_per_second,
            Direction::Download => self.download_bytes_per_second,
        }
    }
    fn score(&self, direction: Direction) -> f64 {
        let rate = self.rate(direction);
        if rate > 0.01 {
            rate
        } else {
            0.5 * match direction {
                Direction::Upload => self.ema_upload,
                Direction::Download => self.ema_download,
            }
        }
    }
}

#[derive(Clone)]
pub struct ProcessRanking {
    rows: Arc<BTreeMap<(u32, Option<u64>), RankedProcess>>,
    last: Option<(u64, u64)>,
    state: CaptureState,
}
impl Default for ProcessRanking {
    fn default() -> Self {
        Self {
            rows: Arc::new(BTreeMap::new()),
            last: None,
            state: CaptureState::Idle,
        }
    }
}
impl ProcessRanking {
    /// Consume each service interval once. Unavailable intervals freeze recent history
    /// but never expose its rates as live data. A new session starts fresh history.
    pub fn observe(&mut self, snapshot: Option<&ProcessSnapshot>) {
        let Some(snapshot) = snapshot else {
            self.state = CaptureState::Failed;
            return;
        };
        if snapshot.state != CaptureState::Available || snapshot.interval_ns == 0 {
            self.state = if snapshot.state == CaptureState::Available {
                CaptureState::Interrupted
            } else {
                snapshot.state
            };
            return;
        }
        if self
            .last
            .is_some_and(|(session, _)| session != snapshot.session_id)
        {
            self.rows = Arc::new(BTreeMap::new());
            self.last = None;
        }
        if self
            .last
            .is_some_and(|(_, sequence)| sequence >= snapshot.sequence)
        {
            return;
        }
        self.state = CaptureState::Available;
        self.last = Some((snapshot.session_id, snapshot.sequence));
        let rows = Arc::make_mut(&mut self.rows);
        // A PID without its creation time is only a current-interval observation.
        // It cannot prove the same lifetime in the next interval, even if the name matches.
        rows.retain(|&(_, birth), _| birth.is_some());
        for row in rows.values_mut() {
            row.idle_rounds += 1;
            row.upload_bytes_per_second = 0.0;
            row.download_bytes_per_second = 0.0;
        }
        for process in &snapshot.processes {
            let identity = &process.identity;
            rows.retain(|&(pid, birth), _| {
                pid != identity.pid || birth == identity.started_at_100ns
            });
            let row = rows
                .entry((identity.pid, identity.started_at_100ns))
                .or_insert_with(|| RankedProcess {
                    identity: identity.clone(),
                    upload_bytes_per_second: 0.0,
                    download_bytes_per_second: 0.0,
                    ema_upload: 0.0,
                    ema_download: 0.0,
                    idle_rounds: 0,
                });
            let upload = process
                .upload_bytes_per_second(snapshot.interval_ns)
                .unwrap_or(0.0);
            let download = process
                .download_bytes_per_second(snapshot.interval_ns)
                .unwrap_or(0.0);
            if row.idle_rounds == 0 || row.ema_upload == 0.0 {
                row.ema_upload = upload;
                row.ema_download = download;
            } else {
                row.ema_upload = 0.3 * upload + 0.7 * row.ema_upload;
                row.ema_download = 0.3 * download + 0.7 * row.ema_download;
            }
            row.identity = identity.clone();
            row.upload_bytes_per_second = upload;
            row.download_bytes_per_second = download;
            row.idle_rounds = 0;
        }
        rows.retain(|_, row| row.idle_rounds <= 30);
        for row in rows.values_mut().filter(|row| row.idle_rounds > 0) {
            row.ema_upload *= 0.7;
            row.ema_download *= 0.7;
        }
        while rows.len() > MAX_PROCESSES {
            let oldest = rows
                .iter()
                .max_by_key(|(_, row)| row.idle_rounds)
                .map(|(key, _)| *key);
            if let Some(key) = oldest {
                rows.remove(&key);
            }
        }
    }
    #[must_use]
    pub const fn state(&self) -> CaptureState {
        self.state
    }
    #[must_use]
    pub fn top(&self, direction: Direction) -> Vec<RankedProcess> {
        if self.state != CaptureState::Available {
            return Vec::new();
        }
        let mut rows: Vec<_> = self.rows.values().collect();
        rows.sort_by(|a, b| {
            b.score(direction)
                .total_cmp(&a.score(direction))
                .then_with(|| a.identity.cmp(&b.identity))
        });
        rows.into_iter().take(5).cloned().collect()
    }
}
