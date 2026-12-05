# 22: 首版集成验收

**What to build:** 针对实际 ZIP 和对应构建，验证用户日常任务栏流程、两套数据导入、服务恢复与诊断，形成首个可试用版本的可复查结论。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)；[07：崩溃材料与构建关联](07-crash-artifacts.md)；[10：UDP、IPv6 与网络归属](10-udp-ipv6-network-attribution.md)；[12：任务栏进程显示与排行](12-process-taskbar-ranking.md)；[13：进程连接详情](13-process-connection-details.md)；[14：采集故障自动恢复](14-collection-service-recovery.md)；[15：登录自启与采集生命周期](15-login-and-session-lifecycle.md)；[16：原版配置导入](16-import-host-settings.md)；[18：宿主历史流量导入](18-import-host-traffic-history.md)；[20：进程监控设置与历史导入](20-import-process-monitor-data.md)；[21：ZIP 分发与服务维护](21-zip-and-service-maintenance.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** not-applicable
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

普通权限运行、导入、界面、任务栏及正式包均已有分项验证；当前集成验收尚未闭环。

## 剩余工作

以同一当前正式构建复核基础功能与四类导入、已安装服务下的进程功能、故障/休眠/网络恢复及诊断，再进入 23。旧 Win32 表单的闪烁问题已由 Reactor 界面替代，不继续作为待开发项。

## 验收条件

- [ ] 用实际交付包验证未安装服务时的普通权限启动、基础指标、设置和导入；取消服务安装授权后仍可使用基础功能。
- [x] 在首版目标 Windows/StartAllBack 环境验证持续嵌入，记录 Explorer 重建到恢复显示的实际耗时，每次要求不超过 5 秒。
- [ ] 安装服务后验证进程排行、实时详情、连接、历史及已支持的协议/地址族，并确认登录、退出和注销期间的采集行为。
- [ ] 分别验证主程序配置、主程序历史、进程监控设置和进程历史的导入、重复导入及重启恢复，核对原数据未变。
- [ ] 执行服务退出、采集停滞、网络切换和休眠恢复检查；基础监控持续可用，恢复不重复提权或累计。
- [ ] 从默认日志还原普通启动、主动退出及服务故障恢复；检查日志轮转、调试开关和可匹配构建的异常材料。
- [ ] 记录构建、环境、步骤、预期、实测、日志位置与未通过项，未实测的场景不标通过；这里只验证，不把遗漏功能揉成无边界实现任务。
- [ ] 只有首版要求全部通过才交给 23 日常试用；本票的专项检查不能替代 7 天真实试用。

## 证据

[WinUI 功能窗口](../../modern-ui/feature-windows-evidence.md)、[原生位置正式包](../../taskbar-position/issues/01-native-position.md)、[既有导入/服务阶段记录](../evidence/22-current-zip-phase1-result.md)。
