# 36: 其他任务栏布局

**What to build:** 在基准适用的任务栏布局中，用户使用纵向或自动隐藏等设置时仍能正确查看和操作监控，支持范围有实际验证依据。

**Blocked by:** [35：副屏选择与跨屏缩放](35-secondary-taskbar-dpi.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

适用布局矩阵及经典任务栏的方向、尺寸、输入、隐藏/唤出与恢复代码已有实现和受控回归；原生 XAML 路径当前只接受横向任务栏。

## 剩余工作

纵向、自动隐藏与 DPI/副屏组合仍缺实际系统矩阵；保留原重建恢复时序要求，不将受控夹具当实机通过。

## 验收条件

- [x] 先根据固定 Lite 基准及目标系统能力列出适用的上下横向、左右纵向和自动隐藏场景，不把系统本身不支持的布局列为必须实现。
- [x] 对适用的纵向布局完成尺寸、排列、文字及鼠标区域调整，并保持用户选择。
- [x] 自动隐藏时随任务栏正常隐藏与显现，不把监控留在错误位置；显现后任务栏内内容可见可操作。
- [ ] 布局切换及 Explorer 重建后重新附着，目标任务栏重建后 5 秒内恢复的要求继续适用。
- [ ] 分别记录原生任务栏与 StartAllBack 的已验证版本、布局和限制；未证实的兼容性不标为通过。
- [ ] 保留切换方向、隐藏/唤出、DPI 变化及副屏相关组合的针对性检查结果。

## 证据

[布局代码及受控回归](../evidence/20261025-ticket36-code-acceptance.md)、[Win11 三屏实测](../../taskbar-display-selection/issues/03-multidisplay-recovery.md)、[StartAllBack 单屏](../../taskbar-display-selection/issues/04-startallback-single-display-acceptance.md)。
