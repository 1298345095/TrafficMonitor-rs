//! Ordinary-user host shortcuts. Loading preferences never dispatches or starts a process.
use crate::{
    display_settings::{DisplayContent, DisplaySettings, MonitorItem},
    monitor::BaseSnapshot,
    process_ranking::ProcessRanking,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Command},
};
pub const FLOATING_SHORTCUT_MESSAGE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 81;

/// The builtin floating view follows the existing compact/large skin choice independently of
/// taskbar CPU/memory visibility. A loaded skin supplies its own layout instead.
#[must_use]
pub fn floating_items(settings: &DisplaySettings, large: bool) -> Vec<MonitorItem> {
    let mut items: Vec<_> = settings
        .items()
        .iter()
        .copied()
        .filter(|item| !matches!(item, MonitorItem::Cpu | MonitorItem::Memory))
        .collect();
    if large {
        items.extend([MonitorItem::Cpu, MonitorItem::Memory]);
    }
    items
}
#[must_use]
pub fn floating_content(
    settings: &DisplaySettings,
    snapshot: Option<&BaseSnapshot>,
    ranking: &ProcessRanking,
    show_name: bool,
    large: bool,
) -> DisplayContent {
    let items = floating_items(settings, large);
    match settings.with_items(items.clone()) {
        Ok(view) => view.content_with_processes(snapshot, ranking, show_name),
        // The taskbar requires a nonempty saved selection. A compact floating projection can
        // temporarily have no rows when the taskbar contains only CPU/memory.
        Err(_) => settings.content_for_items(snapshot, &items),
    }
}
/// # Errors
/// Keeps the existing display invariant that at least one taskbar item remains selected.
pub fn toggle_taskbar_more_info(settings: &DisplaySettings) -> Result<DisplaySettings, String> {
    let visible = settings
        .items()
        .iter()
        .any(|item| matches!(item, MonitorItem::Cpu | MonitorItem::Memory));
    let mut items = settings.items().to_vec();
    items.retain(|item| !matches!(item, MonitorItem::Cpu | MonitorItem::Memory));
    if !visible {
        items.extend([MonitorItem::Cpu, MonitorItem::Memory]);
    }
    settings.with_items(items)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Floating,
    Taskbar,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Connection,
    History,
    MoreInfo,
    Settings,
    TaskManager,
    Program,
    Skin,
    None,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExistingWindow {
    Connection,
    History,
    Settings,
    Skin,
}
/// The fixed host actions implemented by the desktop owner. There are no arbitrary command
/// strings, arguments, service operations or target registrations at this boundary.
pub trait ShortcutTargets {
    fn open(&mut self, target: ExistingWindow);
    fn more_info(&mut self, host: Host);
    fn task_manager(&mut self);
    fn program(&mut self, path: &Path);
}
/// Dispatches exactly one user gesture to the existing desktop owner after validation.
/// # Errors
/// Invalid host actions and executable paths perform no operation.
pub fn dispatch(
    host: Host,
    choice: &ShortcutChoice,
    targets: &mut impl ShortcutTargets,
) -> io::Result<()> {
    validate(host, choice)?;
    match choice.action {
        Action::Connection => targets.open(ExistingWindow::Connection),
        Action::History => targets.open(ExistingWindow::History),
        Action::Settings => targets.open(ExistingWindow::Settings),
        Action::Skin => targets.open(ExistingWindow::Skin),
        Action::MoreInfo => targets.more_info(host),
        Action::TaskManager => targets.task_manager(),
        Action::Program => targets.program(&choice.program),
        Action::None => {}
    }
    Ok(())
}
impl Action {
    #[must_use]
    pub fn label(self) -> &'static str {
        crate::localization::text(match self {
            Self::Connection => "连接详情",
            Self::History => "历史流量",
            Self::MoreInfo => "显示/隐藏更多信息",
            Self::Settings => "设置",
            Self::TaskManager => "任务管理器",
            Self::Program => "指定程序",
            Self::Skin => "换皮肤",
            Self::None => "不执行",
        })
    }
}
impl Host {
    pub const ALL: [Self; 2] = [Self::Floating, Self::Taskbar];
    #[must_use]
    pub const fn choices(self) -> &'static [Action] {
        match self {
            Self::Floating => &[
                Action::Connection,
                Action::History,
                Action::MoreInfo,
                Action::Settings,
                Action::TaskManager,
                Action::Program,
                Action::Skin,
                Action::None,
            ],
            Self::Taskbar => &[
                Action::Connection,
                Action::History,
                Action::MoreInfo,
                Action::Settings,
                Action::TaskManager,
                Action::Program,
                Action::None,
            ],
        }
    }
    #[must_use]
    pub fn from_legacy(self, raw: &str) -> Option<Action> {
        self.choices().get(raw.parse::<usize>().ok()?).copied()
    }
    #[must_use]
    pub const fn section(self) -> &'static str {
        match self {
            Self::Floating => "config",
            Self::Taskbar => "task_bar",
        }
    }
    #[must_use]
    pub const fn baseline(self) -> &'static str {
        match self {
            Self::Floating => "floating_shortcut_baseline",
            Self::Taskbar => "taskbar_shortcut_baseline",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutChoice {
    pub action: Action,
    pub program: PathBuf,
}
impl Default for ShortcutChoice {
    fn default() -> Self {
        Self {
            action: Action::Connection,
            program: PathBuf::new(),
        }
    }
}
#[derive(Default)]
pub struct ShortcutSettings {
    pub floating: ShortcutChoice,
    pub taskbar: ShortcutChoice,
}
pub struct ShortcutStore {
    root: PathBuf,
}
impl ShortcutStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self { root: root.into() }
    }
    #[must_use]
    pub fn path(&self, host: Host) -> PathBuf {
        self.root.join(match host {
            Host::Floating => "floating-shortcut.json",
            Host::Taskbar => "taskbar-shortcut.json",
        })
    }
    /// # Errors
    /// Reports malformed preferences without modifying them or launching a target.
    pub fn load(&self, host: Host) -> io::Result<ShortcutChoice> {
        let bytes = match fs::read(self.path(host)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(ShortcutChoice::default());
            }
            Err(error) => return Err(error),
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        if value["version"] != 1 {
            return Err(invalid("不支持的双击动作设置版本"));
        }
        let choice: ShortcutChoice = serde_json::from_value(value["choice"].clone())?;
        validate(host, &choice)?;
        Ok(choice)
    }
    /// # Errors
    /// Validation or atomic replacement failures leave the previous choice intact.
    pub fn save(&self, host: Host, choice: &ShortcutChoice) -> io::Result<()> {
        self.write(host, choice, true)
    }
    /// A deliberate native save remains a native choice even if equal to the last import.
    /// # Errors
    /// Returns filesystem or invalid native preference metadata errors.
    pub fn has_native_choice(&self, host: Host) -> io::Result<bool> {
        let bytes = match fs::read(self.path(host)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        Ok(value.get("native") != Some(&serde_json::Value::Bool(false)))
    }
    pub(crate) fn save_imported(&self, host: Host, choice: &ShortcutChoice) -> io::Result<()> {
        self.write(host, choice, false)
    }
    fn write(&self, host: Host, choice: &ShortcutChoice, native: bool) -> io::Result<()> {
        validate(host, choice)?;
        let path = self.path(host);
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec_pretty(
                &serde_json::json!({"version":1,"choice":choice,"native":native}),
            )?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }
}
/// # Errors
/// Rejects actions unavailable on this host and invalid explicit executable choices.
pub fn validate(host: Host, choice: &ShortcutChoice) -> io::Result<()> {
    if !host.choices().contains(&choice.action) {
        return Err(invalid("此窗口不支持所选双击动作"));
    }
    if choice.program.as_os_str().to_string_lossy().contains('\0') {
        return Err(invalid("程序路径包含无效字符"));
    }
    if choice.action == Action::Program {
        validate_program(&choice.program)?;
    }
    Ok(())
}
fn validate_program(path: &Path) -> io::Result<()> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Err(invalid("请选择完整的 .exe 程序路径（不支持命令或参数）"));
    }
    Ok(())
}
/// Starts only the selected executable, with no shell, arguments, elevation or service request.
/// Called exclusively after an explicit host gesture or task-manager menu command.
/// # Errors
/// Reports missing/inaccessible files and process creation failures; never falls back.
pub fn launch_program(path: &Path) -> io::Result<Child> {
    validate_program(path)?;
    if !fs::metadata(path)?.is_file() {
        return Err(invalid("所选程序不是文件"));
    }
    Command::new(path).spawn()
}
/// Resolves Windows' system directory through Win32, avoiding PATH/current-directory lookup.
/// # Errors
/// Reports system-directory lookup failures.
#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "Win32 copies the system directory into an owned buffer"
)]
pub fn task_manager_path() -> io::Result<PathBuf> {
    let mut buffer = vec![0_u16; 32768];
    // SAFETY: the buffer is writable and retained for this synchronous query.
    let length = unsafe {
        windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut buffer))
    };
    if length == 0 || usize::try_from(length).unwrap_or(usize::MAX) >= buffer.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])).join("Taskmgr.exe"))
}
fn invalid(message: &'static str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        crate::localization::text(message),
    )
}
