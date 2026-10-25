# 10：本地 Linux peer 互通准备

2026-10-25。原 clean 作者树 `baeaa5cca2c0064926543e2ba33d95913a94d3ce` 先 ff-only 继承 canonical `ab9f30bedcfa3e2db7b9b0279f6b3dede49d12ef`，再实施本小范围源码准备。旧 source / manifests / reviews / logs 保留。原 10 AC3 继续 open，没有正式 resolve 或更改其验收范围。

依据是外部只读 [Linux peer 计划](E:/RIIR/TrafficMonitor-rs-notes/ticket10-unraid-python-peer-plan-20261025.md)（SHA256 `024E4D16D2EAFF72A6601C3836C7073373B887982679C9418DCA59E60FBFDEFC`）与 [root 的只读 SSH availability](E:/RIIR/TrafficMonitor-rs-notes/ticket10-unraid-availability-20261025.md)。本轮没有 SSH、远端 upload / listener / 文件写入 / transfer、Linux 实机测试、本机 Clash / token / config / route / TUN / service / ETW / UI 操作；远端权限仍严格仅只读。`192.168.1.45` 可达的既有观察不证明 TUN 路径。

## 具体变化

- 只扩展 helper 的 external `PeerReceipt`：`platform=windows|linux`，缺省为旧 Windows；Windows 要求真实非零 native FILETIME，Linux 要求 null / omitted Windows birth 及非零 peer-local PID。未知 / 矛盾组合拒绝；Linux PID 从不加入 Windows capture targets。新 Windows receipt 的 birth 仍为 numeric，旧 client 可读；honest Linux receipt 必须使用新 client。
- `tools/tun_peer.py` 使用 Python 3.11 标准库，仅一个显式非 loopback IPv4 bind / 非特权 port / accepted socket / 45 秒原 deadline。Linux-only CLI 在任何 bind 前拒绝 non-Linux；真实 PID 只取当前 Linux 进程。`--deferred-client` 仅延长首 byte 等待到剩余原预算，之后所有 protocol 操作保留 3 秒 / 剩余预算较小值。stdout ready / accepted 显式未验证 token/content，final 才是同 socket 的 token/content transport witness；所有 acceptance flags 仍 false。没有远端执行 / 文件写入能力。
- `docs/testing/tun-linux-peer.md` 记录匹配新 client 的调用模板、权限、bounds、外部 peer 身份及仍需独立证明的 Windows inner / core native birth / full outer tuple；没有 controller 或 route helper。

新 AGENTS crate-first 规则已读取：现有 Rust Serde / serde_json 与 Python socket / struct / time / json 覆盖实际能力；fixed legacy framing 与 fixture policy 保持为薄的本域代码，不加依赖、通用协议框架或平台抽象。Windows CLI 参数、mapping barrier、one Arm、4 targets、4KiB 实际读取上限、source record / bucket caps、native client/core/FixtureTarget birth fences 均不变。

## 针对性 RED → GREEN 与精确范围

1. `ticket10-linux-peer-receipt-red.log`：旧 schema 对 Linux `birth_filetime=null` 真实 deserialize 失败（expected u64），1 failed；`receipt-green.log` 新 schema / identity 检查后对应 1 passed。
2. `ticket10-linux-peer-python-red.log`：receiver module 尚不存在，unittest import 失败；`python-green.log` 首轮 5 个纯 fixture tests 通过。后补 bounded send / synthetic CLI event 语义，`python-verified.log` 7 passed。上述早期 Python 记录使用已安装的本机 CPython 3.13.8，不冒称 3.11 或 Linux。
3. 最终另选已安装的本机 **CPython 3.11.15 Windows**（没有安装 runtime/package），`python311-version.log` 确认版本；`python311-tests.log` **7 passed / 0 failed**。测试全部为内存 transcript / fake socket / controlled clock / synthetic Linux identity 73 fixtures，不能当作 live Linux PID、远端 socket 或 TUN 实证。唯一模拟 Linux main 的测试同时 mock OS、PID、socket，所有输出都是明确夹具；non-Linux 拒绝测试证明实际 socket factory 不被调用。
4. `ticket10-linux-peer-verified-tests.log`：Rust example **7 passed / 0 failed / 0 ignored**。新增 legacy / new Windows / honest Linux 与矛盾身份、固定 binary transcript / worked samples 验证；另保留原内存 tests 及已授权的 Windows 自有 4 个 loopback pairs / 约 3.31 秒 protocol regression。后者是 Windows peer 路径，没有把 live Windows PID 标为 Linux；没有新增 Python 真实 socket 或任何 Linux / TUN test。
5. `ticket10-linux-peer-clippy.log`、`build.log`、`fmt.log`：strict `--example tun_fixture -- -D warnings`、离线 example build、fmt check 均 exit0。target 独占原 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket10-tun-target`，jobs2 / incremental0 / locked offline；没有 full suite、缓存复制或大型 frozen package。

`tests/fixtures/tun-protocol-vectors.json` 在 Python receiver 实现之前冻结 reviewed `baeaa5c` protocol 的完整 upload / download chunk transcript；测试运行不从被测实现生成 expected bytes。独立手算 samples 固定 ASCII token、LE framing、U/D XOR 与 offset 248–257 的 modulo-251 wrap。Rust 原固定 serializer 与新 Python receiver 分别匹配它；这证明本地 wire 兼容，不证明真实 Linux socket或 TUN 层身份。

最终外部小型 handoff 将固定 clean source / 合入最新 canonical 的身份、各 changed blob、plan / availability / 所有新日志 / 当前 mutable EXE/PDB / Python source hash 及未来 argv。root 安排独立 Spec / Standards 两轴审查；实际物理运行仍须单独协调，本文不授权执行。空连接可能因 Mihomo sniff 不产生 outer mapping；LAN route 也可能绕过 TUN，任何关键 provenance 缺失都继续无法证明，不能通过 prelude / route 更改 / broad metadata / 自动 retry 求通过。
