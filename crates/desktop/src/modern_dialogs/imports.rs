//! Sources are frozen during asynchronous preview; only explicit confirmation submits them.
use super::{
    Button, CheckBox, Command, DialogInput, DialogWindow, Feature, Orientation, ProgressRing,
    StackPanel, TextBlock, TextBox, TextWrapping, View, ViewContext, forms, info, mpsc, request,
    tr,
};
use std::path::PathBuf;
use traffic_monitor_rs::{
    file_pickers,
    history::LegacyHistoryImport,
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    process_import::{ImportReply, PreparedImport, ProcessImportWorker, SettingsPolicy},
    user_data::UserData,
};
#[derive(Clone)]
pub enum Message {
    Source(String),
    Browse,
    Picked(Result<Option<PathBuf>, String>),
    Replace(bool),
    Preview,
    Confirm,
    Cancel,
    Dpi(u32),
}
enum Frozen {
    History(LegacyHistoryImport),
    Host(Box<HostSettingsImport>, ReimportPolicy),
    Process(Box<PreparedImport>),
}
type Prepared = Result<(Frozen, String), String>;
pub struct Import {
    source: String,
    replace: bool,
    frozen: Option<Frozen>,
    preview: Option<mpsc::Receiver<Prepared>>,
    worker: Option<ProcessImportWorker>,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    summary: String,
    error: bool,
    preparing: bool,
    dpi: Option<u32>,
}
impl Import {
    pub fn new() -> Self {
        Self {
            source: String::new(),
            replace: false,
            frozen: None,
            preview: None,
            worker: None,
            pending: None,
            summary: String::new(),
            error: false,
            preparing: false,
            dpi: None,
        }
    }
    fn cancel(&mut self) {
        self.frozen = None;
        self.preview = None;
        self.worker = None;
        self.preparing = false;
    }
    #[allow(
        clippy::too_many_lines,
        reason = "preview and confirmation transfer ownership of frozen imports"
    )]
    pub fn update(
        &mut self,
        message: Message,
        input: &DialogInput,
        context: &windows_reactor::ComponentContext<DialogWindow>,
    ) {
        match message {
            Message::Dpi(dpi) => self.dpi = Some(dpi),
            Message::Browse if !self.preparing && self.pending.is_none() => {
                let picked = |result: windows_pickers::Result<Option<PathBuf>>| {
                    super::Message::Import(Message::Picked(
                        result.map_err(|error| error.to_string()),
                    ))
                };
                let staged = match input.feature {
                    Feature::HistoryImport => file_pickers::history().request(context, picked),
                    Feature::ProcessImport => file_pickers::process_data().request(context, picked),
                    _ => file_pickers::configuration().request(context, picked),
                };
                if !staged {
                    self.error = true;
                    self.summary = tr("ui.the_window_is_not_ready_yet_try_again_shortly").into();
                }
            }
            Message::Picked(result) if !self.preparing && self.pending.is_none() => match result {
                Ok(Some(path)) => self.update(
                    Message::Source(path.to_string_lossy().into_owned()),
                    input,
                    context,
                ),
                Ok(None) => {}
                Err(error) => {
                    self.error = true;
                    self.summary = error;
                }
            },
            Message::Source(value) => {
                if self.pending.is_none() {
                    self.cancel();
                    self.source = value;
                }
            }
            Message::Replace(value) => {
                if self.pending.is_none() {
                    self.cancel();
                    self.replace = value;
                }
            }
            Message::Cancel if self.pending.is_none() => {
                self.cancel();
                self.summary =
                    tr("ui.cancelled_this_configuration_snapshot_was_not_committed").into();
                self.error = false;
            }
            Message::Preview if !self.preparing && self.pending.is_none() => {
                self.cancel();
                self.summary = tr("ui.reading_the_source_and_preparing_a_preview").into();
                self.error = false;
                let Some(root) = input.common.snapshot.lock().expect("snapshot").root.clone()
                else {
                    return;
                };
                let source = PathBuf::from(self.source.trim());
                let replace = self.replace;
                let feature = input.feature;
                self.preparing = true;
                if feature == Feature::ProcessImport {
                    let Some(dpi) = self.dpi else {
                        self.preparing = false;
                        self.error = true;
                        self.summary =
                            tr("ui.the_window_is_not_ready_yet_try_again_shortly").into();
                        return;
                    };
                    match ProcessImportWorker::start().and_then(|worker| {
                        worker.prepare(
                            source,
                            root,
                            dpi,
                            if replace {
                                SettingsPolicy::ReplaceNative
                            } else {
                                SettingsPolicy::PreserveNative
                            },
                        )?;
                        Ok(worker)
                    }) {
                        Ok(worker) => self.worker = Some(worker),
                        Err(error) => {
                            self.preparing = false;
                            self.error = true;
                            self.summary = error.to_string();
                        }
                    }
                } else {
                    let (sender, receiver) = mpsc::channel();
                    self.preview = Some(receiver);
                    if let Err(error) = std::thread::Builder::new()
                        .name("winui-import-preview".into())
                        .spawn(move || {
                            let result = (|| -> std::io::Result<_> {
                                if feature == Feature::HistoryImport {
                                    let import = LegacyHistoryImport::read(&source)?;
                                    let summary = import.summary();
                                    Ok((Frozen::History(import), summary))
                                } else {
                                    let import = HostSettingsImport::read(&source)?;
                                    let policy = if replace {
                                        ReimportPolicy::ReplaceChanges
                                    } else {
                                        ReimportPolicy::PreserveChanges
                                    };
                                    let data = UserData::open_at(root)?;
                                    let summary =
                                        HostSettingsStore::new(&data).preview(&import, policy)?;
                                    Ok((Frozen::Host(Box::new(import), policy), summary))
                                }
                            })()
                            .map_err(|error| error.to_string());
                            let _ = sender.send(result);
                        })
                    {
                        self.preparing = false;
                        self.preview = None;
                        self.error = true;
                        self.summary = error.to_string();
                    }
                }
            }
            Message::Confirm if !self.preparing && self.pending.is_none() => {
                if let Some(frozen) = self.frozen.take() {
                    let command = match frozen {
                        Frozen::History(import) => Command::HistoryImport(import),
                        Frozen::Host(import, policy) => Command::HostImport(import, policy),
                        Frozen::Process(prepared) => {
                            let Some(worker) = self.worker.take() else {
                                return;
                            };
                            Command::ProcessImport(worker, *prepared)
                        }
                    };
                    self.pending = Some(request(input, command));
                    self.summary
                        .push_str(tr("ui.committing_the_confirmed_snapshot"));
                }
            }
            _ => {}
        }
    }
    pub fn needs_poll(&self) -> bool {
        self.preparing || self.pending.is_some()
    }
    pub fn poll(&mut self) {
        if let Some(result) = self.preview.as_ref().and_then(|r| r.try_recv().ok()) {
            self.preview = None;
            self.preparing = false;
            match result {
                Ok((frozen, summary)) => {
                    self.frozen = Some(frozen);
                    self.summary = summary;
                    self.error = false;
                }
                Err(error) => {
                    self.summary = error;
                    self.error = true;
                }
            }
        }
        if self.preparing
            && let Some(worker) = &self.worker
        {
            match worker.poll() {
                Ok(Some(ImportReply::Prepared(prepared))) => {
                    self.summary.clone_from(&prepared.summary);
                    self.frozen = Some(Frozen::Process(prepared));
                    self.preparing = false;
                }
                Ok(Some(ImportReply::Failed(error))) => {
                    self.summary = error;
                    self.error = true;
                    self.preparing = false;
                }
                Err(error) => {
                    self.summary = error.to_string();
                    self.error = true;
                    self.preparing = false;
                }
                _ => {}
            }
        }
        if let Some(result) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            self.error = result.is_err();
            self.summary = result.unwrap_or_else(|error| error);
        }
    }
    pub fn view(&self, feature: Feature, context: &ViewContext<DialogWindow>) -> View {
        let mut rows = vec![info(
            tr(
                "ui.preview_then_confirm_the_import_original_files_are_preserved_imported_data_is_saved_in_t",
            ),
            false,
        )];
        let title = if feature == Feature::ProcessImport {
            "ui.legacy_plugin_or_backup_folder"
        } else if feature == Feature::HistoryImport {
            "ui.legacy_history_file"
        } else {
            "ui.original_configuration_file_ini"
        };
        rows.push(forms::section(
            "ui.select_a_source",
            vec![
                windows_reactor::Grid::new()
                    .columns([
                        windows_reactor::GridLength::STAR,
                        windows_reactor::GridLength::Auto,
                    ])
                    .column_spacing(12.0)
                    .children((
                        TextBox::new()
                            .header(tr(title))
                            .automation_id("import-source")
                            .text(&self.source)
                            .is_enabled(self.pending.is_none() && !self.preparing)
                            .on_text_changed(context.callback(|v: std::rc::Rc<str>| {
                                super::Message::Import(Message::Source(v.to_string()))
                            })),
                        Button::new()
                            .grid_column(1)
                            .vertical_alignment(windows_reactor::VerticalAlignment::Bottom)
                            .content(tr("ui.browse_path"))
                            .automation_id("import-browse")
                            .is_enabled(self.pending.is_none() && !self.preparing)
                            .on_click(context.message(super::Message::Import(Message::Browse))),
                    ))
                    .into(),
            ],
        ));
        if feature != Feature::HistoryImport {
            rows.push(
                CheckBox::new()
                    .content(tr("ui.replace_existing_settings_in_the_new_app"))
                    .is_checked(self.replace)
                    .is_enabled(self.pending.is_none() && !self.preparing)
                    .on_is_checked_changed(
                        context.callback(|v| {
                            super::Message::Import(Message::Replace(v == Some(true)))
                        }),
                    )
                    .into(),
            );
        }
        if self.preparing || self.pending.is_some() {
            rows.push(
                ProgressRing::new()
                    .is_active(true)
                    .width(28.0)
                    .height(28.0)
                    .into(),
            );
        }
        rows.push(info(if self.error { &self.summary } else { "" }, true));
        if !self.error && !self.summary.is_empty() {
            rows.push(forms::section(
                "ui.preview_and_results",
                vec![
                    TextBlock::new()
                        .text(&self.summary)
                        .is_text_selection_enabled(true)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                ],
            ));
        }
        StackPanel::new().spacing(20.0).children(rows).into()
    }
    pub fn actions(&self, context: &ViewContext<DialogWindow>) -> View {
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children((
                Button::new()
                    .content(tr("ui.preview"))
                    .automation_id("import-preview")
                    .is_enabled(
                        !self.source.trim().is_empty() && !self.preparing && self.pending.is_none(),
                    )
                    .on_click(context.message(super::Message::Import(Message::Preview))),
                Button::new()
                    .content(tr("ui.confirm_snapshot_import"))
                    .automation_id("import-confirm")
                    .is_enabled(self.frozen.is_some() && !self.preparing && self.pending.is_none())
                    .on_click(context.message(super::Message::Import(Message::Confirm))),
                Button::new()
                    .content(tr("ui.cancel_preview"))
                    .automation_id("import-cancel")
                    .is_enabled(self.pending.is_none())
                    .on_click(context.message(super::Message::Import(Message::Cancel))),
            ))
            .into()
    }
}
