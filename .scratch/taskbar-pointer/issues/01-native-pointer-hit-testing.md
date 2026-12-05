# 任务栏显示的原生鼠标命中

Status: ready-for-human
Progress: in-progress
Implementation: complete
Acceptance: partial
Updated: 2026-12-04

## 当前实现

实时显示已改用 DirectComposition Alpha。原生 XAML 宿主移除导致穿透的 WS_EX_TRANSPARENT；经典宿主保留父背景绘制所需的对应策略。自有显示窗口、排行入口和跨屏锚点使用实际输入 HWND，随隐藏、重建、DPI、来源屏幕撤销和销毁同步更新。

旧颜色键及额外透明输入层方案已退休，不再作为当前生产路径。

## 已验证

- 私有真实 HWND 的系统命中、透明/不透明、布局改变及重建回归通过。
- Win11 VM 三屏真实悬停、跨屏点击、固定/取消固定、撤销来源屏和混合 DPI 弹窗通过。
- 原生 Win11 与 StartAllBack 实机的排行入口实际点击、固定及再次点击关闭通过。

## 待完成

原票要求的真实任务栏持续跨字形/空白移动及右键人工确认尚未完整记录，保持未验收；不将单个入口的点击结果扩大为全部物理输入矩阵。

## 证据

[当前渲染路径](../../direct2d-migration/issues/04-taskbar.md)、[跨屏输入](../../taskbar-display-selection/issues/02-cross-display-hover-acceptance.md)、[StartAllBack 单屏](../../taskbar-display-selection/issues/04-startallback-single-display-acceptance.md)、[左右位置正式包](../../taskbar-position/issues/01-native-position.md)。
