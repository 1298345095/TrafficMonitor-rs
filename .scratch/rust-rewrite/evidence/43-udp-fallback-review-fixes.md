# 43：双审反馈修复记录

2026-10-25。在 `b2c07543b6dbcaf5d01a759f1427a36d3c955383` 作者候选上修复两条 Spec P2；原候选、原 40 份日志及原 manifest 保留不变。原 Standards/Spec 报告分别为外部 `ticket43-standards-review.md`、`ticket43-spec-review.md`；本记录不替代修复后独立审查。

## 接收公平性和有界读取

Spec 引用 AC19「Rust 服务内接入基准的传统 UDP 采集与进程归属」及 AC20「明确回退路径实际支持的协议/地址族与限制」。原固定顺序共享 256 次 recv 预算会被第一个接口的持续非 UDP 流量耗尽，导致后续 ready socket 永远不读。

现在同一原生 worker 把物理读取预算按本次 ready socket 数均分；每个 socket 都有独立限额，总 recv 调用仍不超过 256，非 UDP 也计入开销。到达限额不能证明底层队列已清空，故报告 `UDP raw receive budget` 间断；沿原有 batch→worker→合并快照安全门令该区间速率/历史不可用，不将潜在遗漏包装为 Available 零。没有新增队列或调度框架。

确定性 fake-read fixture 为首 socket 排入 266 个忽略协议包，再排一个受支持 UDP；第二个 ready socket 有 UDP。RED 实际得到后者观察数 0，GREEN 得到后者观察且首队列仍有受支持 UDP，预算错误明确存在。未调用 Winsock/原始 socket/实际 owner table。

## 广播与组播接收能力

Spec 引用 AC20 的显式限制及「不把失败展示成零」。原 wildcard owner-module 绑定只能证明本地绑定端点，不能证明 Windows 把广播/组播逐包交给哪个接收者；本次没有猜测方向、组成员关系或 PID。

现有能力诊断的中文和英文明确写明：**广播（包括子网定向广播）及组播接收不支持**。这与 IPv6 raw 输入契约未证实的已知不支持项一样，是实际覆盖边界；已知不支持项本身不使受支持单播区间永久 Interrupted。回环、本地到本地的原有有意排除保留；受支持范围内归属歧义、解析/查询错误和预算损失仍使整个区间不可用。

fixture 使用唯一 wildcard 行及 `255.255.255.255`、`192.0.2.255`、`239.1.2.3` 目的地址，确认不触发猜测 PID 的 resolver，并要求 Available 能力说明同时披露不支持范围。RED 失败于缺少能力说明，GREEN 在最终 UDP 过滤中通过。这里只披露现有实现限制，未把原 43 或完整 Lite/UDP 功能承诺缩减为已验收的单播任务。

## 本轮实际执行

工作目录为 `C:/Users/ctrls/.codex/worktrees/ticket43-udp-fallback/TrafficMonitor-rs`；所有 cargo 命令使用 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-ticket34-target`、`CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`，不安装工具或依赖。

| 命令 | 结果及外部日志 |
|---|---|
| `cargo test --locked --offline busy_non_udp_socket --lib` | 1 red→1 green；`ticket43-udp-fallback-fix-fairness-{red,green}.log` |
| `cargo test --locked --offline inbound_group_and_broadcast --lib` | 1 red；`ticket43-udp-fallback-fix-group-coverage-red.log` |
| `cargo test --locked --offline udp_fallback --lib` | **13 passed / 0 failed / 0 ignored / 76 filtered**，含上述两条最终 fixture；`ticket43-udp-fallback-fix-targeted-green.log` |
| `cargo fmt --check` | exit 0；`ticket43-udp-fallback-fix-fmt02.log` |
| `cargo clippy --locked --offline --all-targets -- -D warnings` | exit 0；`ticket43-udp-fallback-fix-strict02.log`。strict01 的分号 lint 失败和 fmt01 通过日志均保留 |

13 个 UDP 过滤测试仅使用自有表字节、datagram 元数据、fake recv、channel/线程及注入空 topology/错误；不启动实际 raw/ETW collector、实际套接字、owner table 查询、SCM/UAC、当前桌面或外部网络测试。strict 只编译全部目标，不执行其测试。未重跑全套测试。最终 13-case 运行后仅补一个不改变行为的分号以满足 strict。

提交、逐文件/非 Markdown 合计 SHA-256、新增日志及两份原审查报告 SHA-256 见外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket43-udp-fallback-review-fix-manifest.json`；本轮在干净修复提交后合入 canonical `e3925f81fea1600b04e54e0a2cce33f5cafaa609` 的三文件 Markdown 更新，不合入其他组件。

43 原七条 AC、Blocked by 42、Status 与 Progress 全部保留。真实受控切换、吞吐/负载及 42/41/10 正式依赖仍未验收；本轮不据离线 fixture 宣称通过。
