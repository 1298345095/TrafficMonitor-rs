# 13: 进程连接详情

**What to build:** 用户展开进程后查看子进程路径与连接详情，了解连接数量、协议、端点和状态；无法读取的内容有明确反馈。

**Blocked by:** [11：实时进程详情表](11-realtime-process-details.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-17 按用户明确允许的实施开工例外，在独立 `codex/ticket13-connections` 工作树认领，从已实现并审查的 11 开始贯通连接详情。11 的阻塞链接和未完成人工条件保持不变；正式 closure 仍须满足这些条件及本票全部验收。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [ ] 展开行显示对应子进程的 PID、可获得路径及连接表，包含协议、本地地址、远程地址和适用的连接状态。
- [ ] 实时表中的连接数量与详情采用一致口径，支持已有进程归属和子进程聚合。
- [ ] 连接建立、关闭及进程退出后更新显示，不把上一生命周期的连接误归给复用 PID 的进程。
- [ ] 对 TCP 状态采用基准可识别的颜色或文字表达；不为 UDP 编造 TCP 状态。
- [ ] 权限不足、采集失败或暂不可用明确展示，并有可定位诊断；查询连接不阻塞界面。
- [ ] 验证展开、切换进程、动态连接和失败状态；连接归属地由 39 独立补齐。

## Comments

- 2026-10-17：作者候选 `c2f1c74e5459522705f48fd810e085a2d6edbbfb` 已贯通独立后台四表/同身份目标、共享计数与详情、IPC 实际字节预算和原生展开窗口；全目标 237 passed / 0 failed / 3 existing ignored，fmt/strict Clippy 通过。Spec 0 findings，Standards 唯一 P3 的两行注释修正 `934f8f1` 已窄复核 PASS；随后已合 docs-only integration `2d42ae9`，生产源码与 c2f 完全相同。只读本机 socket / 实际本地 pipe / 不可见私有桌面、原始两轴报告与 red/green 证据见 [13 实施记录](../evidence/13-process-connections.md)。真实服务/ETW与当前桌面端到端未运行，11 人工条件及本票剩余实际交付条件未完成；本票保持 in-progress，不提前勾选整体验收或解除 blocker。本轮合流收尾后暂停，不开启后续新票。

- 2026-10-23：用户再次要求继续，专属合并者已核对不可变源码、两轴报告 / closure、全目标原始日志及 9 个归档实物哈希，从 clean `2d42ae9` fast-forward 合入最终作者提交 `3897b0b`；合入后 fmt / diff check 通过，运行验证复用未变生产源码的 `c2f1c74`，没有重建或新实机操作。见 [13 合流复核](../evidence/13-merger-review.md)。代码合入不代表实际交付验收完成，本票仍为 in-progress，11 的人工条件、阻塞链接和本票未勾验收不变；上一条暂停为历史。

