# 10: UDP、IPv6 与网络归属

**What to build:** 进程监控覆盖 UDP 和 IPv6，并跟随用户的网络选择；TUN 等环境不会把同一传输重复累计。

**Blocked by:** [04：基础网速与 CPU 监控](04-basic-network-cpu.md)；[09：进程 TCP 流量贯通](09-process-tcp-monitoring.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [ ] 验证 TCP/UDP、IPv4/IPv6 的进程归属与上下行方向，不能仅根据协议存在就声称该组合已通过。
- [ ] 进程采集使用与基础监控一致的自动、指定及全部网络选择语义，选择变化能传递并生效。
- [ ] 按基准行为处理虚拟网卡和 TUN 重复流量，记录取舍依据；不能通过一律忽略虚拟网卡掩盖漏计。
- [ ] 网络切换、接口变化和计数器重置后重新建立必要状态，不重复累计旧快照。
- [ ] 不支持或暂不可用的采集组合在状态与日志中明确呈现，不显示为真实零流量。
- [ ] 保留覆盖双协议、双地址族及 TUN 重复计数的针对性验证；这些语义继续用于后续历史统计。

## Implementation evidence

2026-10-17：实现已进入独立分支 `codex/ticket10-network-protocols`，包含经典 ETW TCP/UDP × IPv4/IPv6 解码、按连接传递自动/指定/全部网络选择、有界连接快照和地址归属不明状态。TUN 不采用按名称一律屏蔽的策略；保留不同进程/协议/连接的 socket transport 计量，排除已知 Copy/Retransmit 等非计量事件。见 [实现与证据](../evidence/10-verification.md)及 [实测步骤](../../../docs/testing/process-network.md)。尚未执行本票真实 ETW 四组合及 TUN/网络切换验收，Progress 保持 in-progress。

