# 43: UDP 回退与采集方式切换

**What to build:** 用户在 ETW 失效时继续获得传统路径可提供的 UDP 进程统计；ETW 恢复后自动停止多余回退采集，避免双算和额外负载。

**Blocked by:** [42：TCP 传统采集回退](42-tcp-capture-fallback.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

UDP4 raw adapter、TCP/UDP 区间合并、15 秒 ETW 静默回退及事件恢复切回均已合入；旧的“候选待合并”状态过期。来源边界、去重、资源退出和能力披露已有离线验证。

## 剩余工作

补齐真实 raw/ETW/服务下的回退、恢复、全部失败和负载验收。传统 UDP 的协议/地址族及广播组播接收限制仍按实际能力说明，不能声称全协议覆盖。

## 验收条件

- [ ] Rust 服务内接入基准的传统 UDP 采集与进程归属，使用现有快照、状态和界面，不复用 C++ 组件。
- [ ] 明确回退路径实际支持的协议/地址族与限制，所有采集均失败时报告不可用，不把失败展示成零。
- [ ] 依据基准的 ETW 静默检测语义进入传统采集，ETW 恢复后切回并停止不再需要的传统路径。
- [ ] 切换期间同一传输不在多条路径重复累计，重置必要的计数基线并记录模式变化。
- [ ] 应用退出、注销或释放采集请求后关闭对应采集资源；原始套接字或连接查询不遗留继续工作。
- [ ] 通过 ETW 主导、静默、回退、恢复与全部失败场景验证数据和状态，记录传统采集在 ETW 有效时已停用的证据。
- [ ] 以受控流量观察切换前后吞吐与采集负载，不直接照搬旧插件的性能宣传作为新实现结论。

## 证据

[已合入版本与双审收据](../evidence/20261025-tray-refresh-peer-merger.md)、[原始回退实现](../evidence/43-udp-fallback-author-offline.md)、[回退边界修复](../evidence/43-udp-fallback-review-fixes.md)。
