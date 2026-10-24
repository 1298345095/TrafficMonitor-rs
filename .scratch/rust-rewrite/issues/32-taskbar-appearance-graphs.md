# 32: 任务栏外观与图形显示

**What to build:** 用户调整任务栏字体、逐项颜色、文字标签、主题预设与图形显示，设置立即生效且不会破坏持续显示。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-24 按用户扩展的先行编码许可认领：05已resolved，03代码及恢复 /DPI修正已实现并经独立双审，正式03仍保留通知区宽度实测。先在独立工作树推进本票外观 /图形，不改变03的Blocked by、未完条件或已验证的StartAllBack资源归属 /恢复边界。本票六项原AC未完成，31/48不变。固定原版源码与当前Rust缺口的只读准备见外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket32-appearance-source-map.md`；新的当前桌面视觉或系统显示操作另行协调。

## 验收条件

- [ ] 补齐基准中的字体、逐项颜色、自定义标签、单位布局、数值对齐、间距和相关外观设置。
- [ ] 提供主题预设及系统深浅主题适配，配置能保存并应用此前导入的适用外观值。
- [ ] 利用率与网速图形使用同一有效指标快照，比例和单位明确，缺失采样不画成真实零数据。
- [ ] 变化字体、数字位数及监控项后正确重新布局，保持数字可读，不削弱已验证的 StartAllBack 持续显示与恢复。
- [ ] 配置与预览保持界面响应，显示效果接近基准；不要求复制没有用户行为差异的内部渲染开关。
- [ ] 保留主题切换、长标签、不同 DPI、图形和恢复后的视觉验证。

## 实现候选（未闭票）

2026-10-24 外观/图形、原生设置及16保留值激活代码已形成候选；定向自有fixture与strict all-target Clippy通过，具体源码/范围/红绿/未实测边界见 [32候选证据](../evidence/32-taskbar-appearance.md)。等待独立双审及根集成gate；六AC不勾选、依赖与Progress不改。TotalSpeed/TodayTraffic显示绑定的已确认漏项由 [49](49-total-speed-today-traffic.md) 承接，保留值未应用状态维持真实。

