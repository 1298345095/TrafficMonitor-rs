# 04 基础网速与 CPU：实现与验证记录

2026-10-15，在当前 Windows 11 / Intel Core i9-13900H（20 个逻辑处理器）环境验证。实现分支为 `codex/ticket-04-metrics`，从集成提交 `0cbd3c0` 创建，随后合并任务 06 日志和任务 47 版本/帮助。任务 04 的六项验收现已通过；早期受控网卡传输证据缺口及其后限定 LAN 验证、独立复核过程保留如下。

## 实际行为

- `BaseMonitor` 提供包含网络、CPU、内存、连接目录、请求选择、生效连接和实际采样间隔的统一快照。`NetworkSelection` 的自动 / 指定 / 全部语义可由后续历史与进程监控复用。
- `SystemCounters` 用 `GetIfTable2` 读取真实 64 位收发字节计数器，用 `GetSystemTimes` 读取 CPU 时间，沿用 `GlobalMemoryStatusEx` 内存数据。普通权限，不依赖采集服务。Win32 表由局部 RAII 所有者调用 `FreeMibTable` 释放。
- 自动模式优先使用通往 `8.8.8.8` 的 IPv4 最佳路由查询；只查询本地路由表，不向该地址发包。该路由不可用时按 LUID 排序选择已连接的非回环接口。指定模式使用当前系统会话的接口 LUID；持久化设置属于任务 05。
- 全部模式累加已连接的非回环接口，排除 NDIS `FilterInterface` 行，避免把每一层过滤驱动重复当作连接。真实虚拟网卡仍可选择、也计入全部模式；虚拟与物理接口观察同一传输时不能把总和当作唯一应用负载字节数。
- 目标采样周期 1 秒，UI 同时显示本次实际间隔；速率为计数差 / 单调时间差，以 KiB/s 显示（1 KiB = 1024 字节）。CPU 的 kernel 时间包含 idle，使用 `(kernel差 + user差 - idle差) / (kernel差 + user差)`。
- 初次、选择变化、连接集合变化、重连、计数器回退、非正时间差、超过 5 秒的采样间隔，以及 suspend/resume 消息都会重建基线。失败是不可用，真实零流量是有效零值；不会把中断补成零或计算跨中断峰值。
- 独立采样线程只在发布最新快照时持有单槽锁；UI 用 `try_lock` 读取，不等待 Windows 采集。超过 5 秒没有新快照会明确显示采样中断。
- 原生组合框提供三种选择；生效连接可在只读文本框内横向查看。默认日志仅记录选择、生效连接、可用状态转换、关键错误和电源重建基线；Windows 错误码保留在结构化字段中。
- `GetSystemTimes` 在多个处理器组上不能代表整机，因此运行时遇到多个组时明确显示“当前不支持多处理器组的整机 CPU 统计”，不把单组值冒充整机使用率。多组机器不是本次实机验证环境。

## 公共边界验证

实现合并后的独立验证见 [04 集成验证](04-integrated.md)。该次集成仍保留受控真实网卡传输缺口，随后追加限定 LAN 证据并完成下方最终验收复核。

最终检查在合并集成分支 `ce4cc57`（含任务 47 的 `ureq 3.1.3` 代理修复）后完成：`cargo fmt --check`、`cargo check --locked`、`cargo test --locked`（22 项通过）、`cargo clippy --locked --all-targets -- -D warnings` 和 `cargo build --locked` 全部通过。未清除继承代理环境来取得测试通过。原生 `smoke-metrics.ps1`、`smoke-desktop.ps1` 与 `smoke-updates.ps1` 全部通过；后者复核合并后的帮助窗口键盘消息分派。

随后合并 `a8f90ba` 的任务 02，组合实现提交为 `a668de2`。保留任务栏从同一基础快照更新内存，网络与 CPU 控件仍在桌面窗口。组合检查的 `cargo fmt --check`、`cargo check --locked`、全部 27 项测试、strict clippy 和 build 通过，见 [测试输出](04-combined-tests.log)。原生 metrics、desktop、taskbar 三个脚本顺序通过；[任务栏报告](04-taskbar-combined.json) 显示桌面/任务栏内存同步从 62% 变成 63%，退出后任务按钮区域从缩短后的 right=2069 恢复原始 right=2193，子窗口移除；[第二实例报告](04-taskbar-combined.occupied.json) 验证已有预留时不重复占用。所有自有进程正常退出，随后进程检查没有遗留 `TrafficMonitor-rs`。

