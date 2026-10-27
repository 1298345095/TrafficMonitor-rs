# 10 / 19 / 20：原验收闭票收据

2026-10-26。run04 的唯一实际 TUN 传输补齐 10 原 AC3，经独立 Spec / Standards 最终 PASS、零阻断发现后，10 原六项验收全部满足；随后依原依赖解除顺序收口 19、20。三票 Progress 置为 resolved，Status 分流标签与全部 Blocked by 原链接保留。完成数为 **40/56，原48张主线36/48**。本收据是脱敏摘要；原始身份、端点及运行关联值只保存在外部证据，不复制到仓库。

## 冻结身份与独立接受

- [run04 evidence-manifest.json](E:/RIIR/TrafficMonitor-rs-notes/ticket10-live-20261026-run04/evidence-manifest.json)，SHA256 `419A1AE0C27A7AC13489CCD7EF14FF4F4FFDB40D40ED2C2F111CDDFF2E920396`。专属 merger 逐项核对全部 **45** 份文件大小与 SHA256，均匹配。
- [最终 Spec 审计](E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-live-spec-review-419a1ae-20261026.md)，SHA256 `4AAC9ECD7A9F3CECFAB111D58EFD372C4116446FF33FF54D1DD108C9AF19F745`：AC3 PASS，10 原六 AC 可闭合；19 / 20 原证据及依赖收口无阻断。
- [最终 Standards 审计](E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-live-standards-review-419a1ae-20261026.md)，SHA256 `8324C38557BAB0A6AF41A6F82D36AF93F822E74774887317FC2D7BCDC9170C50`：PASS，零阻断规范 / smell 发现；确认原始计量、恢复及边界，不替换旧失败结果。
- 实际 service 为已有 `5a18145` 静态包，SHA256 `765407FD41C9DEC1C4ED9FE69B2C7C9F6A5468DF00C273E3A2B096C4289B0E82`；helper SHA256 `C764AA0A5CFAAE51905E95B0B99C05FEE518A4F6D3FDA6EF41D0A8E1FA7797C5`，peer 源码 SHA256 `1A6AA548F2DF72A36A5162853702F11EBEF31F19A08268471E35DC9D2BE19719`。mapper 为已审 `3b7cbec`，实际模块 SHA256 `F221B03C53A19591003AF6F10ECBABDC409314C920BFAD2F7FD25ECBD0219D2D`。没有重建 Rust 或以当前文档 HEAD 冒充新交付包。

## 10 AC3：同传输与同区间比较

已选实际 TUN 路由、唯一 `Tun/tcp/DIRECT` ingress、同一连接 pipe 的 server 身份与保留的原生 core/client 生命周期、image hash、inner / outer socket 相互绑定。peer 的 accepted socket 反向匹配 outer；ready / accepted / final 保持同一 peer 进程与 socket，最终 client / peer content receipt 相等且内容已验证。Linux birth_filetime 保持 null，不冒称 Windows 原生 birth。mapping receipt SHA256 `6339FE07E966F10D5DD59FACB4261C46DB45247DC7009DFC1AC28234866EE71A` 绑定入原 fixture target；一次 mapping，560 字节回复在原 cutoff 前 18,424 ms 发布，未续期或在 run04 内重试。

应用 payload 为上行4096 / 下行2048字节；含固定 framing / receipt 的应用 wire 为 **4200 / 2324字节**。独立算式为 `48 + 8×7 + 4096 = 4200`、`2048 + 4×7 + 4 + 244 = 2324`。ETW socket transport 字节应与该 wire 口径比较，而非只与 payload 比较。

保留的48条匹配原生记录中，client 为41条（36 Send、3 Recv、2 Copy排除），core 为7条（2 Send、2 Recv、3 Copy排除）。按冻结 decoder 的 TCP/IPv4 opcode10上行、11下行计算，**每个 target** 的 SentToSampler 均为4200 / 2324字节；5条 opcode18、合计4648字节明确 ExcludedCopyOrRetransmit。端点排列只是 connection key，不作为方向依据。

同一 sealed service bucket 为 Owned、Available / fixture Available、未 fenced，间隔529913900 ns；native birth、tuple、source start、session / sequence 与源记录相符。两条 flow 各保留4200 / 2324：Automatic 的物理 core 接口 Accepted，明确 tunnel client 接口 NotSelected。因此本次选中投影只计一份相关 transport 视图，未把两份相加。接口判断来自保存的 topology，不是一律按虚拟网卡名称屏蔽。该单次受控 Automatic 比较补齐原 AC3，不声称 All / Specific 全矩阵。

EventsLost、BuffersLost、service_unattributed_events 与 source omitted_at_least 均为0。仍完整保留以下限定：source.complete 仅指匹配记录封存时无 cap / loss，不代表全局交付；schema_error_windows 为 **null** 而非0；connid 原生15005不可用，seqnum 不是唯一 packet ID；topology 仅投影两个相关接口并省略21个其他接口；随后 connection table 在13个 target 中有1个 identity unavailable，未定位该成员，既不能称全局完整，也不能断言受控身份失败。时间戳为转换的 FILETIME 100ns，而非原始 QPC ticks。所有 producer `capture_verified` / `tun_verified` 仍为 **false**；接受结论来自独立原 AC 审计，不改写工具标记。

