# 27: CPU 频率监控项

**What to build:** 用户以普通权限启用 CPU 频率监控项，在现有显示界面查看读数并保存选择，不可用时获得明确状态。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

CPU 频率读取、显示选择、保存、导入及失败状态已实现；后续 WinUI 监控项与 CPU 统计方式设置也已交付。

## 剩余工作

补齐符合既定测量条件的空闲及受控负载对照，说明参考计数器与 Rust 读数的口径。已有实际读取不改写成完整对照通过。

## 验收条件

- [x] 使用 Rust 完成 CPU 频率读取，定义展示值及单位并对照基准功能语义。
- [x] 从监控项设置选择后在已有显示界面呈现，标签、格式与排列机制一致，重启后选择保留。
- [x] 应用已有导入的相关设置；皮肤与悬浮窗复用既有监控项绑定机制，不创建额外兼容接口。
- [x] 基础频率监控不要求安装权限服务或强制提权，不可用和真实有效值有明确区别。
- [x] 采样不阻塞窗口，失败与恢复进入已有诊断路径。
- [ ] 记录受控负载、空闲及读取失败的验证，说明与对照工具的口径差异。

## 证据

[频率实现与实际测量](../evidence/27-frequency/quiet-away-late-20261025-once.md)、[CPU 统计方式](../../cpu-usage-method/issues/01-select-cpu-usage-method.md)。
