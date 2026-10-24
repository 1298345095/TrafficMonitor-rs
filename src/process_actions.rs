//! Desktop actions target an owned, explicitly selected process instance or file.
use crate::{
    localization as l10n,
    process_details::{ProcessDetailsModel, ProcessDetailsRow},
    process_monitor::{CaptureError, ProcessIdentity},
};
use std::{
    fmt::Write as _,
    io,
    path::PathBuf,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
};
mod native;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    LocateFile,
    Properties,
    Terminate { confirmed: bool },
}
impl Action {
    #[must_use]
    pub fn label(self) -> &'static str {
        l10n::text(match self {
            Self::LocateFile => "定位文件",
            Self::Properties => "文件属性",
            Self::Terminate { .. } => "结束进程",
        })
    }
    #[must_use]
    pub fn operation(self) -> &'static str {
        match self {
            Self::LocateFile => "locate-file",
            Self::Properties => "properties",
            Self::Terminate { .. } => "terminate",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionRequest {
    pub target: ActionTarget,
    pub action: Action,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionOutcome {
    Requested,
    Cancelled,
    IdentityUnavailable,
    IdentityChanged,
    AlreadyExited,
    Terminated,
    TerminationRequested,
    Dispatched,
    PathUnavailable(String),
    Failed {
        operation: String,
        windows_error: Option<i32>,
        message: String,
    },
}
impl ActionOutcome {
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Requested => l10n::text("操作处理中…").into(),
            Self::Cancelled => l10n::text("已取消结束进程。").into(),
            Self::IdentityUnavailable => l10n::text("无法核实进程创建身份，未结束进程。").into(),
            Self::IdentityChanged => l10n::text("PID 已属于另一进程实例，未结束进程。").into(),
            Self::AlreadyExited => l10n::text("所选进程已退出。").into(),
            Self::Terminated => l10n::text("所选进程已结束；累计流量记录保留。").into(),
            Self::TerminationRequested => {
                l10n::text("已请求结束；3 秒内未确认退出，可稍后重试核实。").into()
            }
            Self::Dispatched => l10n::text("操作已交给 Windows，请查看系统窗口。").into(),
            Self::PathUnavailable(reason) => l10n::format("程序文件路径不可用：{0}", &[reason]),
            Self::Failed {
                operation,
                windows_error,
                message,
            } => {
                let permission = if *windows_error == Some(5) {
                    l10n::text("权限不足；")
                } else {
                    ""
                };
                l10n::format(
                    "操作失败：{0}{1} ({2}) {3}",
                    &[
                        permission,
                        operation,
                        &format!("{windows_error:?}"),
                        message,
                    ],
                )
            }
        }
    }
    #[must_use]
    pub fn result(&self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Cancelled => "cancelled",
            Self::IdentityUnavailable | Self::PathUnavailable(_) => "unavailable",
            Self::IdentityChanged => "identity-changed",
            Self::AlreadyExited => "already-exited",
            Self::Terminated => "terminated",
            Self::TerminationRequested => "termination-requested",
            Self::Dispatched => "dispatched",
            Self::Failed {
                windows_error: Some(5),
                ..
            } => "denied",
            Self::Failed { .. } => "failed",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionResult {
    pub request: ActionRequest,
    pub outcome: ActionOutcome,
}
impl ActionResult {
    #[must_use]
    pub fn text(&self) -> String {
        let mut text = l10n::format(
            "{0} — {1} — PID {2} / 创建 {3}：{4}",
            &[
                self.request.action.label(),
                &self.request.target.identity.name,
                &self.request.target.identity.pid.to_string(),
                &crate::process_details::format_process_start(
                    self.request.target.identity.started_at_100ns,
                ),
                &self.outcome.text(),
            ],
        );
        if !matches!(self.request.action, Action::Terminate { .. }) {
            if let Some(path) = &self.request.target.path {
                let _ = write!(
                    text,
                    "\r\n{}",
                    l10n::format("文件：{0}", &[&path.display().to_string()])
                );
            }
        }
        text
    }
}
/// Executes only on a background caller; no collection service or elevation is involved.
#[must_use]
pub fn perform(request: &ActionRequest) -> ActionOutcome {
    match request.action {
        Action::Terminate { confirmed: false } => ActionOutcome::Cancelled,
        Action::Terminate { confirmed: true } => native::terminate(&request.target),
        Action::LocateFile | Action::Properties => native::file_action(request),
    }
}

/// One pending desktop operation; native waits never block window dispatch or sampling.
pub struct ActionWorker {
    requests: SyncSender<ActionRequest>,
    replies: Receiver<ActionResult>,
    pending: Option<ActionRequest>,
}
impl ActionWorker {
    /// # Errors
    /// Reports failure to start the background thread.
    pub fn start() -> io::Result<Self> {
        Self::with_executor(perform)
    }
    /// Inject the OS boundary for controlled fixtures that must not open external Shell windows.
    /// # Errors
    /// Reports failure to start the background thread.
    pub fn with_executor(
        mut execute: impl FnMut(&ActionRequest) -> ActionOutcome + Send + 'static,
    ) -> io::Result<Self> {
        let (requests, receiver) = mpsc::sync_channel::<ActionRequest>(1);
        let (sender, replies) = mpsc::channel();
        thread::Builder::new()
            .name("process-actions".into())
            .spawn(move || {
                for request in receiver {
                    let outcome = execute(&request);
                    if sender.send(ActionResult { request, outcome }).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            requests,
            replies,
            pending: None,
        })
    }
    /// # Errors
    /// An operation is already pending, or its worker has stopped.
    pub fn submit(&mut self, request: ActionRequest) -> Result<(), String> {
        if self.pending.is_some() {
            return Err(l10n::text("上一个进程操作尚未完成。").into());
        }
        self.requests
            .try_send(request.clone())
            .map_err(|error| error.to_string())?;
        self.pending = Some(request);
        Ok(())
    }
    pub fn poll(&mut self) -> Option<ActionResult> {
        match self.replies.try_recv() {
            Ok(result) => {
                self.pending = None;
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => self.pending.take().map(|request| ActionResult {
                request,
                outcome: ActionOutcome::Failed {
                    operation: "background action".into(),
                    windows_error: None,
                    message: l10n::text("操作线程已停止。").into(),
                },
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionTarget {
    pub identity: ProcessIdentity,
    pub path: Option<PathBuf>,
    pub path_error: Option<CaptureError>,
}
impl ActionTarget {
    /// Freeze this concrete member before opening any menu or confirmation dialog.
    /// # Errors
    /// Aggregated rows require an explicit member selection.
    pub fn from_row(model: &ProcessDetailsModel, row: &ProcessDetailsRow) -> Result<Self, String> {
        let identity = row
            .identity
            .as_ref()
            .filter(|_| !row.group)
            .ok_or_else(|| l10n::text("请展开同名进程并选择一个明确成员。").to_owned())?
            .clone();
        let details = model.connection_details(&identity);
        Ok(Self {
            identity,
            path: details
                .and_then(|process| process.path.as_ref())
                .map(PathBuf::from),
            path_error: details.and_then(|process| process.path_error.clone()),
        })
    }
}
