# 启动后悬停任务栏显示时继承忙指针

Status: ready-for-human
Progress: verified

用户报告刚启动的一段时间内，悬停任务栏显示会出现忙指针。

## 原因与修复

任务栏显示、透明输入层与独立排行入口没有处理 `WM_SETCURSOR`。子窗口默认处理会先交给父窗口，因此宿主处于忙指针状态时，监控区域也会采用该指针；仅设置窗口类的箭头也不足以阻止父窗口优先处理。

- 共享客户端光标处理：仅在 `WM_SETCURSOR` 的 `HTCLIENT` 命中时，设置当前系统箭头并返回已处理。
- 覆盖原显示层、复用其消息分发的透明输入层，以及独立排行入口。
- 非客户端处理继续交给默认／父窗口流程，不修改系统指针方案，也不改变悬停卡片的初始化或采集逻辑。

## 验证

- 真实任务栏适配器在私有非输入桌面连接到受控宿主。宿主的光标消息处理会设置 WAIT 或 APPSTARTING，夹具检查真实线程光标句柄和父窗口收到的消息数。
- 修复前客户端实际得到 WAIT，父窗口转发计数为 1；修复显示层后独立排行入口仍失败；覆盖全部入口后通过。
- 覆盖经典／原生宿主、不透明／透明背景以及显示层／输入层／排行入口；客户端不再把光标决定交给宿主。非客户端仍采用宿主光标。
- 该快速复现不加载 WinUI，说明复现的光标继承路径不依赖 WinUI 初始化阻塞。本轮未观察真实 Explorer 的启动内部状态，用户实际冷启动效果仍待确认。
- 整套任务栏显示 58 项测试通过；格式、差异空白检查、库／桌面 Clippy 通过（沿用既有四项 lint 排除）。包收据在交付时补记。

## Comments

- 2026-12-01，用户确认启动后悬停任务栏区域的忙指针“不出现了”。随后报告的悬停排行采样中断另见 `.scratch/hover-ranking-attribution/issues/01-multicast-intervals.md`。

- RED：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-busy-cursor-red-20261201.log`。
- 局部修复 RED：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-busy-cursor-view-only-20261201.log`。
- GREEN：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-busy-cursor-green-20261201.log`。
- Win32 参考：<https://learn.microsoft.com/en-us/windows/win32/learnwin32/setting-the-cursor-image>、<https://learn.microsoft.com/en-us/windows/win32/menurc/using-cursors>。
- 未操作真实桌面、Explorer、系统网络或服务；未修改真实用户数据。

## 交付

- 源码：`f0b74fa88ffad7da3d39be31c713f0a2fd6937b0`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/taskbar-cursor-package-20261201/TrafficMonitor-rs-0.1.0-f0b74fa88ffa-1796150860034-windows-x64.zip`，6,041,755 字节。
- SHA256：`65994CFE7C9F8CB8DFC17414D00B68647940021D1A15A037F4E40F8F1A9BCBE2`。
- 52 个文件干净解压及哈希核验通过，打包核验未启动产品。
