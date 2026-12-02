# Explorer 恢复期间的任务栏短暂重叠

Status: resolved
Type: task

## 现场与失败信号

用户确认 issue 06 候选已无背景残留，悬停和右键正常。一次真实 Explorer 重启后，通知区图标逐个恢复时会短暂与监控重叠，稳定后恢复正常，因此 issue 04 仍未验收通过。

真实轨迹 `E:/RIIR/TrafficMonitor-rs-notes/dcomp-taskbar-live-e508a7c-20261201/manual-fix-v1/recovery.jsonl` 有 761 条采样，含两个可见监控右边缘超出 ReBar 的样本，均为 36 物理像素。`check-host-bounds.ps1 -Trace <该轨迹>` 退出码 1，`visibleEscapes=2`。程序已正常退出（0），用户日常目录未用于验收。

先比较三个可证伪假设：宿主缩窄后的 250ms 轮询间隙、应用按钮布局重置、透明背景旧画面。私有桌面回归连续四次将宿主缩窄 36px 并重置按钮宽度，没有安装任务栏定时器；修复前不能收到布局请求，测试失败。该场景只依赖真实 Win32 几何变化，不依赖图片或透明像素，证明现有布局协调缺少事件入口。

## 实现

复用现有 windows-rs 0.62.2 的 `SetWinEventHook`，只订阅当前 Shell 进程的 `EVENT_OBJECT_LOCATIONCHANGE`，采用 `WINEVENT_OUTOFCONTEXT`。现有依赖已具备此能力，无需新增 crate。回调与 hook 所有者同属 UI 线程，释放时在同一线程 `UnhookWinEvent`。

仅通过已支持的经典/原生桥接层次查找自有类、自有线程的监控 HWND，再由其 WndProc 校验 hook、事件源和成功提交的宿主/按钮矩形。失效时隐藏自有监控及排行入口，将标量 HWND 异步投递给桌面控制器。控制器释放只读借用后走原有布局协调入口；回调不取得 `TaskbarDisplay` 或桌面状态的可变借用。

每次成功布局更新几何快照，相同状态的延迟事件和自身位置事件不再触发重排；多次宿主事件合并为一次待处理请求。250ms 轮询继续覆盖发现、重建与重试。新 Explorer 代际的 view/state 拥有新 hook，旧 hook 随旧 state 释放。此处理是异步事件响应，不宣称与 Explorer 的跨进程布局原子提交；真实恢复过程仍需人工复核。

参考：[SetWinEventHook](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook)、[UnhookWinEvent](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-unhookwinevent)。

## 验证

2026-12-01：新增回归先红后绿。60 项 `taskbar_display` 用例通过，其中三项覆盖不启用轮询时的连续宿主缩窄、按钮重置、旧监控/排行入口先隐藏、重排后无空白/重叠、原生命中保留、稳定后无自触发循环，以及原生桥接窗口连续三次重建后的 hook 重新关联。库 Clippy 沿用 issue 05 的既有抑制后通过；全目标编译通过（保留既有 `disable_process_lookups_for_test` 未使用警告）。

真实 Explorer 重启复核：`manual-layout-v2/recovery.jsonl` 共 3189 个约 50ms 间隔样本，Shell PID 从 14624 变为 40536，`check-host-bounds.ps1` 未检出可见越界。用户确认恢复时短暂隐藏但无重叠。程序通过菜单命令正常退出（0）。事件响应的隐藏行为符合此次设计；不声称跨进程布局原子化或排除了采样间隔内的所有中间状态。

用户同时发现速率数字变化导致宽度往返变化，记录显示 278/293/298px 三种宽度。这是独立的数值预留问题，转 [issue 08](08-stable-rate-width.md)，issue 04 继续保持 claimed。
