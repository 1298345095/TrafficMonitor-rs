# 01：修复任务栏显示的原生鼠标命中

Status: ready-for-human
Progress: automated-verification-complete

2026-12-01：代码和自动回归已完成，等待用户确认真实任务栏悬停与右键表现。

## 原因与方案

`LWA_COLORKEY` 将背景像素同时变成鼠标穿透区域。修复前，在不可见的私有桌面上对同一空白点调用 `WindowFromPoint`：不透明模式返回自己的显示窗口，透明模式返回下方宿主。原先直接给 HWND 发送消息的测试绕过了此原生目标选择。

扩大到 Windows 11 原生 bridge 夹具后，还发现可见的遗留容器会挡住自有显示/排行入口。现在只调整自有窗口的相邻层级，保持输入层、可选排行入口、显示层在遗留容器上方，稳定刷新时不重复重排。

透明模式创建与显示矩形完全重合的自有同级输入窗口，采用 alpha=1/255 的黑色表面；它在视觉上近乎透明，保留原生命中。不能将其放在颜色键窗口内部，因为父级透明洞也会跳过子窗口。渲染仍使用既有 GDI 缓冲绘制和颜色键；输入窗口共享同一稳定装箱状态并复用既有鼠标消息分派。控制器的悬停/点击锚点切换到真正接收输入的窗口。不透明模式销毁输入层，由显示窗口直接接收鼠标。

现有 `windows` crate 已提供所需的窗口、透明度和命中 API；这里是具体 Win32 策略的薄适配，无需新增依赖。独立排行入口继续使用既有实现。隐藏、恢复、重建、迁移和销毁跟随任务栏显示及原保留空间租约；所有 HWND 操作检查自有状态身份。

## 验证

- [x] 先复现失败，再修复：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-pointer-red-20261201.log` 保留初始失败。
- [x] 两种宿主中，对每个状态的矩形边缘、字形区和空白区取 36 个原生命中样本，外部点不被输入层拦截；可选排行入口仍单独命中。
- [x] 实际 `WindowFromPoint` 样本按生产规则分类后送入既有悬停状态机，400ms 后只打开一次，区域内移动持续保持。
- [x] 先按原生命中选择目标，再发送右键按下/抬起；由 `DefWindowProc` 生成上下文菜单，验证控制器消息与屏幕坐标。进程上传/下载行和独立入口分别保留 0/1/2 动作，双击不会误触宿主快捷操作。
- [x] 透明/不透明切换、字体改变后的布局、输入层/显示层被销毁或重设父窗口后的恢复、隐藏恢复、跨 DPI 上下文的副任务栏迁移、清理释放均覆盖；原有字形连续刷新检查继续通过。
- [x] 六组定向回归合计 98 passed / 0 failed / 1 个既有显式 WinUI ignored：`taskbar_display`、`taskbar_appearance_native`、`ranking_interactions`、`process_ranking_window`、`native_ranking_tooltip`、`desktop_exit`。日志：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-pointer-regressions-20261201.log`。
- [x] 后续仅加强任务栏夹具的隐藏/字体/跨 DPI 断言，最终 `taskbar_display` 56 passed / 0 failed，日志：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-pointer-final-display-20261201.log`。不将这次重复执行另加到 98 项总数。
- [x] 主程序 Clippy、`cargo fmt --check` 与 `git diff --check` 通过。Clippy 沿用既有四项排除：`collapsible_if`、`chunks_exact_to_as_chunks`、`manual_is_multiple_of`、`manual_midpoint`。日志：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-pointer-clippy-20261201.log`。
- [ ] 用户在真实 Explorer 任务栏持续悬停、跨字形/空白移动并右键确认。

私有桌面不能读取真实鼠标位置；原生命中样本加领域状态机验证不等于完整物理悬停验证。本次未操作真实 Explorer、物理鼠标、服务/UAC、网络或用户数据目录。使用既有 E: target，保持 Cargo 默认增量配置；没有更改编译 profile 或设置 CARGO_INCREMENTAL。

## 交付

源码提交 `b4901eb258508ee8e5f2adf198ccb805b691bc5c`。从干净源码生成的精简包：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-pointer-package-20261201/TrafficMonitor-rs-0.1.0-b4901eb25850-1796142399492-windows-x64.zip`。

ZIP SHA256：`E34164A1AEED2D18C00DFB5BF288404F5579703033BD6EF068192B97FA4996CE`。解压核验 4 文件及哈希通过；收据与验证日志位于同一输出目录的 `receipt.json`、`extraction-verification.json`。分发依赖既有 x64 Windows App Runtime 2（最低 2.6.4），未附带 DLL/MUI。打包核验没有启动程序，真实任务栏观察仍待用户确认。
