# 10：deferred mapping peer 起始等待修复

2026-10-25。在原 clean 候选 `be7d06e8d21b6061a815f6e2feebfd9453ae29ce` 上修复独立 Spec 审查的一个 P2；原 Standards 为 PASS0。原报告 `E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-barrier-{spec,standards}-review.md`、旧 commit、所有首轮日志及 `ticket10-tun-barrier-handoff.json` 原样保留，新证据不覆盖它们。

## 原因和窄修复

原 client 可以等 deferred mapping 到原 45 秒 deadline 减 9 秒的 cutoff；peer 却立即按 3 秒读 handshake。即使 mapping 在公布 cutoff 前准备好，peer 也可能已经关闭。此前 3 个纯内存测试不覆盖这项 socket 时序。

新增配对入口 `peer <nonloopback-bind:port> <32hex-token> <new-output> --deferred-client`，只允许第一个 handshake byte 等到该 peer 原有 deadline；收到第一个 byte 后，剩余 47-byte header、payload 和 receipt 读写仍走原 3 秒 / 剩余 deadline 的较小值。旧 peer 入口不加标志时保持原 3 秒起始等待限制。没有提高 45 秒预算、续期、重试、Arm 前 prelude、自动 lookup 或 service API 变化。

实际 Windows 自有 loopback 测试还发现：nonblocking listener 接受的 socket 继承 nonblocking 状态，仅设置 read timeout 时四个 peer 都在约 10ms 返回 WouldBlock，无法兑现任何等待。现在只对本 fixture 接受的已拥有 socket 显式 `set_nonblocking(false)`，使原有按 timeout 的 protocol I/O 生效；没有更改 listener 的有界 accept loop 或提高各 transfer phase 上限。

## 未来具体配对调用（未实际执行）

在之后固定产品 / helper 身份、获准一次真实运行并填好显式参数后，先在用户自有 peer 的相应环境运行：

```powershell
$ErrorActionPreference = 'Stop'
& $peerFixture peer $authorizedBind $freshRunToken $newPeerReport --deferred-client
```

再在 client 环境运行：

```powershell
$ErrorActionPreference = 'Stop'
$fixture = 'E:/RIIR/TrafficMonitor-rs-notes/build-ticket10-tun-target/debug/examples/tun_fixture.exe'
& $fixture client $authorizedPeer $freshRunToken automatic $knownServicePid $newReport --deferred-mapping $newReady $newReply
```

`$peerFixture` 为同源 peer 工具的实际路径；`$authorizedBind` / `$authorizedPeer` 为已核准的非 loopback 显式数字 endpoint，`$freshRunToken` 相同且为本次新 token。四个 output / ready / reply 路径均为新文件。peer 自己的 45 秒预算从其启动开始，不因稍后 client 启动、ready 发布或 mapping 回复而重新计算；协调运行必须保留两个入口实际余量。参数和映射 provenance 的其余要求见[原准备记录](10-tun-deferred-mapping-preparation.md)。

若空连接不能触发 Mihomo sniff 后的 outer dial / tracker，仍等到 cutoff 失败且不 Arm；这个 peer 修复不解决也不掩盖该限制。receipt SHA 仍只是格式 / 引用绑定，不能把 controller UUID 或相似计数当成 PID / full outer tuple / 同 run lineage 证明。

## 实际验证范围

root 本次明确允许一个普通、隔离且仅本测试拥有的 loopback protocol test，修正了先前“包括 loopback 不运行”的简写范围。唯一新增测试通过实际 peer 函数及 4 个本进程自有 `127.0.0.1:0` listener / client pairs 验证协议；监听只接受各自一条 socket，测试结束即丢弃 socket 和 join 完成的线程。没有外部 / TUN 网络、服务 / ETW / controller、用户流量、系统代理 / route / config / token、UAC 或 UI 操作。

- `ticket10-tun-barrier-peer-wait-red.log`：实际等待 3.3 秒才发送 handshake / fixture；原 peer 返回 WouldBlock，断言失败，1 failed / 3 filtered out，约 3.30 秒。
- `ticket10-tun-barrier-peer-wait-green.log`：只加首 byte deadline 等待后仍失败，保留原失败记录。
- `ticket10-tun-barrier-peer-wait-native-red.log`：各 peer 实际约 10ms 即 WouldBlock，证明 accepted socket 的 nonblocking 状态阻止等待；没有把它误记为真实 3 秒 timeout。
- `ticket10-tun-barrier-peer-wait-native-green.log`：接受 socket 恢复 blocking 后通过。ordinary 与 partial-handshake peer 分别约 3.025 / 3.023 秒 TimedOut，150ms 原 deadline 的 deferred peer 约 151.6ms TimedOut；延迟 client 到 3.302 秒后，deferred peer 正常校验 4096 upload / 2048 download 的原协议及 receipt，1 passed / 3 filtered out。日志仅包含本测试自己的端点 / PID / native birth 与固定 token。

`ticket10-tun-barrier-peer-wait-final-tests.log` 先通过 4 项；随后 `peer-wait-final-clippy.log` 指出 listener 参数无需按值传递，改为在原 owned listener 的作用域内借用，保留该检查失败。最终 source 另以 `ticket10-tun-barrier-peer-wait-fixed-{tests,clippy,build,fmt}.log` 留下 4 passed / 0 failed / 0 ignored、strict example Clippy、example build 和 fmt 结果；target 仍是原 E 盘专用目录，jobs2 / incremental0 / locked / offline，不运行 full suite。当前 helper EXE/PDB 只在 mutable build output 中按 hash 关联，不复制大型冻结包或声称独立 embedded BuildID。

新 clean source、两个原审报告 / 全部新日志 hash、EXE/PDB 身份、未来 peer / client argv 和验收限制由新的外部 `ticket10-tun-barrier-peer-wait-handoff.json` 固定；root 再安排原两轴独立 closure。10 AC3 仍 open，本测试不是实际 TUN 路径、source / service bucket 同传输归属或重复计数证据；没有正式 resolve、canonical merge 或其他组件变更。
