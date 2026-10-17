# 09: 进程 TCP 流量贯通

**What to build:** 用户启用进程监控后，从普通权限界面看到 Rust 服务采集的真实 TCP 进程速率；停止后相应采集结束。

**Blocked by:** [08：可选采集服务安装与启停](08-optional-collection-service.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-17 已在独立分支 `codex/resume09-tcp` 实施服务 ETW、快照 IPC 与普通权限原生界面路径。离线测量、原生 TDH schema、真实本地管道及界面 worker 检查见 [09 verification](../evidence/09-verification.md)。真实 LocalSystem/受控 TCP 验收等待统一候选包和管理员流程；未通过前保持 in-progress。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [x] 贯通应用请求、Rust 服务采集、数据快照传输和界面显示，至少验证一个受控进程的 TCP 上下行流量。
- [x] 快照包含进程身份、统计时间和数据可用状态，速率依据实际字节与时间差计算。
- [x] 采集在服务侧执行，界面不加载 C++ 插件、不保留旧 DLL ABI，不等待采集或 IPC 才响应输入。
- [x] 启用失败显示具体采集状态和错误；当前阶段尚未覆盖的协议不能被标为已经支持。
- [x] 停止请求和桌面断连能够释放本次采集，服务不持续记录用户历史；自动恢复及登录行为由后续专票扩展。
- [x] 关键请求、会话建立/结束与错误带可关联诊断信息；服务异常不让桌面进程退出。
- [x] 通过受控 TCP 收发验证进程归属、方向和速率计算，并记录统计口径与验证结果。

## Comments

- 2026-10-17：独立审查指出 ETW 丢失生命周期事件后可能沿用旧 PID 身份；已以原生 TDH + 模拟 Windows 身份查询重现旧身份断言失败并修复，两类丢失计数的恢复回归均通过。合入 21/27 后 100 测试、fmt、严格 Clippy 通过；清洁源码 `8ce25a1` 的静态 CRT ZIP、匹配 PDB、12 文件清单和独立复核证据见 [09 verification](../evidence/09-verification.md)。已冻结独立 TCP 验收工具；本代理仍未启动 ETW、执行 UAC 或安装服务，真实服务验收前不关闭本票。

- 2026-10-17：复用 08 已验证的连接身份与 lease 路径；采用独立 ETW system logger，不接管其他程序的 kernel logger。TCP IPv4/IPv6 Send/Recv 通过 TDH 读取 payload PID/size；UDP 明确未支持，真实 IPv6 尚未验收。服务只保留当前区间，界面 worker 处理 IPC。已准备 `examples/tcp_acceptance.rs` 与[真实验收步骤](../../../docs/testing/process-tcp.md)；实现代理没有触发 UAC、安装服务或启动 ETW。快照字段与离线边界通过不等于完整真实服务验收完成。


## 最终实际验收（2026-10-17）

独立验收复核已通过，Progress 置为 resolved；此前“尚未执行 / pending”均为保留的准备阶段记录。见 [真实服务与 TCP 证据](../evidence/09-21-real-verification.md)和[集成审查](../evidence/09-merger-review.md)。复核实际报告全部 13 个连续快照中的 10 条端点速率，byte×1e9/interval_ns 一致；两个不同 PID / 创建时间的上传下载分别为 4 MiB / 2 MiB，方向和 ETW 计数相等。普通权限 GUI 另有实际进程速率、基础内存及停止后空闲证据。运行、构建、会话与日志关联通过。IPv6、UDP、自动恢复及登录生命周期分别由后续票验收，未扩大本次结论。
