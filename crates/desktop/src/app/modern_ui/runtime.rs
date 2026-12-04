//! Owns the settings STA thread and the value-only controller channels.
use super::super::ui_protocol::Feature;
use super::{Action, SavedSettings, Snapshot, hover, native, settings, shell::Shell};
use arc_swap::ArcSwap;
use std::{
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
};
use windows_reactor::{App, ComponentCompletion};

type EventNotifier = Arc<Mutex<Option<ComponentCompletion<settings::Message>>>>;

pub(super) enum Event {
    Open(Feature),
    Show,
    Hide,
    Saved(Result<SavedSettings, String>),
    DebugSaved(Result<(), String>),
    SnapshotChanged,
    Stop,
    Page(String),
}

#[derive(Clone)]
pub(super) struct Controller {
    sender: mpsc::Sender<Action>,
    window: isize,
}

impl Controller {
    pub(super) fn send(&self, action: Action) -> bool {
        if self.sender.send(action).is_err() {
            return false;
        }
        native::wake(self.window)
    }
}

/// The controller retains the thread until the desktop exits, including while settings are hidden.
pub(in super::super) struct ModernUi {
    hover: traffic_monitor_rs::ranking_interactions::HoverCardBridge,
    snapshot: Arc<ArcSwap<Snapshot>>,
    events: mpsc::Sender<Event>,
    event_notifier: EventNotifier,
    actions: mpsc::Receiver<Action>,
    thread: Option<JoinHandle<()>>,
}

impl ModernUi {
    pub fn start(snapshot: Snapshot, window: isize, visible: bool) -> std::io::Result<Self> {
        let hover = traffic_monitor_rs::ranking_interactions::HoverCardBridge::default();
        let snapshot = Arc::new(ArcSwap::from_pointee(snapshot));
        let (events, receiver) = mpsc::channel();
        let event_notifier = EventNotifier::default();
        let (sender, actions) = mpsc::channel();
        let controller = Controller { sender, window };
        let input = Input {
            hover: hover.clone(),
            snapshot: Arc::clone(&snapshot),
            events: Arc::new(Mutex::new(receiver)),
            event_notifier: Arc::clone(&event_notifier),
            controller: controller.clone(),
            visible,
        };
        #[cfg(test)]
        let desktop = native::test_desktop();
        let diagnostics = traffic_monitor_rs::diagnostics::LogContext::current();
        let thread = thread::Builder::new()
            .name("winui-settings".into())
            .spawn(move || {
                let _diagnostics = diagnostics.map(|context| context.enter());
                #[cfg(test)]
                native::test_attach(desktop);
                let _activation = match hover::native::ActivationGuard::install() {
                    Ok(guard) => guard,
                    Err(error) => {
                        controller.send(Action::Failed(error.to_string()));
                        return;
                    }
                };
                if let Err(error) = App::run_application::<Shell>(input) {
                    controller.send(Action::Failed(error.to_string()));
                }
            })?;
        Ok(Self {
            hover,
            snapshot,
            events,
            event_notifier,
            actions,
            thread: Some(thread),
        })
    }
    pub fn hover_card(&self) -> traffic_monitor_rs::ranking_interactions::HoverCardBridge {
        self.hover.clone()
    }

    pub fn publish(&self, snapshot: Snapshot) {
        self.snapshot.store(Arc::new(snapshot));
        self.send(Event::SnapshotChanged);
    }

    pub fn current_snapshot(&self) -> Arc<Snapshot> {
        self.snapshot.load_full()
    }

    #[cfg(test)]
    pub(super) fn snapshot(&self) -> Snapshot {
        (*self.current_snapshot()).clone()
    }

    pub fn show(&self) -> bool {
        self.send(Event::Show)
    }

    pub fn open(&self, feature: Feature) {
        self.send(Event::Open(feature));
    }

    pub(super) fn select_page(&self, page: &str) -> bool {
        self.send(Event::Page(page.into()))
    }

    pub fn show_general(&self) {
        self.select_page("general");
        self.send(Event::Show);
    }

    pub fn hide(&self) {
        self.send(Event::Hide);
    }

    pub fn actions(&self) -> Vec<Action> {
        self.actions.try_iter().collect()
    }

    pub fn saved(&self, result: Result<SavedSettings, String>) {
        self.send(Event::Saved(result));
    }

    pub fn debug_saved(&self, result: Result<(), String>) {
        self.send(Event::DebugSaved(result));
    }

    fn send(&self, event: Event) -> bool {
        // The channel retains events sent before the settings component registers its notifier.
        if self.events.send(event).is_err() {
            return false;
        }
        self.event_notifier
            .lock()
            .expect("event notifier lock")
            .as_ref()
            .is_none_or(|notifier| notifier.clone().complete(settings::Message::Events))
    }
}

impl Drop for ModernUi {
    fn drop(&mut self) {
        self.send(Event::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Clone)]
pub(in super::super) struct Input {
    pub(super) hover: traffic_monitor_rs::ranking_interactions::HoverCardBridge,
    pub(super) snapshot: Arc<ArcSwap<Snapshot>>,
    pub(super) events: Arc<Mutex<mpsc::Receiver<Event>>>,
    pub(super) event_notifier: EventNotifier,
    pub(super) controller: Controller,
    pub(super) visible: bool,
}

impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.snapshot, &other.snapshot) && Arc::ptr_eq(&self.events, &other.events)
    }
}
