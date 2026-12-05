//! Periodic device sampling on a dedicated thread that owns its native counters.
use arc_swap::ArcSwapOption;
use std::{
    io,
    sync::{
        Arc,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

enum Command {
    Reset,
    Interval(Duration),
    Stop,
}

pub(super) struct DeviceWorker<Counters> {
    commands: Sender<Command>,
    latest: Arc<ArcSwapOption<(Instant, Counters)>>,
}

impl<Counters: Send + Sync + 'static> DeviceWorker<Counters> {
    pub(super) fn spawn<Source: 'static>(
        name: &str,
        create: impl FnOnce() -> Source + Send + 'static,
        sample: fn(&mut Source) -> Counters,
        reset: fn(&mut Source),
    ) -> io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let latest = Arc::new(ArcSwapOption::empty());
        let output = Arc::clone(&latest);
        thread::Builder::new().name(name.into()).spawn(move || {
            let mut source = create();
            let mut interval = Duration::from_secs(1);
            loop {
                let counters = sample(&mut source);
                output.store(Some(Arc::new((Instant::now(), counters))));
                match receiver.recv_timeout(interval) {
                    Ok(Command::Reset) => reset(&mut source),
                    Ok(Command::Interval(value)) => interval = value,
                    Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
        })?;
        Ok(Self { commands, latest })
    }

    pub(super) fn observation(&self) -> Option<Arc<(Instant, Counters)>> {
        self.latest.load_full()
    }

    pub(super) fn reset(&self) {
        let _ = self.commands.send(Command::Reset);
    }

    pub(super) fn set_interval(&self, interval: Duration) {
        let _ = self.commands.send(Command::Interval(interval));
    }
}

impl<Counters> Drop for DeviceWorker<Counters> {
    fn drop(&mut self) {
        // A blocked driver must not hold up desktop exit. Its owner releases it when sampling returns.
        let _ = self.commands.send(Command::Stop);
    }
}
