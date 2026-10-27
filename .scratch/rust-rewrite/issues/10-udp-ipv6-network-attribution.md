# 10: UDP、IPv6 与网络归属

**What to build:** 进程监控覆盖 UDP 和 IPv6，并跟随用户的网络选择；TUN 等环境不会把同一传输重复累计。

**Blocked by:** [04：基础网速与 CPU 监控](04-basic-network-cpu.md)；[09：进程 TCP 流量贯通](09-process-tcp-monitoring.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [x] 验证 TCP/UDP、IPv4/IPv6 的进程归属与上下行方向，不能仅根据协议存在就声称该组合已通过。
- [x] 进程采集使用与基础监控一致的自动、指定及全部网络选择语义，选择变化能传递并生效。
- [x] 按基准行为处理虚拟网卡和 TUN 重复流量，记录取舍依据；不能通过一律忽略虚拟网卡掩盖漏计。
- [x] 网络切换、接口变化和计数器重置后重新建立必要状态，不重复累计旧快照。
- [x] 不支持或暂不可用的采集组合在状态与日志中明确呈现，不显示为真实零流量。
- [x] 保留覆盖双协议、双地址族及 TUN 重复计数的针对性验证；这些语义继续用于后续历史统计。

## Implementation evidence（批次前历史记录）

以下实施 / 文案 / 静态准备及等待安排的记录保留原有时间与来源；其“尚未执行”状态由本文末对应实际批次记录取代。旧33失败不回填，四组合当前结论见2026-10-24末节。

2026-10-17：实现已进入独立分支 `codex/ticket10-network-protocols`，包含经典 ETW TCP/UDP × IPv4/IPv6 解码、按连接传递自动/指定/全部网络选择、有界连接快照和地址归属不明状态。TUN 不采用按名称一律屏蔽的策略；保留不同进程/协议/连接的 socket transport 计量，排除已知 Copy/Retransmit 等非计量事件。见 [实现与证据](../evidence/10-verification.md)及 [实测步骤](../../../docs/testing/process-network.md)。尚未执行本票真实 ETW 四组合及 TUN/网络切换验收，Progress 保持 in-progress。

## Comments

2026-10-17：服务面板三个旧的 TCP-only / 不含 UDP 文案已在 `da24054` 修正，并由专属合并者在 `7274000` 合流。逐行核对现有 `decode_network_event` 的 TCP/UDP provider、IPv4/IPv6 Send/Recv opcode 及 `size` 字段后，文案准确描述当前采集口径；没有改变采集逻辑。作者已通过 offline 全目标 check 与 fmt；合流窄检查为 `git diff --check` 和 `cargo fmt --all -- --check`，均通过。未执行运行时操作或重复全套测试。本票实机验收继续待完成、Progress 保持 in-progress。已冻结的服务验证包仍对应 `33f7997`，其旧面板文案作为已知差异保留，本次不重建验证包。

2026-10-17：冻结 `33f7997d` 的产品 / 独立工具包、身份及新鲜解压已通过独立静态复核，六次分别 UAC 的后续实测计划已复核；见 [静态准备证据](../evidence/process-validation-static.md)。这不是实测执行或新的许可记录；等待协调器安排新一批实际验证。本票四协议/地址族组合、TUN 等验收仍待完成，Progress 不变。

### 最新实际批次（2026-10-17）

协调器使用冻结 `33f7997d` 完成新批次，原始报告和限定见 [runtime evidence](../evidence/process-runtime-33f7997d.md)。TCP/IPv4、UDP/IPv6 各一次 strict PASS；UDP/IPv4、TCP/IPv6 各一次因全局网络归属 Interrupted 而 FAILED / unverified。四者均有预期不对称端点总量与释放后 Idle，但这些事实不能覆盖失败的完整区间判定；未弱化断言或重试求绿。18 / 15 计数为未归属聚合 flow 条目，不能冒称丢包或已证实分类器缺陷。

实际任务栏正数据已观察；两个正流量 Top 5 截图均被遮挡，仍未验证。Specific-loopback 期间非 fixture 名称的物理接口泄漏假设为 UNPROVEN，缺少行级端点 / LUID / 拓扑证据，不由进程名推断。服务已卸载、受控进程已清理，四个原文件与 Run 保持不变。本票 Progress 保持 in-progress，验收框不变；TUN 与网络切换等仍待完成，后来源码修复也不回填冻结包的失败结果。

2026-10-17 后续源码合流：经规格 / 规范两轴各 0 发现复核的 `9c3e2b0` 已无冲突合入为 `6d506706a7a6342835db557ac415ea178b094da6`。新增显式、单响应且有界的归属诊断，保留被拒聚合 flow 与同一历史拓扑输入，ordinary 请求及原 Interrupted / strict 判定不放宽。41 项针对性通过和严格全目标 Clippy / fmt 已核对；合并者 source whitespace / tree equality / fmt 通过，无额外全套或实际运行。见 [source-only provenance](../evidence/10-attribution-provenance.md)。当前没有新服务 / helper 包或新 ETW 证据；不能重建冻结 `33f7997d` 已丢弃的归属输入，也不能将 UDP4 / TCP6 failed/unverified 变为通过。Progress / 验收框不变。

## 当前原六AC核对（2026-10-24）

冻结f457批次新增UDP4、TCP6各一次strict PASS / exit0；结合33批次TCP4、UDP6，四组合各12个Available正区间、方向 / typed flow / birth / 非对称总量均通过，stop Idle及disconnect0。旧33 UDP4 / TCP6失败保留。依据独立原六AC审计及[最终批次脱敏证据](../evidence/10-14-f457-final-batch.md)，网络选择共享、切换 / reset fence、不可用呈现和针对性验证 / NIC历史语义均有既有行为证据，勾选对应五项。

**唯一剩余接受缺口为AC3：真实TUN中疑似同一传输的源事件 / 身份 / 端点 / 计量单位与service区间provenance比较。** 已有TUN分类器 / fixture及取舍说明不替代该实证；不增加当前GUI、当前实际网卡切换、全TUN矩阵或七天试用门槛。当前系统路由 / 网卡切换未现场验证，亦不冒称通过。14本轮零fault与其SCM / orphan缺口不扩大本票条件。Status / Blocked by不变，Progress保持in-progress。

2026-10-25代码准备合流：Linux peer preparation `712da736ca33c653c32474466afdda817c8285fe` 经独立Spec/Standards PASS后，随根受测 `b97d2ba023121705fdefd4a70ce082fb7b5e8c32` ff-only合入canonical；merger独立核根100目标485/0/7，见[代码合流收据](../evidence/20261025-tray-refresh-peer-merger.md)。六条peer准备路径保持审查对象，Linux receipt与Windows native capture target分离，旧/新Windows birth及一Arm/原deadline/回复上限保持。没有实际Linux receiver、上传/SSH执行/listener/传输或TUN穿越；SSH仍仅只读授权，后续receiver/流量操作另协调。AC3及其他原框、Status、Blocked by、Progress不变，本次只合准备源码，不把本地pure/loopback结果当物理provenance。

2026-10-26离线mapper准备 `95131d437e4c6e32238ddf330de16662c253047d` 已由专属merger在五文件hash/blob、patch、日志及独立Spec/Standards PASS0核对后ff-only合入；根独立完整mapper gate由merger重汇为43/43，无重复测试或Cargo/build。仅PowerShell与文档变化，native声明仅编译检查；无native查询、产品、controller、SSH、listener、传输、服务或网络操作，见[离线合流收据](../evidence/10-mapper-offline-preparation.md)。AC3仍未勾选，真实同传输provenance及最终same-socket receipt比较继续待另行授权；不新增验收门槛，Status / Progress / Blocked by及37/56（主线33/48）不变，旧失败与mutation证据保留。

随后已安装CVR的controller实际仅有local named pipe、HTTP为空，ordinary core OpenProcess被拒；尚未启动UAC /服务 /设置变更 /传输。针对该实际适用性缺口的 `3b7cbec` 经独立双审PASS0和专属merger核hash/blob/patch/日志后ff-only合入，以同一已连接pipe的server PID绑定core，保留birth /liveness /cutoff /单GET及隐私范围。完整mapper离线gate由merger重汇57/57（含原43），没有重跑测试或native /pipe /API /实机动作；见同一[收据后续节](../evidence/10-mapper-offline-preparation.md#subsequent-installed-controller-compatibility-preparation)。后续live已另获授权但尚无接受的物理proof；AC3 / Status / Progress /依赖及37/56（主线33/48）保持，用户未提交的.gitignore与.codegraph保留。

## Answer

2026-10-26：run04唯一实际TUN同传输由冻结manifest `419A1AE0C27A7AC13489CCD7EF14FF4F4FFDB40D40ED2C2F111CDDFF2E920396` 的45份文件、最终独立Spec / Standards PASS0接受，补齐唯一剩余AC3，原六框全部满足，Progress置为resolved。应用payload4096/2048、wire4200/2324与client/core各自原生源记录及同一service bucket一致；Automatic只接受物理core投影、tunnel client为NotSelected，未重复累计。最终同socket peer/content、原handle退出、Idle、精确恢复及卸载均有证据。见[脱敏接受与10→19→20收口收据](../evidence/10-19-20-final-tun-and-closure.md)。

本次为单一Automatic受控比较，producer capture/tun flags仍false，nullable schema计数、connid不可用、部分topology / connection table等限定和run01–03 /错误方向聚合均保留；不将其提升为全局完整或全TUN矩阵。既有其他五AC及旧失败不改写，上述“待实测/AC3未完成”是对应日期的历史。Status / Blocked by保持；继而按原依赖收口19/20后合计40/56（主线36/48），22实际ZIP集成及23七日试用继续待完成。

