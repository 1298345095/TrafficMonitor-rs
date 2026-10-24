# 48: 最终兼容验收

**What to build:** 对固定 Lite 基准和 ProcessNetMonitor 功能逐项核对最终交付包，以可复查证据说明功能、稳定性和支持环境是否达到替代要求。

**Blocked by:** [23：连续 7 天日常试用](23-seven-day-daily-trial.md)；[26：XML 与透明图片皮肤兼容](26-legacy-xml-png-skins.md)；[27：CPU 频率监控项](27-cpu-frequency-monitor.md)；[28：GPU 利用率监控项](28-gpu-utilization-monitor.md)；[29：磁盘利用率监控项](29-disk-utilization-monitor.md)；[30：网络详细信息](30-network-details.md)；[31：历史流量完整浏览](31-history-browsing.md)；[32：任务栏外观与图形显示](32-taskbar-appearance-graphs.md)；[36：其他任务栏布局](36-taskbar-layout-variants.md)；[37：进程签名分类](37-process-signature-category.md)；[38：进程右键操作](38-process-context-actions.md)；[40：归属地数据库管理](40-geolocation-database-management.md)；[43：UDP 回退与采集方式切换](43-udp-fallback-mode-switching.md)；[44：进程排行的完整交互](44-process-ranking-interactions.md)；[45：流量与内存提醒](45-traffic-memory-notifications.md)；[46：界面语言切换](46-interface-localization.md)；[47：版本检查与帮助入口](47-version-check-and-help.md)

**Status:** ready-for-agent

**阶段：** 最终兼容验收

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** pending

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [ ] 使用规格锁定的 TrafficMonitor Lite 与 ProcessNetMonitor 基准建立功能对照，覆盖已批准范围；旧 DLL ABI、通用插件层、内置温度和其他架构不误列为本期承诺。
- [ ] 逐项记录功能入口、预期、实测、构建和证据，明确通过、差异与未完成，不用一个整体勾选替代功能核对。
- [ ] 确认全部 Rust、统一原生界面加采集服务的两进程方案，普通权限基础功能和可选服务边界保持成立。
- [ ] 复查两套数据导入、重复导入、独立保存、旧皮肤、采集切换及故障恢复，不把后续功能造成的回归忽略。
- [ ] 支持环境清单列明实际验证的 Windows/StartAllBack 版本、任务栏布局和 DPI，未验证环境不能宣称已通过。
- [ ] 核对 7 天日常试用与专项恢复证据及其对应构建；明确后续变更后的验证覆盖，不把旧构建记录冒充最终构建实测。
- [ ] 检查最终包、服务维护入口、日志轮转、异常材料和符号关联；记录正式替代仍缺少的证据。
- [ ] 发现缺口时创建范围明确的后续问题，保持本票作为验收而非无限扩大的实现任务；未满足规格时输出未通过结论。

## 已确认的后续问题

2026-10-24：依原AC8建立[49：总网速与今日流量显示](49-total-speed-today-traffic.md)。固定Lite基准已包含两项，当前typed显示项目和旧皮肤绑定仍缺失；原05与32的具体范围不能替代这两项实际功能。本票状态 /原Blocked by /原验收均保留，49未补齐时不能给出完整Lite基准通过结论。

同日固定基准入口/实现对照继续确认六组漏项，依原AC8单列[50：浮窗不透明度与越界](50-floating-opacity-bounds.md)、[51：宿主快捷动作](51-host-shortcut-actions.md)、[52：托盘定制](52-tray-icon-preferences.md)、[53：深浅主题皮肤](53-theme-dependent-skins.md)、[54：进程数据刷新](54-process-refresh-selection.md)、[55：进程统一主题](55-process-shared-theme.md)。它们只补已批准Lite/ProcessNetMonitor行为；具体源码与PNM数据发布/详情重绘的区别见[取证与责任说明](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)。各票pending，原已resolved票保持原结论，本票状态、Blocked by和八项原AC不变；源码存在、旧值保留或候选准备均不能替代最终包逐项通过。

