//! Coordinates named windows and waits for child disposal before leaving `WinUI`.
use super::super::ui_protocol::Feature;
use super::{
    Input, dialogs, hover,
    settings::{SettingsInput, SettingsWindow},
};
use windows_reactor::{Application, ApplicationContext, ApplicationView, ApplicationViewContext};

#[derive(Clone)]
pub(super) enum ShellMessage {
    Open(Feature),
    Opened(Feature),
    Closed(Feature),
    Exit,
}
pub(super) struct Shell {
    windows: std::collections::BTreeSet<Feature>,
    exiting: bool,
}
impl Application for Shell {
    type Input = Input;
    type Message = ShellMessage;
    fn create(_: &Input, context: &ApplicationContext<Self>) -> Self {
        context.show_window("hover");
        context.show_window("settings");
        Self {
            windows: std::collections::BTreeSet::new(),
            exiting: false,
        }
    }
    fn update(&mut self, message: ShellMessage, context: &ApplicationContext<Self>) {
        match message {
            ShellMessage::Open(feature) => {
                if !self.exiting {
                    context.show_window(feature.key());
                }
            }
            ShellMessage::Opened(feature) => {
                self.windows.insert(feature);
            }
            ShellMessage::Closed(feature) => {
                self.windows.remove(&feature);
                if self.exiting && self.windows.is_empty() {
                    context.exit();
                }
            }
            ShellMessage::Exit => {
                self.exiting = true;
                if self.windows.is_empty() {
                    context.exit();
                }
            }
        }
    }
    fn view(&self, input: &Input, context: &ApplicationViewContext<Self>) -> ApplicationView {
        let mut windows = ApplicationView::new().window::<SettingsWindow>(
            "settings",
            SettingsInput {
                common: input.clone(),
                shell: context.forward(),
            },
        );
        if !self.exiting {
            windows = windows.window::<hover::HoverWindow>(
                "hover",
                hover::HoverInput {
                    common: input.clone(),
                    shell: context.forward(),
                },
            );
        }
        // Remove declarations first so Reactor closes/disposes children while the dispatcher
        // still runs. Exit only after their drop acknowledgments: the 2.7 runtime crashed
        // in input/composition cleanup when global Exit ran with secondary windows alive.
        for feature in Feature::ALL.into_iter().filter(|_| !self.exiting) {
            windows = windows.window::<dialogs::DialogWindow>(
                feature.key(),
                dialogs::DialogInput {
                    feature,
                    common: input.clone(),
                    shell: context.forward(),
                },
            );
        }
        windows
    }
}
