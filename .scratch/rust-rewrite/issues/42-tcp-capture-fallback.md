# 42: TCP 传统采集回退

**What to build:** ETW 无法提供有效采集时，通过传统 TCP 统计继续提供进程速率，用户可以看到当前采集方式及其覆盖范围。

**Blocked by:** [41：ETW 会话占用处理](41-etw-session-contention.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-24 按用户扩展的先行编码许可认领：41代码已通过独立Spec /Standards双审，并在35c8b68完成代码合流；精确bcb4cd1全目标321 passed /0 failed /7 existing ignored。仅推进42代码，正式闭票仍等待41及本票全部验收。41的受控外部会话共存、10实际TUN及原Blocked by均保留，31/48不变。源码/API事实以外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket42-tcp-fallback-source-map.md` 为准备依据；不将原版IPv4限制或忽略EStats返回值的行为当作正确性契约，不在本票提前宣称UDP回退或43的完整切换策略。

## 验收条件

- [ ] 在 Rust 服务内贯通传统 TCP 连接统计、进程聚合、快照和现有界面显示，不增加第三个常驻进程。
- [ ] ETW 不可用时进入明确回退状态，界面和诊断显示实际模式与局限，不能把尚未接入的 UDP 回退声称为支持。
- [ ] 差值、连接创建/关闭及进程生命周期正确处理，不重复累计旧连接数据。
- [ ] 遵循基准的网络选择和回环/代理流量语义；计数器不可读有明确状态。
- [ ] 与 ETW 的数据归属和历史累计衔接，切换时不把两种来源同时累加为同一流量。
- [ ] 用受控 TCP 收发验证回退数据、ETW 不可用、连接变更与失败状态；完整自动切换策略由 43 收尾。

## Comments

2026-10-24：固定2d的独立integration双轴PASS0、原nonce finding qualification及原日志均保留；组合e92经独立两轴PASS0、同源作者fmt/strict0与根唯一95 harness /415 passed /0 failed /7 ignored后ff-only合入。详见[42/34/49组合merger收据](../evidence/42-34-49-combined-merger-review.md)。本次仅代码合流；实际EStats/ETW、41共存及10 TUN未实测，原六AC/Blocked by/Progress不改，31/55不增。43仅依既有先行编码例外进入编码，不代表42正式闭票。

