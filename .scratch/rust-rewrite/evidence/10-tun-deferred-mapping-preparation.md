# 10：connection-ready / deferred mapping 屏障准备

2026-10-25。仅修改 `examples/tun_fixture.rs`，在 clean `6391a8022973eed047bbf869a247716a68bbc594` 的原作者树上先 ff-only 到 canonical `e3925f81fea1600b04e54e0a2cce33f5cafaa609`。没有修改 service、sampler 或原验收条件。10 AC3 继续未完成，不能用本工具或离线 JSON 测试证明真实 TUN 路径、outer socket 归属或同 service 区间重复计数。

继承的[原工具与双轴关闭链](10-tun-source-evidence-preparation.md)、[正式合流记录](10-tun-source-evidence-merger.md)和旧包 / 日志均保留。外部只读依据 `E:/RIIR/TrafficMonitor-rs-notes/ticket10-clash-verge-tun-provenance-plan.md` 的 SHA256 为 `783EACD34867C72340E6A19080CFAAC84E6830CE4DD3A93BBE10B38A5D085EC1`；该计划没有赋予本轮实际运行、读取 controller / token / config 或改变 TUN / 路由 / 规则的权限。

## 新入口和固定顺序

旧的无额外 mapping / 启动前预读 JSON 数组入口保留。新增显式入口：

```text
client <peer:port> <32hex-token> <automatic|all|luid:N> <service-pid> <new-output> --deferred-mapping <new-ready.json> <new-reply.json>
```

只在实际 selected ETW boundary ready 后连接显式数字 peer；取得同一 live socket 的 client PID、native birth、TCP 和完整 local / remote tuple，然后发布一个 create-new ready 文件。发布前要求 reply 路径尚不存在；ready 文件保留为本次回执，不覆盖旧文件。此阶段不发送 handshake / chunk / payload。

ready JSON 字段为 `run_token`、`client_pid`、`client_birth_filetime`、`protocol`、`local`、`remote`、`deadline_unix_ms`。deadline 是本次 mapping 最晚接收时间（Unix 毫秒），保留原 main 45 秒窗口中的 3 秒 Arm 回复及 6 秒 evidence tail 余量；它不重新开始或延长原 monotonic deadline。等待和读完回复后均检查原 monotonic cutoff，Arm 前再次检查剩余窗口。

只读取第一个出现的普通 reply 文件，读取实际最多 4097 字节，其中 1 字节用于探测超过 4KiB；超过 4096 或 JSON / scope 无效立即失败，不重试回复、不降级为仅 inner target。协调者应在独立临时文件写好并关闭完整 JSON 后，原子发布到尚不存在的 reply 路径，避免工具观察到部分写入。等待文件出现不是重跑连接或重发 workload。

回复只有三个顶层字段：

| 字段 | 必须满足 |
| --- | --- |
| `connection_ready` | 原样回显本次 ready 对象；token、PID、birth、protocol、双端 tuple 和 deadline 任一改变均拒绝 |
| `mapping_receipt_sha256` | 外部独立 provenance receipt 的 64 hex 引用 |
| `targets` | 1 至 3 个已独立证明的额外 `FixtureTarget`；各项自己的 `mapping_receipt_sha256` 必须等于顶层引用 |

额外 target 必须具有非零 PID / native birth、同地址族 TCP 的两个完整非 loopback unicast 端点；不允许把 inner 自身或已列的同身份 transport（包括反向端点顺序）再列一次。连同自动加入的原始 client target，仍最多 4 个。原 service Arm 接口继续逐项 native birth 检查，并检查同 owner lease / selection / 当前 ETW readiness；没有新 controller 能力、第二 collector 或宽泛 PID / 流量枚举。

SHA 校验仅检查引用格式及各 target 与回复引用一致；**没有读取或加密验证该 receipt，更没有自动证明其内容**。协议用于避免陈旧 / 错 fixture 的回复；提供者仍须独立证明每个 extra target 的实际 PID+birth、full tuple 以及本 run / 本 inner / 本 peer 的 lineage。不得把 controller UUID、路径、时间接近、相似计数或 `remoteDestination` 当成这项证明。

只有完整回复通过后才一次 Arm，随后原 handshake / 4096 upload / 2048 download workload 与内容校验不变。失败仍保留 `failed_operation=connection_ready_mapping`（或后续实际阶段）、`workload_started`、原始错误类别和释放结果，走原无条件 stop / release；不会发送 prelude、另开连接或调整 cap 求绿。`capture_verified` / `tun_verified` 始终为 false，service 的 1024 records / 48 buckets / 896KiB 上限不变。

## 未来一次运行的具体调用模板（本轮未执行）

