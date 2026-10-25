# 51 宿主双击动作：实现与受控验证

日期：2026-10-25。实施分支 `codex/ticket51-shortcut-actions`，隔离工作树 `C:/Users/ctrls/.codex/worktrees/ticket51-shortcut-actions/TrafficMonitor-rs`。正式票的 Status、Progress、Blocked by、六项 AC 均未修改；是否 resolved 由根代理合并后审计决定。

## 最新源码与最终受控门禁

最终源码 `6e7156c6a4201fa277a1c00c43c0f48ab430e714`，已包含指定 canonical `21d587a0cbf780c366e72896387efaa0fc7b2b2c`（仅 52 认领文档）。产品后续修正 `39ce0d8` 保留浮窗原有进程名字/速率以及任务栏外观格式，compact/large 只筛选 CPU/内存；`6e7156c` 仅将测试期望对齐已有 `4.0 KiB/s` 精度。源码文件、产物及新增日志 SHA256 见 `manifest-6e7156c.json`。原 `manifest.json` 保留为初次验证快照，不替代最终身份。

最终执行同下述四个 test target（`--nocapture`）得到 **50 个顶层测试通过**：9 shortcut + 1 native + 21 import + 19 taskbar；同一 strict Clippy 与 fmt check 均通过。日志为外部 `ticket51-shortcut-actions-source6e7156c-{tests,clippy,fmt}.log`。实际 own-window DPI 仍是 96 / 144，13 次真实已有窗口分派。没有运行 full target suite。

修正前 `red-floating-process-runtime.log` 实际失败于进程名字丢失；随后 `sourcee4160c5-tests.log` 显示名字恢复而新 fixture 期望错写了 `4.00 KiB/s`，已有产品显示为 `4.0 KiB/s`。仅修正该期望，不修改已有速率格式。上述失败原日志均保留，不能视为最终通过。独立审查应以最终源码为准，下面 7d/4d 记录是此前阶段的历史证据。

## 身份与来源

- 基线/认领提交：`e3925f81fea1600b04e54e0a2cce33f5cafaa609`。
- 功能源码提交：`7d51181`；随后 `4d5c45b35b32219c079a624f2d772930d5c6437b` 仅为私有桌面子测试添加 `--nocapture`，使实际 DPI/窗口调用次数写入日志，产品源码不变。
- 固定宿主源码实查 HEAD：`E:/RIIR/TrafficMonitor`，`930f17533d6098989ebad62f210aa97d75ef174b`。
- `MainWndSettingsDlg.cpp:240–248`：主窗八项；`TaskBarSettingsDlg.cpp:361–368`：任务栏七项。`TrafficMonitorDlg.cpp:2681–2705` 与 `TaskBarDlg.cpp:1222–1244` 为各自动作；主窗 `6=换皮肤,7=不执行`，任务栏 `6=不执行`，任务栏 `7` 是未知值。
- 补漏定位：`E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md`（51/D1–D4 锚点），及 `lite-final-source-crosswalk-draft.md`。原件未改。
- 文件、日志、二进制和环境身份见同目录 `manifest.json`；日志保持在外部 notes 目录，没有复制 target/cache。

## 行为

现有原生主界面新增“宿主双击动作…”按钮，宿主右键菜单亦有同一入口及“任务管理器”。原生表单分别列主窗八项与任务栏七项，按宿主分别“应用并保存”，关闭/取消重开会恢复已提交选择。指定程序为显式输入的完整 `.exe` 路径，无参数；保存和加载不启动目标。

两套选择分别保存到当前用户独立目录的 `floating-shortcut.json` / `taskbar-shortcut.json`（version 1）。文件记录 native 标记；即便用户明确重存与上次导入相同的值，默认再次导入仍保护该原生选择。显式 ReplaceChanges 才替换。每个宿主的导入 baseline 独立记录；旧保留快照可在缺少相应新版文件时激活，原 INI 已删除也可完成，不重新打开来源。

`host_shortcuts::dispatch` 是固定宿主动作分派边界，只有现有窗口、更多信息、任务管理器、指定 EXE、不执行；没有任意命令文本、参数、目标注册、服务操作或通用插件/命令执行框架。产品 `DesktopShortcutTargets` 复用现有 `OPEN_NETWORK_DETAILS`、`OPEN_HISTORY`、`OPEN_COMMAND`、`CHOOSE_SKIN` 控制器分支，更多信息复用主窗既有 compact/large 皮肤布局及任务栏 CPU/内存显示设置。默认主窗渲染现在也消费 compact/large 状态，任务栏隐藏 CPU/内存不覆盖主窗的该选择。

浮窗发送独立 `FLOATING_SHORTCUT_MESSAGE`；任务栏普通监控项沿用 `TASKBAR_OPEN_MESSAGE`。进程行和透明排行区消费自己的双击，不投递宿主动作。单击、设置打开/加载/保存和导入均不调用 dispatch。

指定程序使用 `std::process::Command::new` 的明确 EXE 路径直接创建普通用户进程，零附加参数、无 ShellExecute 命令字符串、无服务提权。任务管理器路径由 Win32 `GetSystemDirectoryW` 解析，不搜索 PATH/当前目录。创建失败显示路径与 OS 原因；成功日志仅记 `process_created`，不声称应用已完成启动。保存失败保留原选择；启动/保存/加载/分派错误有界面反馈或现有日志。自身启动子进程的短期等待线程仅回收该子进程，不新增常驻采集进程/服务。