首次组合测试暴露继承的代理测试夹具问题：[原始失败](04-combined-tests-original-failure.log) 中 `tests/update_proxy.rs:39` 返回 Windows 10035 / WouldBlock。监听 socket 是 nonblocking，Windows 接受的 socket 继承该模式；仅设置 read timeout 并不会切换成 blocking。经父代理授权，在唯一 accept 分支增加 `set_nonblocking(false)`，保留原有两秒读取超时。针对性 `cargo test --locked --test update_proxy` 三项一次通过，随后全套通过；没有修改生产代理策略。

最终保存的指标和任务栏报告对应二进制 SHA-256 `D294B3AD7B16B2D6E199CEBDD841E89EC05D0424942E88FFEE54A62557C91F51`，UTC 09:11，实测构建来自上述组合提交。增量构建继承的嵌入版本字符串仍为 `052b13f`；因此用二进制哈希和此处的构建记录关联证据，不把旧字符串当作本次源码提交。

`tests/network_cpu.rs` 沿已认可的基础监控边界验证，未断言私有方法或内部调用次数：

1. 两秒内接收 8192 字节、发送 2048 字节，期望 4096 B/s 和 1024 B/s；CPU 总增量 400、idle 增量 300，期望 25%。初始版本先因公共接口缺失而失败，再实现通过。
2. 计数器回退、长间隔、断开重连、指定连接切换、缺失连接、有效零值。先因选择接口缺失失败，再实现通过。
3. 全部连接的独立算例：两接口分别接收 1000、2000 字节，发送 500、1000 字节，期望 3000/1500 B/s；回环不计入，集合变化重新采样。
4. API 失败、相同时间戳、自动连接身份变化和显式 reset 均不复用旧基线。
5. 直接使用真实 Windows 采集源，获得接口目录、有效网络速率和 0–100% CPU；首次接入前因采集源缺失失败，再实现通过。

`scripts/smoke-metrics.ps1` 只操作它自己启动的进程和窗口。它检查非提权令牌，读取真实控件，选择自动 / 全部 / 现存断开接口 / 回环，发送原生组合框选择通知，观察不可用、采样中、有效零和有效速率；给自己的窗口发送 resume 通知后，观察采样中再恢复。窗口消息有 2 秒响应上限。脚本正常退出应用，检查同一运行中的结构化选择/不可用/恢复事件，并限制默认采样事件数量。新增日志断言先因缺少 `network_selection` 事件失败，接入 06 后通过。

保存的 [原生 UI 报告](04-metrics-smoke.json) 包含 PID、二进制 SHA-256、每个阶段的控件读数、运行日志和 UTC 时间。[窗口图](04-metrics-desktop.png) 来自对自有窗口的 `PrintWindow`，已检查指标、连接选择、日志设置和构建信息未重叠。这是原生控件命令派发测试，不声称人工物理点击测试。

## 受控传输、空闲与恢复的证据边界

`examples/local_transfer_probe.rs` 在 `127.0.0.1` 随机端口启动并连接自有 TCP 端点，发送固定生成的 4,194,304 字节，接收端核实完全收到，然后重建基础监控基线并继续获得真实样本。记录见 [本地传输输出](04-local-transfer.txt)。未上传任何用户文件。

Windows 返回的 loopback 接口字节计数在此实验前后保持 0；物理 WLAN 同时存在背景流量。因此本地端点成功传输、空闲回环的有效零值、真实 WLAN 的非零读数、reset 后恢复分别有证据，但不能把这些合并声称为“已测得受控物理网卡负载”。

准备的一次 1 MiB Cloudflare 下载先被自动审批拒绝。用户随后明确批准一次 1 MiB 测试下载；重试该批准动作时，自动审批仍在执行前返回 `blocked by policy`，没有提供更具体原因。没有通过其他路径重试；该下载没有执行，文件、探针日志和下载证据文件均未产生。任务最后一项验收保持未勾选。

实际机器休眠、物理断网/网卡启停没有执行。本票通过公共计数器边界与自有窗口的电源通知验证基线恢复逻辑；完整物理场景保留给任务 22 专项恢复检查，不把模拟通知写成真实休眠证明。

### 后续：一次限定局域网验证

2026-10-15 09:23:50 UTC，经父代理明确授权更小范围的局域网诊断，只向已只读核实的默认网关 `192.168.1.1` 执行一次 4 个 IPv4 echo，payload 每个 1024 字节、超时 1000 ms、TTL 1、DF。执行前再次核实路由是 WLAN / ifIndex 22、普通权限；此前只读检查确认 Intel AX211 硬件接口、地址 `192.168.1.36/24`、MTU 1500。没有其他目标、追加批次或外部下载。

