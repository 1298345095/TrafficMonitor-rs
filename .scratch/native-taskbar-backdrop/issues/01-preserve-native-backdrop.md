# 原生任务栏背景与布局预约

Status: ready-for-agent
Progress: resolved
Updated: 2026-12-04

## 已完成

- 独立 Rust XAML 布局适配 DLL 预约任务按钮空间，保留完整任务栏背景桥和通知区；恢复原 Margin/MaxWidth 与 local 状态。
- 原生/经典呈现路径按可见容器的前后关系识别，Explorer 重建后重新判断，避免副屏附着被覆盖的兼容列表。
- Win11 VM build 26300.9974 完成左侧模式居中/靠左、压力、DPI 变化、混合 DPI 三屏、负坐标/主屏切换、断开重连、异常退出与 Explorer 恢复。
- 实机 build 26200.9457、144 DPI 完成原生左右位置、透明背景、压力、排行输入及正常释放；StartAllBack 3.9.28 单屏回归也已完成。
- 热插拔早期截图的全宽黑带没有计为通过；稳定正式包重连截图背景取样通过。后续输入样式的固定窗口对照也已通过。

## 当前边界

原生 XAML 当前支持横向布局。右侧位置仅验证当前实机单屏靠左，居中/多屏与真实通知区宽度变化未实测。四屏以上、Windows 10、StartAllBack 多屏、自动隐藏与竖向组合仍由主线兼容验收跟踪。

三屏恢复的 5420ms 从请求重启起算，包含 helper 时间；不将其表述为严格五秒恢复保证。未测试的系统/布局不扩大为通过。

## 证据

- [布局决策](../../../docs/adr/0016-native-taskbar-xaml-layout.md)
- [多屏选择](../../taskbar-display-selection/issues/01-select-displays.md)
- [跨屏输入与背景对照](../../taskbar-display-selection/issues/02-cross-display-hover-acceptance.md)
- [重建、强制退出与排列](../../taskbar-display-selection/issues/03-multidisplay-recovery.md)
- [StartAllBack 实机](../../taskbar-display-selection/issues/04-startallback-single-display-acceptance.md)
- [左右位置正式包](../../taskbar-position/issues/01-native-position.md)

原始证据在 `E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/`、`win11-vm-20261204/` 和 `taskbar-position-20261204/` 各自的验收清单中。
