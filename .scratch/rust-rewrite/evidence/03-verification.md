# 03：任务栏持续显示与恢复验证

2026-10-15。独立工作树 `ticket-03-recovery/TrafficMonitor-rs`，分支 `codex/ticket-03-recovery`；起点已核对为集成提交 `a8f90ba39be6320155406b4dedd00bfc5b26034f`。使用 implement-spec / TDD；测试边界沿用用户已批准的任务栏公开接口与验收条件。

## 已实现

`TaskbarDisplay::reconcile` 在原有 attach/update/status/detach 边界上接收环境变化。桌面拥有独立 250 ms UI timer，并在 TaskbarCreated、显示/DPI/设置通知后立即检查。根据当前 ReBar 边界、按钮区域与 DPI 重新测量、更新字体及一次占用；重复检查不继续扣减宽度。宿主消失时保留最新监控快照与控制器入口，层次重新可用时重建唯一子窗口。托盘注册失败在 shell 恢复期间异步重试。

清理写回前同时验证仍携带本实例唯一状态指针的活子窗口、父子关系、宿主 PID、父窗口和按钮矩形；被销毁的子窗口不能为重建后或复用的 HWND 提供所有权证据。恢复空间时仍保持该活子窗口作为 generation witness，随后销毁自己拥有的窗口。窗口被外部 reparent 时仍销毁自己的窗口，但不写回旧宿主空间。

默认日志记录环境消息、布局变化、恢复 pending 原因及恢复成功；状态包括 root/PID/parent/view/DPI/可见性。`since_unavailable_ms` 是从检测到不可用起计的时长，包含任务栏完全消失时间，不能冒充从新 root 创建起算的恢复时长。

## 自动/native fixture 证据

原有 `tests/taskbar_display.rs` 的 native fixture 在独立、不可见 Win32 desktop 中运行，未调用 SwitchDesktop，也不访问用户任务栏。新增公开接口检查包括：

- 缩小、扩大、移动宿主后内容仍与按钮区域相接，多次 reconcile 不重复扣宽；正常退出恢复当前布局。
- 连续三次真实 fixture 窗口层次销毁/重建后保留最新快照、原控制器菜单路由，每次都只有一个子窗口。
- 子窗口已消失、宿主已重建或自身窗口被 reparent 后的清理，不把旧空间写回无关宿主。

`03-red-layout.log` 保留首次公开 reconcile tracer 的编译失败，`03-green-layout.log` 保留通过记录。其余 fixture 和全目标测试结果见 `03-tests.log`；strict Clippy 见 `03-clippy.log`。这些是原生窗口 fixture 行为证据，不是实际 Explorer 重启或用户显示缩放变更的证据。

已合并集成 tip `a04a2c2` 的任务 04 网速/CPU/连接选择与电源恢复逻辑。合并后 fmt、all-target check、**32 个测试（含 10 个 taskbar native fixture）**、strict Clippy 和构建通过，输出见 `03-fmt.log` / `03-check.log` / `03-tests.log` / `03-clippy.log` / `03-build.log`。fixture 每个行为已在一次性独立子进程中执行；控件可能保留 native helper window，测试不再在进程退出前强制把该线程切回原 desktop，避免无意义的 ERROR_BUSY teardown 失败。未切换用户输入 desktop。

API 查询先通过 Context7 的官方 Win32 文档库，查询 TaskbarCreated、child destruction 和 DPI 消息；具体 Rust 调用由 pinned `windows = 0.62.2` 绑定及实际编译校验。Context7 返回的 DestroyWindow 文档明确父窗口销毁会销毁 child；DPI 文档区分 top-level 与 child 通知。

## 实机验收准备与未完成项

`scripts/smoke-taskbar.ps1 -RecoveryWatchSeconds <秒>` 新增观察阶段。脚本仅启动/正常退出它自己创建的 Rust PID；观察 root HWND/PID 的变化、以 nominal 25 ms 周期发现新 root、确认唯一可见且未裁切/重叠的子窗口、记录恢复毫秒数与每次布局/DPI/文字，最后测试实际 native 菜单、打开主界面及正常退出。脚本不重启 Explorer、不改变显示设置、不发送 synthetic TaskbarCreated；实际 shell/设置操作必须另行协调。轮询记录是 first-observed root 的时间，不冒充精确的系统创建时刻，25 ms 是请求的轮询间隔而非操作系统调度上限。

截至本记录，尚未运行本分支的实机应用，尚未重启真实 Explorer、调整真实任务栏占用/通知区域或用户显示缩放。任务 03 保持 **in-progress**；实际 Windows 26200.9457 / StartAllBack 3.9.27 下重复恢复、5 秒时限、占用与 DPI 变化验收仍待协调后的记录，不能用 fixture 或 synthetic broadcast 替代。