新增单次诊断示例 `examples/gateway_probe.rs`，固定上述目标与包数；指定 WLAN LUID `19985273102270464`，每次记录原始收发计数、单调时间、有效选择、速率和 CPU。先观察三秒背景，执行这一批 ping 并持续采样，随后观察三秒背景，reset 后观察两个有效区间。fmt/check/strict clippy 通过；普通 debug 链接因 `LNK1318 FILE_SYSTEM` 无法创建该示例 PDB，改用仅对此示例的 `cargo rustc --locked --example gateway_probe -- -C debuginfo=0` 构建成功，没有改产品构建配置。二进制 SHA-256 为 `C7CA909EE36EFDDC8FFA572F15B24E2938EBCCBAADB44C2D2DA373FD868A77CD`。

[ping 输出](04-gateway-ping.txt) 显示发送 4、收到 4、丢失 0，每次 1024 字节、RTT 1 ms。[逐样本记录](04-gateway-probe.txt) 中 echo 窗口约 4.034 秒，真实 WLAN 接收计数增加 1,455,397 字节、发送增加 851,677 字节；独立算例为 echo payload 每方向 4096 字节，含 IPv4 和 ICMP 头每方向 4208 字节（链路层、ARP、重传及其他流量另计）。之前三个背景区间下行约 66–284 kB/s、上行约 25–770 kB/s，明显超过本次小包负载；不能从总计数精确分离这四包贡献，也不能把总增量说成测试数据量。未停用用户网络或其他应用以制造空闲。

reset 样本明确为 Sampling，随后两个约 1.002 秒区间恢复 Available，CPU 也恢复有效。自有 probe 与 ping 均正常退出，没有重跑。此证据证明限定的局域网传输成功，并给出同步的物理接口观察值及预期口径；暂不改变任务状态，留待按最后一项验收的实际措辞审查，而非宣称净流量精确归因。

这里的背景阶段仅表示 probe 没有发送测试流量，不是物理网络静默。空闲的真实零值证据来自此前原生 UI 选择 loopback 的 [指标报告](04-metrics-smoke.json)；公开边界的零增量、按真实间隔计算差值和断续恢复由 `tests/network_cpu.rs` 验证。恢复同时有本次真实 WLAN reset 后两次有效样本，以及此前原生窗口 resume 通知的 Sampling → Available 记录。应将这些具体场景合并按票据原文评估，不把背景非零误写成空闲零值，也不增加“必须逐包隔离计数”的验收要求。

## 最终验收复核

2026-10-15，独立合并评审读取最终追加提交 `84fa67e4bebab4c8ff671da6013f8df75f01c237` 的代码、ping 输出、逐样本记录与已有测试/原生报告，未重新运行发包示例。追加内容合并为 `923f8d2fa9d47965f62d43f56bac6b954904aab2`。

- 受控传输：唯一一批四个 1024 字节 LAN echo 成功通过已核实的物理 WLAN 到默认网关；同步记录固定 LUID 的真实计数、间隔及速率。复算窗口为 4.0339872 秒、接收增量 1,455,397 字节、发送增量 851,677 字节，与记录相符。每向 IPv4/ICMP 预期 4208 字节，背景流量明显更大，不能分离四包贡献；原条件要求说明观察值与预期，现有证据没有把总计数等同测试载荷，也没有声称与其他工具完全一致。
- 空闲：已保存原生 loopback 的有效零值，加上公开边界的零增量测试，支持真实零与采样中/不可用的区分。LAN 的背景阶段并非物理网络静默，不拿非零背景当作零流量证明。
- 恢复：本次真实 WLAN reset 后先 Sampling，再连续两个 Available；公开差值、计数回退、断续与选择变化测试以及原生 resume 通知提供互补验证。实际机器休眠和物理网卡切换仍属于任务 22。

据此，任务最后一项“通过受控网络传输、空闲及恢复场景说明观察值和预期；不声称不同统计口径下与其他工具完全一致”通过，六项均勾选，Progress 置 resolved。此前外部下载始终未执行；本次 LAN 动作不是该下载的重试，也没有随后再发一批数据。

集成后 `cargo fmt --check`、`cargo check --locked --example gateway_probe`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo rustc --locked --example gateway_probe -- -C debuginfo=0` 与 `cargo test --locked --test network_cpu`（5 项）全部通过。编译只生成示例二进制，没有执行它。日志见同目录 `04-gateway-integrated-*.log`。

## API 核对依据

Context7 已解析 `/microsoft/windows-rs`，特定查询没有匹配材料，随后使用官方文档和本机固定 `windows = 0.62.2` 源码核对签名、结构布局、状态常量和 feature gates。没有更改工具配置或安装文档工具。

- [GetIfTable2](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-getiftable2)：表分配、行布局和释放契约。
- [MIB_IF_ROW2](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_if_row2)：接口身份、操作状态、filter 标志及收发计数。
- [GetSystemTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes)：kernel 包含 idle，以及处理器组限制。
- [GetBestInterface](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getbestinterface)：IPv4 路由查询语义。
