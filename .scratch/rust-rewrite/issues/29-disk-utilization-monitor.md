# 29: 磁盘利用率监控项

**What to build:** 用户选择磁盘并查看利用率，设备变化或恢复后继续监控，重启应用保留选择。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** claimed

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

2026-10-17：ticket29-disk 工作树从集成分支 `4908a34` 领取；按已确认的 metrics/settings/import/native UI 公共边界执行 TDD。固定 Lite `DiskUsage.cpp` 使用 `PhysicalDisk(*)\\% Idle Time`，将空闲比例限制至 0–100，再四舍五入 `100-idle`。命名设备必须核实硬件标识，不能仅持久化可复用的磁盘序号。

## 验收条件

- [ ] 普通权限下读取基准范围内的磁盘利用率，明确设备和统计口径。
- [ ] 设置选择、指标显示与持久化贯通，已有相关导入配置可以应用。
- [ ] 磁盘新增、移除或休眠恢复后更新设备与采样状态，缺失设备不冒充有效零值。
- [ ] 采样失败可定位，其他监控与界面继续工作。
- [ ] 不因本票引入内置温度监控或要求基础程序提权。
- [ ] 用受控磁盘活动、空闲、设备选择及不可用场景验证显示和重启恢复。

## Comments

2026-10-17：05 已 resolved，本票由独立实现代理领取，在基于 integration `4908a34` 的隔离 worktree 实施。重型构建及任何实际桌面验证按当前时段协调；未完成条件保持未勾选。

