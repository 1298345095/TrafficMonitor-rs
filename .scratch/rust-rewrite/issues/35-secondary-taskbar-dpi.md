# 35: 副屏选择与跨屏缩放

**What to build:** 用户勾选主屏或持久设备对应的一块/多块任务栏，各屏独立布局；全部所选屏幕不可用时临时回主屏，重连恢复。

**Blocked by:** [33：Windows 10 原生任务栏](33-windows10-taskbar.md)；[34：Windows 11 原生任务栏](34-windows11-taskbar.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

已从旧单选扩展为用户授权的多屏勾选。主屏角色和持久设备选择、去重、混合 DPI、部分/全部断开与重连、跨屏排行输入和 Explorer 恢复均已实现；Win11 VM 三屏验证通过。

## 剩余工作

四屏及以上、Windows 10 和 StartAllBack 实机多屏仍待验证；原生右侧位置的多屏验收另见位置票。VM 显示拓扑结果不冒称物理显示器热插拔证据。

## 验收条件

- [x] 设置中可勾选一块或多块任务栏，兼容旧单选设置；按用户于 2026-12-04 批准的多屏规格执行。
- [x] 切换目标后释放原位置并在新位置显示，用户选择可保存和恢复。
- [x] 处理增删、编号变化与目标失效；部分断开保留其余已选屏，全部断开才临时回主屏，选择保留并在重连后恢复。
- [x] 跨显示器 DPI 变化后布局、文字和命中区域一致，已有显示与恢复要求继续满足。
- [ ] 验证原生 Windows 10/11 路径并记录适用版本；StartAllBack 的相关布局按实际可用环境验证。
- [ ] 保留双屏选择、不同 DPI、副屏拔除及任务栏重建证据；设备不足时不把模拟结果表述为实机通过。

## 证据

[多屏选择](../../taskbar-display-selection/issues/01-select-displays.md)、[跨屏输入](../../taskbar-display-selection/issues/02-cross-display-hover-acceptance.md)、[重建与负坐标/主屏切换](../../taskbar-display-selection/issues/03-multidisplay-recovery.md)。
