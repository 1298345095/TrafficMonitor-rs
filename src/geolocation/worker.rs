//! A sole background owner of local database bytes; the window exchanges owned values.
use super::{GeoDatabase, GeoPaths, GeoResult, classify};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    net::IpAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
};

const MAX_TARGETS: usize = 2048;
enum Command {
    Load(u64, GeoPaths),
    Query(u64, IpAddr),
}
type Reply = (u64, IpAddr, GeoResult);
pub struct GeoCache {
    commands: SyncSender<Command>,
    replies: Receiver<Reply>,
    epoch: Arc<AtomicU64>,
    generation: u64,
    paths: GeoPaths,
    enabled: bool,
    needs_load: bool,
    current: BTreeSet<IpAddr>,
    pending: BTreeSet<IpAddr>,
    results: BTreeMap<IpAddr, GeoResult>,
}
impl GeoCache {
    /// # Errors
    /// Reports failure to start the background owner.
    pub fn start(paths: GeoPaths, enabled: bool) -> io::Result<Self> {
        Self::with_loader(paths, enabled, GeoDatabase::load)
    }
    /// Local file-loading seam for deterministic slow-I/O and replacement tests.
    /// # Errors
    /// Reports failure to start the background owner.
    pub fn with_loader(
        paths: GeoPaths,
        enabled: bool,
        mut load: impl FnMut(&GeoPaths) -> GeoDatabase + Send + 'static,
    ) -> io::Result<Self> {
        let (commands, input) = mpsc::sync_channel(16);
        let (output, replies) = mpsc::sync_channel(16);
        let epoch = Arc::new(AtomicU64::new(1));
        let worker_epoch = Arc::clone(&epoch);
        std::thread::Builder::new()
            .name("connection-geolocation".into())
            .spawn(move || {
                let mut database = None;
                while let Ok(command) = input.recv() {
                    let generation = match &command {
                        Command::Load(generation, _) | Command::Query(generation, _) => *generation,
                    };
                    if worker_epoch.load(Ordering::Acquire) != generation {
                        continue;
                    }
                    match command {
                        Command::Load(_, paths) => {
                            database = Some(load(&paths));
                        }
                        Command::Query(_, address) => {
                            let result = database
                                .as_ref()
                                .map_or(GeoResult::Pending, |database| database.lookup(address));
                            if worker_epoch.load(Ordering::Acquire) == generation
                                && output.send((generation, address, result)).is_err()
                            {
                                break;
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            commands,
            replies,
            epoch,
            generation: 1,
            paths,
            enabled,
            needs_load: enabled,
            current: BTreeSet::new(),
            pending: BTreeSet::new(),
            results: BTreeMap::new(),
        })
    }
    /// Updates only the currently displayed endpoints. Never waits for local file I/O.
    pub fn refresh(&mut self, addresses: &[IpAddr]) {
        self.current = addresses.iter().take(MAX_TARGETS).copied().collect();
        self.results
            .retain(|address, _| self.current.contains(address));
        while let Ok((generation, address, result)) = self.replies.try_recv() {
            if generation == self.generation {
                self.pending.remove(&address);
                if self.current.contains(&address) {
                    self.results.insert(address, result);
                }
            }
        }
        if !self.enabled {
            return;
        }
        if self.needs_load {
            if self
                .commands
                .try_send(Command::Load(self.generation, self.paths.clone()))
                .is_err()
            {
                return;
            }
            self.needs_load = false;
        }
        for address in &self.current {
            if classify(*address).is_some()
                || self.results.contains_key(address)
                || self.pending.contains(address)
            {
                continue;
            }
            if self
                .commands
                .try_send(Command::Query(self.generation, *address))
                .is_err()
            {
                break;
            }
            self.pending.insert(*address);
        }
    }
    #[must_use]
    pub fn result(&self, address: IpAddr) -> GeoResult {
        if !self.enabled {
            return GeoResult::Disabled;
        }
        if !self.current.contains(&address) {
            return GeoResult::Unavailable {
                error: "连接端点已变化".into(),
            };
        }
        if let Some(special) = classify(address) {
            return GeoResult::Special(special);
        }
        self.results
            .get(&address)
            .cloned()
            .unwrap_or(GeoResult::Pending)
    }
    /// Invalidates all observations and asynchronously loads the next local database generation.
    pub fn reload(&mut self, paths: GeoPaths) {
        self.paths = paths;
        self.generation = self.epoch.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        self.needs_load = self.enabled;
        self.results.clear();
        self.pending.clear();
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            self.enabled = enabled;
            self.reload(self.paths.clone());
        }
    }
}
impl Drop for GeoCache {
    fn drop(&mut self) {
        self.epoch.fetch_add(1, Ordering::Release);
    }
}
