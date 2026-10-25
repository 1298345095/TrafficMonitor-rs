# 43：UDP 回退作者离线候选记录

2026-10-25。作者代码候选，未完成独立双审或正式验收。代码起点为 `6ce43205d02db884c7d912e4fc357fccf2dd25c4`；原有私有接缝提交 `1c0f872d9f3f21517eabf0e77fe4a5e5e5f0d826` 和未提交的 native adapter 均保留并继续完成。候选提交身份、逐文件 SHA-256、命令日志 SHA-256 见外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket43-udp-fallback-candidate-manifest.json`。

## 本次代码

- 服务仍只有一个发布协调器。ETW 不可用或连续 15 秒没有保留网络事件时自动进入传统 TCP EStats + UDP IPv4 raw；没有新增用户强制采集方式开关。网络静默原因与 14 的真实消费者 private-heartbeat 健康判据分别记录。
- 回归 ETW 要求现消费者真实健康，并且出现回退后新增的保留网络事件。仅心跳恢复或持续正常空闲不能反复来回切换。关闭并 join 原始接收 worker、释放 socket/队列和 TCP 基线之后，保留原 ETW 消费者，只更新逻辑 epoch/cutoff，再发布新基线。
- UDP 使用 `AF_INET/SOCK_RAW/IPPROTO_IP`、明确本地地址 bind、每接口一个 `SIO_RCVALL_ON` socket。有界非阻塞 `WSAPoll/recv`；一个域失败即放弃本次全部 raw 资源，不用单 socket 成功声称完整接口覆盖。初始化/读取失败复用独立的 1–60 秒退避。
- UDP worker 为每批观察保留前后 owner-module 表，比较完整本地地址、通配绑定、端口、PID、进程出生身份及 bind generation；唯一且稳定才推断归属。排除回环、本地到本地、转发/不属于本接口的观察；不做端口优先猜测或相近时间包去重。生命周期推断不是 Windows 提供的逐包归属证明，短命端点仍可能漏记。
- IPv4 `total_len` 包含 IP/UDP 头。IPv6 raw 的输入契约未被证实，明确为不支持；这项已知范围限制本身不持续制造 Interrupted。IPv4 解析、归属、队列、查询等受支持范围的未知/错误使整个合并区间不可用于速率/历史；TCP 与 UDP 同时失败为 Failed。现有中文/英文状态界面同时展示两种单位、范围、原生错误及回退原因。
- TCP 与 UDP 使用同一 sampler/epoch/sequence/单调区间；UDP 明确的接口 hint 保留到下游网络选择。服务每次只查询一份 topology，同时用于 raw 观察域和发布选择；观察域变化释放原 worker 并重建基线。隧道内外层 provenance/去重未获验收。

## 实际验证及界限

未启动实际 raw collector、实际 ETW consumer/logger、真实 SCM/UAC 操作、网络负载、当前桌面测试或实际吞吐/负载验收。没有运行 `process_connections_native` 等实机测试。

执行过的 `process_monitor --lib` 过滤包含既有 controller 测试：它们创建**自有命名管道、临时历史/导入文件、线程和本进程验证句柄**，服务/授权操作使用注入 closure。不能把整个过滤称为“纯内存”或“没有任何 native 调用”。其中 ETW/UDP/TCP native 边界测试是自有 EVENT_RECORD/表字节缓冲的 TDH/解码或 fake API 测试，不创建实际采集 session、socket 或 owner-table collector。raw worker 测试用私有 channel 输入和 Drop 标记，不开启原始套接字。

集成 `network_protocols` 也包含自有命名管道客户端/服务端和合成 topology；`process_history` 使用临时文件/历史 worker；`localization` 使用临时配置；`process_monitor` 使用自有 ETW schema 缓冲；`process_details` 使用快照 fixture。它们不证明当前机器的真实网络、TUN、收发方向或负载表现。

共享目标仅为 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket34-target`。恢复初期命令未加 locked/offline/jobs 参数；后期明确使用 `CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`、`--locked --offline`。没有安装依赖或改动 Cargo.lock。

| 命令（工作目录均为 ticket43 worktree） | 结果/日志前缀 `E:/RIIR/TrafficMonitor-rs-notes/` |
|---|---|
| `cargo test udp_fallback --lib` | 9 passed；`ticket43-udp-fallback-resume-native-check-01.log` |
| `cargo test healthy_idle_etw --lib` | slice10 red 编译失败；`…resume-slice10-red.log` |
| `cargo test udp_and_tcp_share --lib` | slice11 red 编译失败；`…resume-slice11-red.log` |
| `cargo test process_monitor --lib` | 初次集成 green 68 passed；`…resume-slices10-11-green01.log`；worker-window green 同过滤 68 passed |
| `cargo test queued_ownership_result --lib` | slice12 red→green；对应 `…resume-slice12-{red,green}.log` |
| `cargo test --locked --offline udp_and_tcp_share --lib` | slice13 丢失 interface hint 的断言 red→green；对应 slice13 日志 |
| `cargo test --locked --offline empty_ipv4_scope --lib` | slice14 topology seam red→green；slice15 retry red；对应 slice14/15 日志 |
| `cargo test --locked --offline process_monitor --lib` | 70 passed / 0 failed / 0 ignored，17 filtered；`…resume-final-process-monitor02.log`，包含 slice15 green |
| `cargo test --locked --offline --test process_monitor --test process_history --test process_details --test network_protocols --test localization` | 5 harnesses：2+7+3+14+9 = 35 passed / 0 failed；`…resume-offline-integration01.log` |
| `cargo fmt --check` | exit 0；`…resume-final-fmt.log` |
| `cargo clippy --locked --offline --all-targets -- -D warnings` | exit 0；`…resume-final-strict06.log`。早期 strict01/04/05 的失败和 strict02/03 的通过均保留 |

未重复运行作者全套测试；最终 70-case 运行之后仅缩短一个测试断言的写法以满足 100 行 lint，运行时代码未变化；最终 strict/fmt 对最后源码完成检查。既有 slice01–08 red/green、worker supplement 和原 native-adapter 失败日志保留在外部 `ticket43-udp-fallback/` 目录。

## 未完成

43 的原 `Blocked by: 42`、七条 AC 和 Progress in-progress 保留；正式 42、41 共存及 10 实际 TUN 依赖未关闭。本记录不替代独立 Standards/Spec 双审、根合并验证、受控 ETW→静默→回退→恢复→全部失败的真实采集证据或吞吐/负载观察，不将这些 AC 标记通过，不修改其他票的验收结论。
