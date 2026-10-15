# 05: 基础显示设置与保存

**What to build:** 用户在原生设置界面选择任务栏监控项、顺序、单位和刷新间隔，立即看到结果，并在重启后保留设置。

**Blocked by:** [02：StartAllBack 任务栏嵌入](02-startallback-embedding.md)；[04：基础网速与 CPU 监控](04-basic-network-cpu.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## Comments

- 2026-10-15：任务 02、04 已合入并完成验收；认领到独立分支 `codex/ticket-05-settings`，由 GPT-6.1 Sol 实现。

## 验收条件

- [ ] 设置中可选择现有上下行、CPU、内存监控项及排列顺序，并调整单位与基础刷新间隔。
- [ ] 应用设置后任务栏立即反映选择，布局适应内容，界面保持响应。
- [ ] 保存到独立用户数据目录，重启恢复；保存失败给出可定位原因，不假装已保存成功。
- [ ] 输入超出可用范围时得到明确反馈；有效值与实际刷新行为一致。
- [ ] 设置入口仍以普通权限工作，不要求采集服务。
- [ ] 记录配置加载与保存结果，并验证修改、重启恢复和保存失败场景。