## 已执行

统一构建环境：唯一已有 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket32-target`，`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2`。Rust `1.98.1 (48a229cea 2026-09-01)`，`x86_64-pc-windows-msvc`，debug 测试构建。机器注册表报告 DisplayVersion `25H2`、build `26200.9457`、AMD64（ProductName 原值仍是 `Windows 10 Enterprise`，不据该字段推断实际产品名称）。

源码 `7d51181`：

```text
cargo test --test host_shortcuts --test host_shortcuts_native --test host_settings_import --test taskbar_display -- --nocapture
cargo clippy --lib --bin TrafficMonitor-rs --test host_shortcuts --test host_shortcuts_native --test taskbar_display -- -D warnings
cargo fmt --all -- --check
```

通过：8 个 shortcut、1 个 native、21 个原有导入回归、19 个任务栏回归，共 49 个顶层测试；strict Clippy / fmt 通过。对应日志：`ticket51-shortcut-actions-source7d51181-{tests,clippy,fmt}.log`。

诊断测试提交 `4d5c45b`：重新执行 native 测试及同一 strict Clippy，日志 `ticket51-shortcut-actions-source4d5c45b-{native,clippy}.log`。私有桌面实测 `settings_dpi=96; floating_dpi=144; reused_real_window_dispatches=13`。没有改变系统 DPI。

保留红灯：`red-model`（模块缺失）、`red-import`（保留激活 API 缺失）、`red-guard-runtime`（真实私有桌面进程行错误投递宿主动作）、`red-moreinfo`（更多信息边界缺失）、`red-native-priority`（相同值原生重存后被重导入覆盖）、`red-dispatch`（固定分派边界缺失）。初始接线编译错误和第一次 strict Clippy/真实窗口 fixture 失败也在外部日志；最终通过日志单独命名，不将它们记为通过。

## 实测与替身边界

| 范围 | 实际执行 | 明确限制 |
| --- | --- | --- |
| 配置与导入 | 独立临时用户目录、原生/导入标记、重开、显式覆盖、未知 ordinal、源字节不变、删除源后保留激活 | 不读取/导入实际用户 INI |
| 原生设置 | 真实控件项数、两宿主分别应用、取消后恢复、临时写入冲突失败 | fixture 调用真实 apply；产品父窗口的结果文本/事件日志由源码与编译验证 |
| 原生宿主消息 | 真实浮窗和任务栏 WndProc，发送 Win32 双击消息；每条浮窗消息只投递一个请求；普通单击零请求 | SendMessage 模拟消息，不是物理鼠标输入 |
| 现有窗口 | 同一产品分派函数、真实 NetworkDetailsWindow / HistoryWindow / SkinWindow / SettingsControls；13 次打开保持同一 HWND | 原生测试用 `RealWindows` 目标适配器；不是完整 `WindowState` 启动。产品 `DesktopShortcutTargets` 的现有 WM_COMMAND 路由经源码与编译验证 |
| 更多信息 | 原生现有布局调用的纯行为边界；保留进程项、GPU/磁盘绑定及两宿主独立选择 | 未作物理桌面视觉检查 |
| 指定 EXE | 编译自有无害 EXE，保存/加载零启动，显式 launcher 一次运行只写一条 marker，等待退出；缺失、伪 EXE、命令字符串失败 | 不运行任意用户程序；不经完整产品鼠标链启动 |
| 任务管理器 | 主窗/任务栏动作均精确分派到 TaskManager；宿主菜单复用同一普通用户方法，Win32 系统目录路径实现 | Task Manager 实际启动未执行，不能据分派测试声称其系统 UI 已打开 |
| 进程/排行共存 | 私有 shell fixture 的进程行/透明区双击不投递宿主动作，原 19 项任务栏回归通过 | shell 是自有假窗口层级，不是 Explorer/StartAllBack 实机测试 |

网络详情只打开已有 view/普通本地查询 worker；未按公网 IP 查询按钮，无外部端点流量/原始套接字采集。未操作当前输入桌面、鼠标、系统主题、系统 DPI、Explorer、SCM、UAC 或服务。没有运行全 target suite；唯一统一门禁留给根代理。

## 六项 AC 对照（实现者证据，非正式验收）

1. 两宿主精确选项、主窗额外皮肤、菜单任务管理器：固定源码 + native 控件 + 分派测试。
2. 下一手势消费刚保存选择、已有窗口复用、普通用户 EXE、排行隔离：native prefs/WndProc + 同一 dispatcher + 真实 view；完整产品适配器及实际 Task Manager 的限制见表。
3. 两套独立保存和重开、不在加载/保存/单击执行：文件/原生控件/无害 EXE marker 测试。
4. 各自 ordinal、原生优先（含相同值重存）、未知保留、原件不变：import/retained 测试。
5. 缺失/伪目标/非法动作/保存失败反馈与无替代启动：行为测试及产品错误分支。
6. 所有上述受控操作/构建有日志身份；独立 Spec/Standards 双审与合并后的最终 AC 裁定由根代理协调，本文不预先宣称通过。
