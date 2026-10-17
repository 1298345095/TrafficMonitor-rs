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

## 整合待办

待 16 合入后，在具体宿主导入模块应用之前保留的悬浮窗设置，并覆盖“保留新版修改”的回归；完成后再关闭票据。
