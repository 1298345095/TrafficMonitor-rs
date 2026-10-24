# 13: 进程连接详情

**What to build:** 用户展开进程后查看子进程路径与连接详情，了解连接数量、协议、端点和状态；无法读取的内容有明确反馈。

**Blocked by:** [11：实时进程详情表](11-realtime-process-details.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-23 11已完成；本票已合入的四表 / worker / 一致计数 / 实际IPC / 私有生产UI证据覆盖原六AC，两轴及P3 closure / 实物身份已复核。独立原AC审计无缺项，依序resolved；Status标签和Blocked by链接保留。未执行的current GUI真实ETW范围如实保留，不添加原票没有的闭票门槛。

## 验收条件

- [x] 展开行显示对应子进程的 PID、可获得路径及连接表，包含协议、本地地址、远程地址和适用的连接状态。
- [x] 实时表中的连接数量与详情采用一致口径，支持已有进程归属和子进程聚合。
- [x] 连接建立、关闭及进程退出后更新显示，不把上一生命周期的连接误归给复用 PID 的进程。
- [x] 对 TCP 状态采用基准可识别的颜色或文字表达；不为 UDP 编造 TCP 状态。
- [x] 权限不足、采集失败或暂不可用明确展示，并有可定位诊断；查询连接不阻塞界面。
- [x] 验证展开、切换进程、动态连接和失败状态；连接归属地由 39 独立补齐。

## Comments

- 2026-10-17：作者候选 `c2f1c74e5459522705f48fd810e085a2d6edbbfb` 已贯通独立后台四表/同身份目标、共享计数与详情、IPC 实际字节预算和原生展开窗口；全目标 237 passed / 0 failed / 3 existing ignored，fmt/strict Clippy 通过。Spec 0 findings，Standards 唯一 P3 的两行注释修正 `934f8f1` 已窄复核 PASS；随后已合 docs-only integration `2d42ae9`，生产源码与 c2f 完全相同。只读本机 socket / 实际本地 pipe / 不可见私有桌面、原始两轴报告与 red/green 证据见 [13 实施记录](../evidence/13-process-connections.md)。真实服务/ETW与当前桌面端到端未运行，11 人工条件及本票剩余实际交付条件未完成；本票保持 in-progress，不提前勾选整体验收或解除 blocker。本轮合流收尾后暂停，不开启后续新票。

- 2026-10-23：用户再次要求继续，专属合并者已核对不可变源码、两轴报告 / closure、全目标原始日志及 9 个归档实物哈希，从 clean `2d42ae9` fast-forward 合入最终作者提交 `3897b0b`；合入后 fmt / diff check 通过，运行验证复用未变生产源码的 `c2f1c74`，没有重建或新实机操作。见 [13 合流复核](../evidence/13-merger-review.md)。代码合入不代表实际交付验收完成，本票仍为 in-progress，11 的人工条件、阻塞链接和本票未勾验收不变；上一条暂停为历史。

## Answer

2026-10-23在11完成后resolved。[独立闭票审计](../evidence/11-13-37-closure-audit.md)按原六AC逐条核对[13实施记录](../evidence/13-process-connections.md)：

1. 生产成员子表显示完整身份PID、可读 / 不可用路径及协议 / 本地 / 远端 / 状态。
2. 同一完整行集派生成员与组计数，静默零连接与不完整 / 不可用分开；不是用ETW字节流推计数。
3. 实际loopback四表、关闭后移除和worker quiet刷新，加PID birth / 退出 / 复用测试覆盖动态生命周期。
4. TCP采用完整基准文字，IPv6 scope保留，UDP为非TCP状态 / 无远端标记。
5. 后台四表查询、明确权限 / 失败 / 过期 / 断连诊断及实际有界pipe预算 / release回归覆盖非阻塞和失败反馈。
6. 私有生产窗口验证展开、成员切换、TCP/UDP、关闭、失败和最小布局；39负责归属地，未把它提前算成本票输出。

代码 `3897b0b` 已合，两轴 / 唯一P3关闭与9个实物身份、237/0/3冻结门禁见[合流复核](../evidence/13-merger-review.md)。先前11人工held已解除；当前桌面真实服务/ETW未执行的范围保留，但原票没有额外规定以它替代已满足的测试接缝。不改Blocked by，不把本票完成扩展到03、23或48。