原 SSH / helper 与 elevated operator 均从保留的原 handle 确认 exit0；requests_after_release=0，service 日志记录 Available、全部 lease 释放、Idle active_requests=0及正常退出。同一 elevated 进程确认精确恢复后卸载exit0，最终 collector / 固定image / fixture / Rust main 均不存在。runtime 恢复原 Global / TUN-off / GLOBAL 选择，active profile / extension association及两份原字节hash一致；GUI序列化造成的注释/换行差异仅在 YAML相等与并发内容核对后作窄字节恢复。未回滚合法历史或日志，未复制完整订阅 / runtime配置。

run01 / run02 的安装前失败、run03 witness超时后在任何 receiver/helper前拒绝，以及最初错误的端点方向聚合均保留为失败 / 无效过程证据。run04没有自动重试。10其他五项继续使用[既有原六AC核对](../issues/10-udp-ipv6-network-attribution.md)及[四组合实际证据](10-14-f457-final-batch.md)，不回填旧33批次失败。

## 19：依赖解除后的原六AC映射

10已接受、11已resolved，故19原依赖全部满足。[既有原AC审计](E:/RIIR/TrafficMonitor-rs-notes/sab-first-preview-frontier-audit-20261025.md) SHA256 `366A8E136F3244175C8F3A6302499B59D667A4A1552807A24A7947BC34F8D6F1` 的19/20映射由本轮最终双审再次确认。详见[历史行为证据](19-process-history.md)与[独立审查 / 合流及退出P2关闭链](19-merger-review.md)。

| 原AC | 已有接受依据 |
| --- | --- |
| 1 桌面持续保存、无窗口依赖 | 桌面独立 recorder / worker，服务不解析用户历史目录；controller pipe在无view时保存4096字节。 |
| 2 五个自然日范围 | 今日、昨日、近3/7/30天及月界样本，按本地午夜范围查询。 |
| 3 累计、平均与日期跨度 | 已知字节总量、完整昨日实际时长、23小时日分母；区间结束日期归属、无采样不造流量。 |
| 4 生命周期与判重 | 精确名称聚合、上游PID/birth归属、持久化session/sequence围栏及服务session替换，重读不重计。 |
| 5 响应与重启 | 私有原生5000行查询/排序及后台worker、保存后重启重读。 |
| 6 边界 / 无窗口 / 退出恢复 | 相关已知总量、日期及生命周期回归；退出排空已接纳4096字节，关闭后8192字节不入账。 |

精确历史 `9950341` gate 为308 passed / 0 failed / 7 ignored；原69项候选、退出超时RED与独立P2 closure保留。这些是当时自有fixture / 私有桌面证据，不冒称当前完整suite、实际个人历史或真实时区切换。原19不要求再加一次实际安装服务 / 当前桌面测试；实际交付包的service/history集成属于22 AC3。

## 20：依赖解除后的原六AC映射

12已resolved，19现已接受，故20原依赖全部满足。详见[导入行为与样本证据](20-process-settings-history-import.md)、[修复链](20-process-import-review-fixes.md)及[独立闭环 / 合流收据](20-merger-review.md)。

| 原AC | 已有接受依据 |
| --- | --- |
| 1 显式来源 / 分别结果 / 拒绝授权 | 显式source与设置/历史独立识别结果；注入首次授权拒绝1223后设置提交和durable history import仍完成。 |
| 2 设置映射与保留 | 排行、刷新、排序、窗口等映射，native默认保护 / 显式覆盖，unsupported原值与未生效状态保留。 |
| 3 固定基准兼容格式 | 按内容结构识别v1–4及counter reset，不按扩展名；旧版本样本已覆盖。 |
| 4 日期 / 归属 / 总量 / 平均 / 重启 | 核对名称、日期、上下行字节、自然日平均与重启；v1/v2缺绝对锚点，明确ESTIMATED并冻结预览参考钟。 |
| 5 重复与合并 / 设置覆盖 | 替换旧imported贡献，保留native totals / fences；相同内容、换路径及更新来源不重复累计，预览解释保护与覆盖。 |
| 6 失败来源 / 原件 / 组合样本 | 两类同时导入、部分失败、重复导入，来源/原因可定位，原source bytes不变。 |

精确历史 `839de14/9fbbc94` gate 为336 passed / 0 failed / 7 ignored；timer / locale / 后台worker原发现与独立closures、private desktop cleanup ERROR_BUSY未定根因的旧失败全部保留。注入授权拒绝不是新一次真实UAC；验证样本足以对应原20，不增加个人数据导入门槛。实际ZIP四类数据集成仍是22 AC4。

## 文档收束与后续

本次专属 merger 仅提交本收据、10/19/20票和README五份Markdown；未执行新测试、Cargo/build、产品、native/API/pipe/SSH/UAC或实际系统操作。所有非Markdown Git对象与前置 `b2ef3aa33941fa2b1d15baeb0c12e43ca3090b4b` 相同。用户未提交的 `.gitignore` 字节SHA256 `13A6BA00676C847C284A412719369E01BEDAD5A1BC17E30587E287299C620586` 原样保留且不纳入提交，`.codegraph/`不触碰。

首版链下一项为22实际ZIP / 对应构建的原八AC集成验收；23仍依赖22，连续七天真实试用尚未完成。41 / 55虽随依赖解除进入未完前沿，本次不关闭或认领。原生Win11满栏仍deferred，其他任务原AC与依赖不改，不新增GUI / 全TUN矩阵 / 物理切换或七日门槛到10/19/20。
