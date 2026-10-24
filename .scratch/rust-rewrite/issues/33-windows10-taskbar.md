# 33: Windows 10 原生任务栏

**What to build:** Windows 10 用户可在原生任务栏内使用已有监控和菜单，布局变化及 Explorer 重建后自动恢复显示。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-24 按用户扩展的先行编码许可认领：05已resolved，03恢复 /DPI相关代码已实现并经独立双审，正式03通知区宽度验收仍待。先核已存在的classic宿主路径及固定Win10基准，仅补真实代码缺口，不为票号强行新增后端框架；原六AC /Blocked by不改，实际Windows10版本与真实数据 /恢复验证仍须对应环境证据。当前未查询用户机器或改任务栏，31/49保持（原48主线31/48）。只读来源见外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket33-34-native-taskbar-source-map.md`。

## 验收条件

- [ ] 在明确记录版本的 Windows 10 x64 原生主屏横向任务栏上完成真实数据嵌入。
- [ ] 已有设置和菜单可操作，布局随通知区、任务栏按钮和 DPI 变化调整。
- [ ] 任务栏正常存在时持续显示，重建后 5 秒内恢复；不能仅回退托盘作为通过。
- [ ] 维持普通权限基础功能，不引入 C++ 适配程序或额外常驻 UI 进程。
- [ ] 复用已有任务栏状态与诊断约定，新增适配不破坏已验证的 StartAllBack 路径。
- [ ] 保存实际系统版本、布局、重建耗时与结果；没有对应实机证据的版本保持未验证。

