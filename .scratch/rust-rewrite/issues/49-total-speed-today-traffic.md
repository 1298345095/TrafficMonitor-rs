# 49: 补齐总网速与今日流量显示

**What to build:** 补齐固定 Lite 基准已有的总网速、今日流量显示项目，在共享显示设置、任务栏、主悬浮窗及旧皮肤中使用真实数据，并应用此前保留的导入设置。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)；[17：宿主历史流量记录](17-host-traffic-history.md)；[26：XML 与透明图片皮肤兼容](26-legacy-xml-png-skins.md)；[32：任务栏外观与图形显示](32-taskbar-appearance-graphs.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

总网速、今日流量已贯通设置、任务栏、主悬浮窗、外观、历史缓存和 XML 皮肤；有效零/失败、自然日、导入保护与旧格式有回归。这里的未闭票不代表两项监控尚未实现。

## 剩余工作

将既有实现/回归/双审及当前界面证据逐项对应原六 AC，完成最终交付范围核对；不扩造旧 INI 格式或扩大未测系统结论。

## 验收条件

- [ ] 总网速取同一有效基础网络快照的上下行 B/s 之和；任一所需读数不可用时明确不可用，不混入进程网速或把未知值补为零。
- [ ] 今日流量使用既有宿主历史的当前本地自然日累计，包含已有宿主导入与新版独立记录的既定合并规则；加载或读取错误不可伪装为零，真正空日可显示零，跨日自动更新。
- [ ] 两项可在共享显示设置中选择、保存、重开，并贯通任务栏和主悬浮窗；单位、标签、布局和语言沿既有约定，基础采集与历史累计不因显示或重绘而重复执行。
- [ ] 旧配置中的显示掩码、标签与逐项颜色按真实 enum /颜色序映射；此前保留值可应用，明确保护原生新选择，不重置其他设置。颜色顺序依据 `E:/RIIR/TrafficMonitor-rs-notes/ticket32-appearance-source-map-color-order-addendum.md`，不混淆 enum、ordinal 与颜色 offset。
- [ ] XML皮肤中这两项从既有保留的不可用绑定接到真实指标；INI皮肤保留原版四项及原布局，默认原生浮窗可显示新两项；保留用户文字。32的外观和适用图形复用同一有效数据及明确量程，不将累计字节当作 B/s。
- [ ] 用有效零值、失败状态、网络数据同区间、自然日跨日、保存重开、保留导入保护及旧皮肤样本验证；经独立 Spec /Standards 双审及适当集成检查，未实测的系统环境仍如实列明。

## 证据

[实现与回归](../evidence/49-total-speed-today-traffic.md)、[合流复核](../evidence/42-34-49-combined-merger-review.md)、[后续皮肤/历史界面](../../feature-parity/batch-1-evidence.md)。
