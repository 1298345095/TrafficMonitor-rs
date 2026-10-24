# 10：仅fixture的TUN源证据工具准备

当前仅完成代码、离线/私有夹具与静态包。10 AC3的真实TUN same-transfer /同service区间补证仍待环境、controlled peer和仅该fixture映射的另行协调；其余已验四protocol/family与五AC不重开。10 /19 /20 /41及原阻塞关系未关闭，总计31 /49、原主线31 /48不变。本作者不担任此变更的最终merger或独立审查者。

## 固定源码与行为

最初基线 `c189708b2620539d1b08153038883c3628c4913a`，已吸收20正式源码及其后root文档。初候选 `805dbabd98f2f364381ce0ab93c74874d2df2667`；两项P2修复源码 **`4d81f80a0ca142b4d3be97510bc46c0680e97b48`**，src tree `82af90b1a8cf7e62bb1a40832c639b0071f31446`、tests tree `3b392403a7b615e1130ed43339d8aa4238e6bc05`、Cargo.toml blob `e57bbcce1e5b236493e064e1e173170def5eac79`。静态构建tip `17cf2c7d8f7248d9af89dd97f0b2458c9be761e1`仅合入root `59791b3`的Markdown增量，非Markdown对象与4d81逐项相同。

- `examples/tun_fixture.rs`提供一个显式非loopback TCP peer/client入口。固定应用上行4096 /下行2048字节，32hex run token、方向/逐chunk编号与内容逐字节校验，双方真实socket端点、各自PID /native birth及peer回执；协议开销单列，远端PID不冒充本地ETW归属。非loopback字面本身不证明实际TUN路径。
- `fixture_provenance`默认off，只匹配显式PID+native birth+protocol+精确双端点；最多4个transport。额外target的mapping SHA仅引用证据，不证明共享代理外连接可隔离；协调者须先确认仅本fixture的映射，不能隔离则不加入该tuple。
- 固定45秒、1024条source records、48个bucket、896KiB编码receipt、4KiB request。同pipe只准一次有效Arm；cap /loss /epoch变化 /选择变化保留停止原因与不完整标记，Release /disconnect停止。4KiB /2KiB workload在4个transport、128B有效段下约192次data事件，1024条给Recv /Copy /Retransmit留余量；异常分段或重传触顶仍incomplete，不自动扩cap或重跑。
- 同一ETW callback在聚合前留provider /opcode /version、原header FILETIME100ns、payload PID /size /端点，TDH实际宽度的4/8字节connid、4字节seqnum及原生错误；不留payload、进程名或不匹配端点。ProcessTrace未用RAW_TIMESTAMP，header时间是转换后的1601 epoch system FILETIME，不冒称原始QPC。connid不是跨TUN全局packet UUID。
- 记录取同一Shared锁下sampler的session /下一sequence及实际consumer TID。仅published ETW Owned /Attached桶可封；owner实际selection /after_sequence、Starting /selected interval0、loss /归属结果保留，Owner选择变化使窗口失效。普通计量、strict、Send/Recv资格与Copy /Retransmit排除不变。
- 工具先select，再以fixture-only scalar probe等该lease实际非fenced /Available /ETW native来源就绪，服务端Arm再校；之后仅连接、Arm、发送一次workload。fallback Available不足以就绪，deadline失败回执留phase /last boundary /workload_started，不换路径或重复传输。receipt.complete仅说明所保留匹配记录已封桶且无已知cap /loss，并不证明所有workload事件都已送达；capture_verified /tun_verified保持false，实际接受仍需独立逐层比较。

## 原发现与独立关闭链

原件均在 `E:/RIIR/TrafficMonitor-rs-notes/`，805静态包、原52项结果及发现不覆盖：

| 原件 | SHA256 /结论 |
| --- | --- |
| ticket10-tun-spec-review.md | 0D9535C4F714C4A759FE3A6F534CDD7BEAF113777BDE399DC9038AE1EDAB35A8；805原P2：漏owner fence |
| ticket10-tun-standards-review.md | B4FE126E99344129875E1EAE477817F4557DECCAE5875694780D304BAAF908F8；805原P2：读取后才检查4KiB |
| ticket10-tun-spec-closure.md | 32A68AFFA1EA860ED0FD8676C67808C4577B98563307C51F3278F90C7B31F4CF；4d81原P2关闭 /PASS0 |
| ticket10-tun-standards-closure.md | B02595281521798431C232107CD64B0F7013C63826A66351186A853C3D284244；4d81原P2关闭 /PASS0 |

真实private-pipe RED为普通回复Starting /fixture bucket错误Available；GREEN共用 `Connection::projection` 后两者Starting、无flow /selected interval0，选择变化停窗。另有选择当前 /下一fenced序列、无ETW来源的Available拒绝Arm、fresh ETW后才允许Arm的同入口回归。映射读取RED实际消耗5000字节而预期4097；GREEN由File.open→Read.take(4097)→拒绝>4096→JSON解析，CountingReader证明实际读取上界，未使用大用户文件。

`ticket10-tun-{owner-fence,mapping-read}-{red,green}.log`保存对应原始结果。最终 `ticket10-tun-fix-{monitor,owner-boundaries,boundaries,clippy}.log`为 **55 passed /0 failed /0 ignored**（36 monitor、2 owner/readiness、1 pipe、14 protocol、2 tool），strict all-target Clippy /fmt通过。早期recorder /TDH32-64位 /pipe /内存chunk /非ETW封桶的红绿日志和805的52项结果另留，不改标成当前结果。只使用自有EVENT_RECORD /TDH字段、当前fixture进程birth、私有named pipe、内存Read/Write及构造topology；没有真实socket workload、ETW session、SCM /UAC、TUN /路由 /用户flow或UI操作。

