# 34: Windows 11 原生任务栏

**What to build:** Windows 11 用户在原生任务栏使用已有监控，系统布局、小组件或任务栏占用变化时保持可见并自动恢复。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

原生 Win11 横向任务栏已实现真正的 XAML 空间预约、背景保持、按钮压缩、独立 Rust 布局 DLL、多屏恢复及左右位置选项。用户已接受 Explorer 布局适配 DLL，旧的“未批准 DLL /满栏 deferred”状态已过期。

## 剩余工作

已测版本以证据为准；右侧位置的居中/多屏、实际通知区宽度变化及小组件组合仍待验证。三屏重启记录的 5420ms 从请求重启起算，不能据此断言满足“任务栏重建后 5 秒内恢复”的完整时序条件。

## 验收条件

- [x] 在明确记录版本的 Windows 11 x64 原生主屏横向任务栏完成嵌入与已有菜单操作。
- [ ] 对照基准处理居中/靠左、相关小组件和任务栏按钮占用变化，监控区域不以持续重叠或裁切交付。
- [ ] 在实际支持环境中任务栏重建后 5 秒内恢复，普通权限基础功能继续工作。
- [x] 无法满足的布局或版本明确记录，不宣称所有未来 Windows 版本均已兼容，不用托盘回退充当成功。
- [ ] 新增路径使用已有附着状态和诊断，不破坏当前 StartAllBack 与已实现 Windows 10 路径。
- [x] 保留支持版本、布局变化与逐次重建耗时的实机证据。

## 证据

[原生背景与预约](../../native-taskbar-backdrop/issues/01-preserve-native-backdrop.md)、[三屏恢复](../../taskbar-display-selection/issues/03-multidisplay-recovery.md)、[左右位置正式包](../../taskbar-position/issues/01-native-position.md)、[ADR 0016](../../../docs/adr/0016-native-taskbar-xaml-layout.md)。
