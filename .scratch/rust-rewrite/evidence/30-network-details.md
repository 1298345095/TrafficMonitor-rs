# 30：网络详细信息实现与证据

## 固定基准与字段对应

参考仓库 `E:/RIIR/TrafficMonitor` 的 HEAD 经核实为固定 Lite 提交 `930f17533d6098989ebad62f210aa97d75ef174b`。字段来自 `TrafficMonitor/NetworkInfoDlg.cpp` 的 `ShowInfo`（25–126）、`GetProgramElapsedTime`（128–137）、初始化列表（253–279）和手动公网查询（159–203、416–425）；公网来源来自 `TrafficMonitor/Common.cpp` 的 `GetInternetIp2`（904–920）。原版并未在普通打开详情时请求公网地址。

| 原版字段 | Rust 显示 / 来源 |
| --- | --- |
| 接口名 | 每节的基础采集 Alias + LUID；“接口名”显示 `MIB_IF_ROW2.InterfaceGuid`。GUID 是稳定的系统接口标识，未伪造原版 `wszName` 的设备路径。 |
| 接口描述 | `MIB_IF_ROW2.Description`，Unicode 原样显示。 |
| 连接类型 | `MIB_IF_ROW2.Type`，保留原版已命名类型并显示原始数值。 |
| 速度 | `ReceiveLinkSpeed` / `TransmitLinkSpeed`，Mbps；使用 64 位值，分别显示上下行链路速率。 |
| 适配器物理地址 | `PhysicalAddress` / `PhysicalAddressLength`，十六进制字节。 |
| IP 地址 | `GetAdaptersAddresses(AF_INET)` 的全部 IPv4 单播地址。 |
| 子网掩码 | 每个 IPv4 地址的 `OnLinkPrefixLength` 转点分掩码，明确与地址顺序对应。 |
| 默认网关 | 同一 LUID 的 `FirstGatewayAddress` IPv4 地址。 |
| 连接状态 | 基础快照的 connected / effective 身份，以及 `GetIfEntry2.OperStatus` 的运行状态。断开接口不会标为当前采集。 |
| 已接收 / 已发送字节数 | 当前基础快照 `InterfaceCounters` 的 64 位原始计数。 |
| 程序启动以来接收 / 发送 | 17 提供的 `BaseSnapshot.interface_session_traffic`；由 `BaseMonitor` 在每次采样时按 LUID 累计有效区间，早于 UI 单槽邮箱，独立于选择和详情窗口。重置、超过 5 秒的间隔、断开/重现不补造未采集流量。 |
| 程序运行时间 | 程序启动时创建且持续保留的视图状态中的单调时钟，不随关闭/重开归零。 |
| 公网 IPv4 / IPv6 | 保留原版两个 HTTPS 来源，仅按钮手动查询。独立工作线程，每个请求配置 5 秒超时、禁止重定向、响应限 16 KiB、严格解析 IP 与地址族。明确标示来源和“系统路由结果不代表所选接口绑定出口”，不在每个接口节重复归属公网 IP。 |

Windows API 文档先经 Context7 查询；该次未检索到对应 IP Helper 条目，按授权回退到本机固定 `windows 0.62.2` 绑定源码。ureq 的 Agent 超时、重定向和响应大小配置经 Context7 官方仓库文档核对。

## 行为与生命周期

- 任务栏/托盘现有菜单命令 `40600` 打开原生 modeless 窗口；控件使用 `1700+`。自动使用基础快照的生效接口；指定选择保留已断开的接口身份并显式报告移除；全部列出每个非回环接口，并区分是否正在采集。未建立额外网卡选择或通用采集框架。
- 本地属性查询与基础采集分别有工作线程。每次刷新只按当前 LUID 读取；代号拒绝已切换选择、已移除、状态变化以及同 LUID 地址变化后的旧结果。读失败清除旧属性，界面显示错误并写 `module=network_details operation=read result=unavailable` 诊断；不把失败显示成空值或零流量。
- 关闭只隐藏详情并释放其查询接收端，不等待 HTTP 或 IP Helper，不停止基础监控/历史采集。查询线程不持有 HWND 或借用 UI 状态。重开创建新的详情查询 worker。
- 原生 edit 更新跳过相同文本，并保留选择区与首个可见行；改变网络选择时重置浏览位置。长“全部”视图可滚动、选取和 Ctrl+C 复制。

## 验证

