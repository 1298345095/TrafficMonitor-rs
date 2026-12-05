# StartAllBack 实机单屏兼容验收

Status: ready-for-agent
Progress: verified on the recorded single-display host

## 范围与环境

用户于 2026-12-04 要求开始 StartAllBack 实机回归，随后选择本次只做单屏。宿主 Windows 11 build 26200.9457、StartAllBack 3.9.28，`LegacyTaskbar=1`；一块 2560×1600 / 144 DPI 屏幕，任务栏位于底部。测试没有切换 StartAllBack 设置或重启宿主 Explorer，任务栏宿主 PID 始终为 3856。

复用三屏 VM 已验收的正式自包含包，源码 `2bac3ab0e31621c9c9f454e3b59e2724fa94679c`，build id `0.1.0-2bac3ab0e316-1796418038395`。本次启动前逐项核对解压包 260 个文件的长度和 SHA-256，没有更换包内文件。

## 结果

- 透明、不透明、再次透明启动三个阶段通过，三个产品进程均正常退出，退出码 0。
- 每个启动、最终显示和退出阶段要求三个连续有效样本。经典任务按钮容器缩窄，监控与排行区紧邻其右侧；排行宽 150px，对应 150% 缩放下的 100 DIP。截图中的任务按钮适配了缩短后的空间。开始按钮和任务栏根窗口位置保持不变；正常退出后通知区和 ReBar 也恢复启动前的边界。
- 通过实际 WinUI ToggleSwitch 隐藏、恢复任务栏监控，各阶段三个稳定样本确认窗口及预约同步释放、重建。
- 真实 SetCursorPos / SendInput 点击命中 `TrafficMonitorRs.RankingArea.v1`，打开并固定排行弹窗；再次点击同一入口后弹窗关闭。弹窗宽 900px，符合 144 DPI 的 600 DIP 宽度。
- 两次透明模式的非文字背景取样：监控区各 370 点、排行区各 180 点均与启动前任务栏完全相同。独立系统背景控制区各 120 点也完全相同。不透明模式监控区 370 点全部改变，排行区及控制区保持一致。此处只声称所记录空白背景样本一致，不声称整帧逐像素相等。
- 原始 29 个用户文件数量、长度和 SHA-256 全部恢复一致，测试数据已归档；没有遗留测试产品进程，游标位置已恢复。

## 证据

外部目录：`E:/RIIR/TrafficMonitor-rs-notes/startallback-real-20261204/`。

最终通过记录位于 `run02/`：`result.json`、`restoration.json`、`environment.json`、`real-ranking-click.json`、`backdrop-top-band.json`，以及各阶段窗口快照和任务栏截图。`acceptance.ps1` 和 `check-backdrop.ps1` 保留复核步骤；证据文件哈希汇总见上级 `acceptance.json`。

`run01/` 的首轮在 UIA 选择器误选同名 TextBlock 后停止，属于验收脚本失败，产品及原数据已正常收尾。`run02/backdrop-samples.json` 的早期中线取样包含启动前任务按钮文字，没有用作透明背景通过证据；最终取样脚本使用不含文字的顶部空白带。

本轮未修改产品代码，因此没有重跑 Cargo 测试。此前源码的工作区 697 passed / 8 ignored、Clippy/fmt 结果继续适用。StartAllBack 实机多屏、四屏 VM 仍未验收；本轮没有覆盖 StartAllBack 的其他样式、自动隐藏、竖向任务栏或 Explorer 重启。
