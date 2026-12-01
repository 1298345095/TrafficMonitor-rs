# 悬浮窗口启动时的黑色矩形

Status: ready-for-human
Progress: verified

用户确认发生在显示网速、CPU、内存的小悬浮窗口：启动先出现黑色矩形，稍后恢复。

## 原因与修改

原先 `FloatingWindow::create` 在初始皮肤加载之前就显示默认 GDI 窗口，仅将首帧加入待绘制区域。控制器还需要构造其他窗口和启动 WinUI，之后才进入消息循环；窗口在此期间没有提交首帧。

- 增加延后展示的构造入口，保留用户的可见性设置，初始皮肤加载期间保持隐藏。
- 控制器恢复初始皮肤后才展示；皮肤加载失败则展示已准备的默认外观。
- 隐藏到显示时调用 `UpdateWindow`，同步处理待绘制帧，不等待控制器消息循环；正常周期刷新仍走原来的失效区域与缓冲绘制。
- 保留原有 `create` 的即时展示契约和隐藏、全屏隐藏、恢复入口行为。

## 验证

- 私有非输入桌面夹具在启动消息循环之前查询真实 HWND 的待绘制区域。修复前失败：窗口已可见但首帧仍待绘制；增加同步绘制后通过。
- 该信号验证首帧提交时序，未以私有桌面屏幕 DC 读色结果冒充真实桌面的黑框像素复现。
- 默认、PNG、BMP 三种初始外观均在准备期间隐藏，展示后没有未完成的绘制区域；原有 PNG/BMP/默认切换及失败回滚测试通过。
- `floating_window` 4 项、`png_window` 1 项、完整控制器的悬浮窗/任务栏恢复与正常退出 1 项通过。
- `cargo fmt --all --check`、`git diff --check`、桌面产品 Clippy 通过（沿用既有四项 lint 排除）。打包结果在交付时补记。

## Comments

- 2026-12-01：用户确认新版启动时不再出现黑框。
- 未修改真实用户设置或启动真实桌面的产品窗口。实际启动的视觉结果仍待用户确认。
- RED：`E:/RIIR/TrafficMonitor-rs-notes/startup-black-floating-red-20261201.log`。
- GREEN：`E:/RIIR/TrafficMonitor-rs-notes/startup-black-floating-green-20261201.log`。
- Win32 文档说明 `UpdateWindow` 在待绘制区域非空时直接发送 `WM_PAINT`，绕过消息队列：<https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatewindow>。

## 交付

- 源码：`fa9f92bd373ee23689598f5f1f122e213037f2ee`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/floating-first-frame-package-20261201/TrafficMonitor-rs-0.1.0-fa9f92bd373e-1796147672537-windows-x64.zip`，6,015,173 字节。
- SHA256：`751165F61B5A1B483ACAEC0257A4239E2D16FE5E6B6409A787247EAEA90B3552`。
- 沿用精简 framework-dependent 发布方式，52 个文件干净解压及哈希核验通过；打包验证未启动产品。