## 静态包与后续边界

构建及检查为E盘 `build-ticket10-tun-target`、jobs2 /incremental0 /locked offline /默认debug2；没有清理或搬移旧C/E缓存。新包 `E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-candidate-17cf2c7/manifest.json` SHA **`5811FABF0D910B38BE389F4A5C5DEDE9D037BED2A485A1618670C98836A80FC3`**，产品 /服务离线核实embedded BuildID **`0.1.0-17cf2c7d8f72-1792866025743`**，helper只按同源EXE/PDB身份，不声称独立embedded BuildID。

| 静态文件 | SHA256 |
| --- | --- |
| TrafficMonitor-rs.exe | F4BCB60C0FBFCCA5A22E69A767B4BB54D7A8A1F790520A73D2504DB86C136C29 |
| TrafficMonitor_rs.pdb | 4663C15FCEB2B163D9A35F79FEDB1BDBA02F42D69A5CA6A072E7407A81CBAF06 |
| traffic-monitor-service.exe | 0F7765B685B43AE58F070B42900E210DF458B3247D1BE6B37F02611DD4D8F764 |
| traffic_monitor_service.pdb | E443A9C34999759E2FF002FCBE90751C16AF3CF8A531C2BF0CC6B089EBC1A1B4 |
| tun_fixture.exe | E5EAE7D66B1E3A1BEDF15D8FD4B7DF2752FA200957F04387BD2A413EC09D739D |
| tun_fixture.pdb | 9C125953888588FE5FE1F1779E13D6726EFEEB50AD50CF3C23D57469FB329B3D |

805旧包manifest SHA `BAA3DDB76CAFCD290C066901F9C1BA5DAA43214CDF8192675B6D94394D994CEA`原样只读；f457原包未改，未混搭冒名。此处静态准备和两轴closure不替代root唯一broad gate或真实TUN补证。root安排先完成已审32的合流后，再合最新root、必要窄交汇并另冻32+10组合包；当前17cf包保留。真实运行仍待root另协调，不在此文授权。

最小readiness原件为 `ticket10-tun-minimal-readiness.md`（SHA8B253F121E55D579D463A7A6A68D0CC631F5099F56157672FED8C2DA7D26AC4D），外部 `ticket10-tun-source-evidence-plan.md`及上述原审查记录保留研究 /计划到修复的来源链。后续由非作者merger处理，不在本作者树关闭验收。

## 继承已审32后的组合冻结

root完成32唯一88目标 /356 passed /0 failed /7 ignored及三项P2双轴closure后，作者从7fb冻结点无冲突合入canonical **`942bc092711e069b6e25b3f045ad0706cb9ba53e`**，组合source **`234e514b6fc0adaa52c469039b1c8895890cc9a0`**。src tree `a4cc3d80a5ef1d249b14c58c169cf6ca5bb9b926`、tests tree `a27c813b0371c2f8d872a536156a63890222c8cf`，Cargo blob仍e57bbcce。实际merge只继承已审32的desktop /paint /import /base-monitor publication；`snapshot()`转发到新增publication identity接口，原快照API保留。没有手工冲突hunk或新增10逻辑。

10的七个实现 /测试Git blob（process_monitor.rs、etw.rs、fixture_provenance.rs、service.rs、runtime.rs、tun_fixture.rs及fixture_provenance集成测试）与原双轴closure源码4d81逐项相同。组合只做 **20 passed /0 failed /0 ignored** 窄交汇：2 owner/fence/readiness、1 TDH/native source、1 private pipe、14既有protocol、2内存tool；strict all-target Clippy /fmt及静态build均0。原55及旧52结果不覆盖，不把这20项叫作all-target suite。外部日志为 `ticket10-tun-combined-234e514-{owner,native,boundaries,clippy,fmt,build}.log`。

新只读组合包为 `E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-candidate-234e514/`，manifest SHA **`B7B9E02B7914E05DC89EE0DC9FC4C9C97762D1E4F59BB25FE12260C58F48C8A5`**。App /service离线提取的embedded BuildID均为 **`0.1.0-234e514b6fc0-1792868361920`**；helper仍只声明同源EXE/PDB身份。manifest固定组合source、942基点、七个未改10 blob与六物 /六日志hash。

| 组合静态文件 | SHA256 |
| --- | --- |
| TrafficMonitor-rs.exe | 5C37AE440D879095258548DEEACF5C68C646C56178B83AE8ECFBFD4AFA9C7ED1 |
| TrafficMonitor_rs.pdb | 3289E1FD55FE5BFBA3ABD8EDE5B899F7DD019D9BFE08818D16DDAEA1BCB532F3 |
| traffic-monitor-service.exe | 1A55C9F9B1A5605FEA8EC9CC543D7B072898E5167D4F58232B6DDDF8E4F9B2C6 |
| traffic_monitor_service.pdb | BAC3A667CC5034357C2FDABC5D3F8A5DFF7DAA82538653D9B7606AF1FF435538 |
| tun_fixture.exe | C79672EF4A744056DB64EEDECCBED1AA88B42D9821C9F2F76341661765CCBB09 |
| tun_fixture.pdb | 012D65F2700BCF7154DB23F1C1C2F1C2C481C28BF5AA3F4BE50D709789C2AD28 |

本节后的docs尾部保持全部非Markdown对象等价234e。旧805 /17cf包、两项发现 /closures及原日志均保留；没有新source改动、broad suite、实际TUN /socket workload /ETW session /SCM /UAC /UI操作。当前只交root执行32+10最终source的唯一full gate，由另一merger处理canonical；真实AC3、32视觉验收、其他票与31 /49（原主线31 /48）均未随本准备关闭。