- 公共边界测试 `tests/network_details.rs`：自动切换拒绝旧地址结果；指定接口断开/移除后不继续显示旧地址；受控查询失败显示原因；使用 worker 累计的启动以来流量；同 LUID 的地址变化拒绝旧结果；公网 JSON 缺失/非法 IP/错误地址族均拒绝。红/绿日志保留为 `30-red-*` / `30-green-*`。
- `scripts/smoke-network-details.ps1` 只操作自己启动的 PID。最终普通权限 PID `8044` 完整通过：菜单打开、16 个字段组、自动→全部→既有断开接口→自动、关闭后基础速率继续、重开以及正常退出。独立 `Get-NetIPAddress` 的本机 IPv4 与界面相符。报告为 [30-native-details.json](30-native-details.json)，截图为 [30-native-details.png](30-native-details.png)。已目视检查最终截图，字段、按钮、来源与关闭说明均可读，没有重叠或裁切。
- 滚动/选择回归先在保留的修复前二进制运行，进程只操作自己的窗口并正常清理，退出码 1，准确失败为 `Live refresh lost edit scroll or copy selection`（脚本第 97 行）。随后修复后完整 smoke 通过：等待 1.4 秒刷新后仍是首行 `30`、选择 `5..15`；这项结果包含在最终 JSON。
- 最终合入集成 `d1d3688100438c4c958516dff3f54c1044ec4eda`（含 03 与 17 最终错误码修复），执行 `cargo fmt --all -- --check`、`cargo check --all-targets`、`cargo test --all-targets`、`cargo clippy --all-targets -- -D warnings` 全部通过：51 个测试通过，1 个 crash 子进程入口保持原有 ignored，由其父测试调用。对应 `30-fmt.log` / `30-check.log` / `30-tests.log` / `30-clippy.log`。原生截图在 03 合入代码及滚动修复后采集，随后 17 的错误码透传变化通过完整测试；没有因文档或无关错误路径重复启动原生 smoke。构建目录仅通过命令局部 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-30` 指定。

## 验证范围

原生断开选择使用系统中本来已断开的接口；移除、接口切换竞争、读取失败和同身份地址变化使用已批准的公共边界受控数据。没有禁用用户网卡、修改路由、改变 DPI、重启 Explorer、安装服务或产生测试下载。公网来源只通过解析边界验证，没有请求外部服务；不宣称外部服务当前可达。真实网络切换/拔除/恢复和休眠仍属于协调后的整体验证与 7 天试用。此票没有实现服务、ETW、进程连接或网络配置修改。

## 独立审查与集成验证（2026-10-15）

- 固定审查范围为 `d1d3688100438c4c958516dff3f54c1044ec4eda...b4739101aea8591f8a0c04c6e0c85cbb4c256d5e`，独立规范轴无发现；独立需求轴发现一项 P2：整个属性行变化都会递增连接代号，正常 Wi-Fi 链路速度变化可能取消手动公网查询。已将失效条件限定为 LUID、接口身份、物理地址、运行状态、IPv4/掩码与网关变化，速度仍实时刷新。需求审查者复核修复通过，无剩余问题。另移除合并产生的重复 `Win32_UI_Controls` feature。
- 新增 `link_speed_refresh_preserves_the_connection_request` 回归：保留原比较时退出 101，明确失败于同一连接的 generation 从 1 变成 2（`30-integration-red-link-speed.log`）；修复后断言代号不变且新链路速度可见。原有地址变化拒绝旧结果测试继续通过。最终 `cargo fmt --all -- --check`、`cargo check --all-targets`、`cargo test --all-targets`、`cargo clippy --all-targets -- -D warnings` 均通过，共 52 个测试通过，1 个既有 crash 子进程入口 ignored。日志为 `30-integration-fmt.log` / `30-integration-check.log` / `30-integration-tests.log` / `30-integration-clippy.log`。
- `--no-ff` 合并提交为 `376a109e5d60066a3854bcf42b1af7fe1df80290`。以集成树构建的普通权限 PID `32872` 独立运行 own-PID 原生 smoke：自动→全部→既有断开接口→自动、全部视图刷新后首行 30/选区 5..15 保持、关闭后速率继续、重开和正常退出全部通过。结果为 [30-integration-native.json](30-integration-native.json) 与 [截图](30-integration-native.png)，截图经目视检查可读。该原生 smoke 在上述纯模型 P2 修复前执行；修复后重跑完整测试与严格 Clippy，未重复无关原生交互。
- 本次所有 Cargo 命令仅通过进程局部 `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration` 使用集成构建目录。独立集成未产生公网请求或物理网卡变化。票据 30 的切换/失效要求由真实选择切换及受控模型证据覆盖；真实系统网络切换和休眠专项继续留在整体验证中，未宣称其完成。
