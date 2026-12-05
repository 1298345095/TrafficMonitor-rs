# 任务栏透明背景

Status: ready-for-agent
Progress: resolved
Updated: 2026-12-04

透明背景开关、颜色对兼容、实色模式和前景颜色保持已实现。当前实时绘制使用 DirectComposition/Direct2D Alpha；旧 GDI 颜色键及其额外输入层已被后续实现取代。

原生 Win11 通过 XAML 布局预约保留全尺寸背景桥，经典/StartAllBack 保留对应父背景策略。Win11 三屏背景与真实输入、StartAllBack 3.9.28 单屏透明/实色切换，以及原生左右位置正式包的空白背景取样均已通过。

证据：[原生背景](../../native-taskbar-backdrop/issues/01-preserve-native-backdrop.md)、[三屏输入和背景](../../taskbar-display-selection/issues/02-cross-display-hover-acceptance.md)、[StartAllBack 单屏](../../taskbar-display-selection/issues/04-startallback-single-display-acceptance.md)、[左右位置](../../taskbar-position/issues/01-native-position.md)。完整版本/布局矩阵另由主线 34–36 跟踪，不扩大本票实测范围。
