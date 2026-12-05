# 48: 最终兼容验收

**What to build:** 对固定 Lite 基准和 ProcessNetMonitor 功能逐项核对最终交付包，以可复查证据说明功能、稳定性和支持环境是否达到替代要求。

**Blocked by:** [23：连续 7 天日常试用](23-seven-day-daily-trial.md)；[26：XML 与透明图片皮肤兼容](26-legacy-xml-png-skins.md)；[27：CPU 频率监控项](27-cpu-frequency-monitor.md)；[28：GPU 利用率监控项](28-gpu-utilization-monitor.md)；[29：磁盘利用率监控项](29-disk-utilization-monitor.md)；[30：网络详细信息](30-network-details.md)；[31：历史流量完整浏览](31-history-browsing.md)；[32：任务栏外观与图形显示](32-taskbar-appearance-graphs.md)；[36：其他任务栏布局](36-taskbar-layout-variants.md)；[37：进程签名分类](37-process-signature-category.md)；[38：进程右键操作](38-process-context-actions.md)；[40：归属地数据库管理](40-geolocation-database-management.md)；[43：UDP 回退与采集方式切换](43-udp-fallback-mode-switching.md)；[44：进程排行的完整交互](44-process-ranking-interactions.md)；[45：流量与内存提醒](45-traffic-memory-notifications.md)；[46：界面语言切换](46-interface-localization.md)；[47：版本检查与帮助入口](47-version-check-and-help.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** not-applicable
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

已有固定基准对照、后续功能补齐、WinUI 全窗口、正式打包与任务栏专项验收；不再是完全未开始。

## 剩余工作

对当前交付构建整合完整功能对照、22 集成与 23 七天试用、采集/布局矩阵及符号/日志证据，给出最终替代结论。未验证范围继续列明。

## 验收条件

- [ ] 使用规格锁定的 TrafficMonitor Lite 与 ProcessNetMonitor 基准建立功能对照，覆盖已批准范围；旧 DLL ABI、通用插件层、内置温度和其他架构不误列为本期承诺。
- [ ] 逐项记录功能入口、预期、实测、构建和证据，明确通过、差异与未完成，不用一个整体勾选替代功能核对。
- [ ] 确认全部 Rust、统一原生界面加采集服务的两进程方案，普通权限基础功能和可选服务边界保持成立。
- [ ] 复查两套数据导入、重复导入、独立保存、旧皮肤、采集切换及故障恢复，不把后续功能造成的回归忽略。
- [ ] 支持环境清单列明实际验证的 Windows/StartAllBack 版本、任务栏布局和 DPI，未验证环境不能宣称已通过。
- [ ] 核对 7 天日常试用与专项恢复证据及其对应构建；明确后续变更后的验证覆盖，不把旧构建记录冒充最终构建实测。
- [ ] 检查最终包、服务维护入口、日志轮转、异常材料和符号关联；记录正式替代仍缺少的证据。
- [ ] 发现缺口时创建范围明确的后续问题，保持本票作为验收而非无限扩大的实现任务；未满足规格时输出未通过结论。

## 证据

[当前状态索引](../README.md)、[功能补齐与独立运行](../../feature-parity/batch-1-evidence.md)、[WinUI 窗口](../../modern-ui/feature-windows-evidence.md)、[任务栏正式包](../../taskbar-position/issues/01-native-position.md)。
