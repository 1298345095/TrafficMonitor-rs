# 24 主悬浮窗验证

实现分支从 `24e98f6` 的 integration tip 创建。主悬浮窗由桌面主线程拥有，使用同一 `DisplaySettings::content` 和已有 `MonitorWorker` 快照；不另建采样/历史链路。皮肤留给 25/26。

## 已验证

- `tests/floating_window.rs`：悬浮窗设置单独持久化、重启读取；移除的显示器位置回到最近工作区，保留有效负坐标；原生鼠标穿透扩展样式、全屏隐藏/恢复、显式隐藏不被全屏结束覆盖、恢复取消锁定与穿透、模拟 144 DPI 的消息与越界修正。
- `tests/desktop_exit.rs`：在不可见的私有桌面创建真实 Win32 控制器和模拟经典任务栏。通过真实命令显示/隐藏两个窗口、关闭主设置窗口、恢复设置/悬浮窗、保存状态。关闭任一显示不销毁控制器或采集；托盘重建和正常退出原有测试继续通过。
- 控制器共存测试通过 `CreateProcessW` 的 `STARTF_USESHOWWINDOW/SW_HIDE` 启动子进程。外壳 fixture 使用 `SetWindowPos`，不预先消耗首个 `ShowWindow`。生产 250 ms reconciliation 使已启用悬浮窗的实际 `IsWindowVisible` 恢复。
- 真实桌面独立 `examples/floating_probe.rs` 在现有 150% 缩放（144 DPI）显示实时基础监控；进入穿透、隐藏、恢复后正常退出。最终进程 28396，`cleanup=complete`。没有附着任务栏、写用户设置、修改系统 DPI 或移动系统鼠标。
- [真实屏幕裁剪](24-floating-visible.png)：采用屏幕像素捕获；捕获线程使用自己的 per-monitor DPI awareness 避免 PowerShell DPI 虚拟化。

TDD 红灯为缺少 `floating` 模块及随后缺少原生 `FloatingWindow` API；补齐实现后设置和原生测试绿灯。日志保存在 `E:/RIIR/TrafficMonitor-rs-notes/24-*.log`；构建目标在同目录的 `build-resume24`，避免占用 C 盘。

真实硬件只覆盖当前单显示器 150% 环境。144 DPI 转换、工作区越界和全屏可见性使用私有原生 fixture；未更改用户的实际缩放或执行真实全屏程序切换。

## 16 导入整合

核心审查后的基点为 `e5a677f`。合入 16 / 09 / 21 / 27 的 integration `37d6ba0` 后，新导入代码集中在 `5dd099c`；随后合入包含 28 的 integration `84fe476`，仅手动合并了桌面模块的 import 声明，保留 `MonitorItem` 与 floating 导入。

- `HostSettingsStore::promote_retained_floating` 在桌面启动读取 native floating 设置之前运行。仅在 native 文件不存在时应用之前已授权的导入快照，不重新打开原版 INI。应用成功后更新原有 receipt 的 `floating_baseline` 与各项状态，原始字节和其余待实现字段原样保留。
- 映射固定 Lite `[config]` 的 `always_on_top`、`lock_window_pos`、`mouse_penetrate`、`hide_main_window`、`show_task_bar_wnd`、`hide_main_wnd_when_fullscreen` 和完整的 `position_x/y`。布尔值和 32 位坐标错误会报告部分失败，不清除当前有效值。皮肤及外观继续保留给 25/26。
- 原生 floating 文件已存在时，启动不覆盖它。旧 receipt 缺少 floating baseline 时，普通再次导入同样保护已有 native 选择；只有用户在已有确认界面明确选择覆盖，才替换映射字段。没有 floating 字段的首次导入仍记录当前组基线，保护随后产生的用户修改。DPI 是环境元数据，不作为再次导入的用户修改基线。
- 新的显式导入直接保存 native floating 文件并更新当前窗口与任务栏的显示状态。读取/窗口应用失败通过现有 `has_failures` 和 Windows 原因报告，不根据来源路径或值里的“失败”字样推断结果。
- 第一次激活若 native 保存失败则保持待激活；若 receipt 保存失败则撤回本次新建 native 文件，以便重试同一快照。已有 native 文件不会进入这个撤回路径。

`tests/floating_import.rs` 的四个回归覆盖旧 16 receipt、来源文件不再存在、两种首次保存失败及重试、较新的 native 选择、显式覆盖只改映射字段、未映射组基线、普通组保存失败与 Windows 原因、无效源值的部分成功。`tests/desktop_exit.rs` 的真实私有窗口确认导入后立即隐藏 floating、切换穿透/置顶，并移除已存在的任务栏 view。

导入红灯日志为 `24-import-red*.log`；绿灯与 strict Clippy 为 `24-import-tests.log`、`24-import-clippy.log`。26 个针对性测试和 strict Clippy 已通过。整合 GPU 前的完整 all-targets 为 121 passed / 2 ignored；最后增加的无效值回归另经针对性测试通过。

## 独立审查修复与最终验证

导入增量审查发现：首次保留设置激活失败后，DPI 或正常退出保存默认窗口状态，会生成 native 文件并阻止下一次启动重试。已增加控制器的 `floating_activation_pending` 状态；激活失败时只保留临时可用的默认窗口，不自动持久化 DPI 或退出状态。成功的显式设置命令/导入，以及真实用户拖动才解除此状态。现有 `FLOATING_CHANGED` 的 WPARAM=1 表示用户拖动，0 表示 DPI 元数据；不会把环境变化误当成用户选择。

- `24-review-red-restart.log` 在真实私有控制器执行 DPI 消息及正常退出后失败，确认之前会写入默认 native 设置。
- `failed_retained_activation_survives_shutdown_and_applies_on_next_start` 使用四个独立子进程和同一临时用户目录，验证失败/退出、下一次启动应用保留快照、再次失败后用户拖动、下一次启动保留用户新选择。原版源文件在启动前已删除，确认没有隐式重新读取来源。
- `24-review-final-tests.log`：最终 36 个针对性测试全部通过（desktop_exit 7、floating_import 4、floating_window 3、host_settings_import 14、host_history 8）。包含上述四进程回归及两个窗口的真实样式/可见性检查。
- `24-final-combined-tests.log` 保留 GPU 整合后完整运行的失败：`desktop_sampling_worker_persists_history_without_any_display_polling` 的固定时长 live fixture 未在期限内获得有效历史；host_history 为 7 passed / 1 failed。因此没有把该完整运行称为通过。相同检查随后在针对性运行通过，host_history 全部 8 项通过，耗时 2.30 秒。合并者另行修正该固定等待 fixture；历史采集实现未改变。
- 最终 `cargo fmt --check` 和 `cargo clippy --all-targets -- -D warnings` 通过，日志为 `24-review-final-clippy.log`。合并者将在最终 integration 上再运行完整检查。

冻结候选 `292188ecc17c59fd5f565a5917b44b8dbd2db3b8` 已完成增量独立审查并通过 `b03963a8` 合入；最终 integration `593b2154` 的格式、全目标 132 passed / 0 failed / 2 ignored 及 strict Clippy 全部通过。详见 [合并复核与原始日志](24-merger-review.md)，票据已 resolved。合并阶段未启动新的可见探针、未读取或写入实际用户数据、未操作系统 DPI 或 SCM。
