# 42: TCP 传统采集回退

**What to build:** ETW 无法提供有效采集时，通过传统 TCP 统计继续提供进程速率，用户可以看到当前采集方式及其覆盖范围。

**Blocked by:** [41：ETW 会话占用处理](41-etw-session-contention.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

TCP EStats 回退已接入 Rust 采集服务、进程聚合、快照与界面；差值、生命周期、归属与来源切换边界有回归。UDP 回退与完整切换策略已由 43 实现。

## 剩余工作

补齐当前构建的实际 EStats/ETW 不可用、受控 TCP、连接变化与失败状态验收，不能仅凭编译或私有数据测试闭票。

## 验收条件

- [ ] 在 Rust 服务内贯通传统 TCP 连接统计、进程聚合、快照和现有界面显示，不增加第三个常驻进程。
- [ ] ETW 不可用时进入明确回退状态，界面和诊断显示实际模式与局限，不能把尚未接入的 UDP 回退声称为支持。
- [ ] 差值、连接创建/关闭及进程生命周期正确处理，不重复累计旧连接数据。
- [ ] 遵循基准的网络选择和回环/代理流量语义；计数器不可读有明确状态。
- [ ] 与 ETW 的数据归属和历史累计衔接，切换时不把两种来源同时累加为同一流量。
- [ ] 用受控 TCP 收发验证回退数据、ETW 不可用、连接变更与失败状态；完整自动切换策略由 43 收尾。

## 证据

[TCP 回退合流](../evidence/42-34-49-combined-merger-review.md)、[UDP 与自动切换](43-udp-fallback-mode-switching.md)。
