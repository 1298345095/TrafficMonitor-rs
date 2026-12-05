# 32: 任务栏外观与图形显示

**What to build:** 用户调整任务栏字体、逐项颜色、文字标签、主题预设与图形显示，设置立即生效且不会破坏持续显示。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

字体、逐项颜色、自定义标签、单位/布局、主题预设和图形均已实现，已有 WinUI 设置、DirectWrite/DirectComposition 渲染及预设修复；不再处于候选待接入阶段。

## 剩余工作

在最终构建上补齐原六项的视觉证据对照，明确主题、长标签、DPI、图形与恢复组合的实际覆盖范围；未记录的组合不标通过。

## 验收条件

- [ ] 补齐基准中的字体、逐项颜色、自定义标签、单位布局、数值对齐、间距和相关外观设置。
- [ ] 提供主题预设及系统深浅主题适配，配置能保存并应用此前导入的适用外观值。
- [ ] 利用率与网速图形使用同一有效指标快照，比例和单位明确，缺失采样不画成真实零数据。
- [ ] 变化字体、数字位数及监控项后正确重新布局，保持数字可读，不削弱已验证的 StartAllBack 持续显示与恢复。
- [ ] 配置与预览保持界面响应，显示效果接近基准；不要求复制没有用户行为差异的内部渲染开关。
- [ ] 保留主题切换、长标签、不同 DPI、图形和恢复后的视觉验证。

## 证据

[外观实现](../evidence/32-taskbar-appearance.md)、[任务栏 GPU 渲染](../../direct2d-migration/issues/04-taskbar.md)、[预设修复](../../taskbar-presets/issues/01-preset-load-and-color-fringes.md)、[实际预设高亮](../../taskbar-presets/issues/02-effective-preset-highlight.md)。