以下 PowerShell 语句仅供之后冻结并获准的单次运行使用。`$authorizedPeer` 为已核准的用户自有非 loopback 数字 peer:port；`$freshRunToken` 为本次 32hex token；`$knownServicePid` 为固定产品的显式服务 PID；`$newReport` / `$newReady` / `$newReply` 为三个不同且未使用过的文件路径。先核对应 source / helper EXE/PDB 身份；当前 build 目录属于可变化的构建输出，未另复制大型冻结包。

```powershell
$ErrorActionPreference = 'Stop'
$fixture = 'E:/RIIR/TrafficMonitor-rs-notes/build-ticket10-tun-target/debug/examples/tun_fixture.exe'
& $fixture client $authorizedPeer $freshRunToken automatic $knownServicePid $newReport --deferred-mapping $newReady $newReply
```

延迟 mapping 必须配对显式 peer 入口：`peer <authorized-nonloopback-bind:port> <same-token> <new-peer-output> --deferred-client`。该标志仅将第一个 handshake byte 的等待放在 peer 自己原有的 45 秒 deadline 内，之后剩余 header / payload / receipt 继续使用原 3 秒读写上限；不发送 prelude、不续期。无该标志的旧 peer 仍按原 3 秒起始读取上限处理。两个 CLI 入口均未在本轮作为实际 TUN / 外部网络运行启动；之后独立复核的自有 loopback protocol test 范围见[peer wait 修复记录](10-tun-deferred-peer-wait-fix.md)。

mapping 协调器不属于本变更：它只能在另行获准范围内，用实际唯一 `metadata.type=Tun` 的 inner 行、现有 DIRECT 路径、native pinned core PID+birth / full outer tuple，以及同 controlled peer / socket / token 的端点回执，形成可审关联。若存在 NAT、目的重写或共享 multiplexed outer，须有独立、仅针对本 fixture 的实际解释；无法证明则不发布回复。

连接而不发 payload **可能不能触发 Mihomo sniff 之后的 dial / tracker / outer socket**。这时工具必然等到 cutoff 失败且不 Arm；本变更没有解决该环境限制，不准悄悄发送 Arm 前 prelude 或用 broad traffic 补证。controller GET `/connections` 可能瞬时返回全 active 集合，本轮未调用，也没有新增 token / config / API 自动查找；未来若未授权这种瞬时 metadata 读取，不能假装该 API 支持单 fixture 过滤。旧 policy 拒绝的 Cloudflare 下载未重试，也未换端点或工具绕过。

## 首轮离线验证与交接（be7d06e）

首轮目标目录独占使用 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket10-tun-target`，`CARGO_INCREMENTAL=0`、jobs2、locked / offline。该轮只执行 example 的纯内存 JSON / transfer protocol 测试、strict example Clippy、example build 和 fmt；没有 full suite、真实 socket（包括 loopback）、ETW session、服务安装 / 启停、UAC、鼠标、输入桌面或系统修改。以下原始材料保留，不将后续授权的自有 loopback 验证回填为首轮已执行。

- `ticket10-tun-barrier-red.log`：typed barrier 尚不存在时编译失败，保留原 RED。
- `ticket10-tun-barrier-green.log`：初始绑定验证 GREEN；没有把它冒称完整最终结果。
- `ticket10-tun-barrier-distinct-red.log`：把 inner 自身作为额外 mapping 的实际断言失败。
- `ticket10-tun-barrier-distinct-green.log`：拒绝重复 transport 后的 3 项纯测试通过。
- `ticket10-tun-barrier-clippy.log`：最初 strict 检查指出 unchecked Instant subtraction；后改用 checked subtraction，保留原失败日志。
- `ticket10-tun-barrier-final-tests.log`：**3 passed / 0 failed / 0 ignored**；覆盖 valid reply、逐字段 wrong-run / wrong-lifetime / wrong-tuple / deadline、receipt 引用不匹配、空 / 超额 targets、未知 birth、错误协议 / loopback / 缺引用、重复 transport、实际读取 4097 上界及原内存 chunk 内容校验。
- `ticket10-tun-barrier-final-clippy.log`、`ticket10-tun-barrier-final-build.log`、`ticket10-tun-barrier-final-fmt.log`：均 exit0。Clippy 范围为 `--example tun_fixture -- -D warnings`；不是 all-target 门禁。

确切 clean source commit、example blob / tree、原计划 / 日志 / 当前 EXE/PDB hashes 和未来 argv 模板由外部小型 `ticket10-tun-barrier-handoff.json` 记录；不向原冻结包写入或覆盖其身份。独立 Spec / Standards 审查及 canonical 合流由 root 协调。本准备没有形式关闭原票、增加新票或扩张真实验收范围。
