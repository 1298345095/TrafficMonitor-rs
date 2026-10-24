# 42 / 34 / 49：组合代码合流复核（未闭票）

2026-10-24，独立 merger 持唯一 canonical 写锁，从 clean `78bc92befdd54c3b710d853558f4e31d16979120` ff-only 合入 clean `e92b29a58891ebb8deb1d011bdeaa72db78d32a5`。本记录接受已审、受测的组合源码，不关闭三票或其父依赖；**31/55 resolved，原48张主线31/48** 保持。

## 固定源码与组合交汇

| 组件 | 原审固定源码 | 组合内保留的非Markdown组件blob |
| --- | --- | --- |
| 42 TCP回退及10源证据交汇 | `2d404863785d13a929b318fa90ee1bf5048f7d3a` | 15/16逐项相同 |
| 34只读观察准备 | `45bd4765f5039d11bd6d5ced9e48b51e85602f66` | 7/8逐项相同 |
| 49总速/今日量 | `d9ccc0e9a8dc242e7b0fe86c4cabc58110176e8d`，非MD等`cf46874578863ddd2095f3a13d1976a73ac9da8f` | 19/20逐项相同 |

以上固定源码及root78bc均为e92祖先。merger独立核对各组件清单全部blob、42个组合源文件的size/SHA256及3份组合检查日志；唯一不同的组件路径是 `src/localization/english.json`。独立ordinal、重复键拒绝解析确认：base75的1196词条 +42的10 /34的5 /49的5 =组合1216词条，精确语义并集，无遗漏、额外值或冲突。唯一手工冲突为49合入时的英文目录尾部，未手工拼接Rust/Cargo/build代码；root75→78bc只有Markdown。

e92完整tree为 `f554500b6072242872a9488d1558f1a375f80c45`。独立重算 **1099个tracked非Markdown对象** 摘要为 `7A19328C3F785328D6EFB515CBC973981077858B8301ECB17CF5A5B4DDF1A230`：`git ls-tree -r` 行排除不区分大小写的`.md`后缀、LF连接并附最终LF、UTF-8 SHA256。收尾仅Markdown，运行源码保持该身份。

## 原审与修正链保留

- **42：** 原[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket42-spec-review.md)的nonce P2经[独立qualification](E:/RIIR/TrafficMonitor-rs-notes/ticket42-spec-nonce-qualification.md)确认未建立生产回归，行动项为0；不称通过nonce补丁修复。原[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket42-standards-review.md)PASS0。`65c1bcc`修正旧connection-view IPv6 scope网络序；随后2d保留default-off TUN recorder委托、epoch cutoff/最后Shared锁及源切换失效边界，[Spec integration closure](E:/RIIR/TrafficMonitor-rs-notes/ticket42-spec-integration-closure.md) /[Standards integration closure](E:/RIIR/TrafficMonitor-rs-notes/ticket42-standards-integration-closure.md)均PASS0。2d八份原log size/hash独立相符；原零测试crossing过滤结果保留并排除，必要更正run含真实1项。旧8d包及撤回nonce实验不覆盖。
- **34：** 原[Spec 1P2](E:/RIIR/TrafficMonitor-rs-notes/ticket34-probe-spec-review.md) /[Standards 0](E:/RIIR/TrafficMonitor-rs-notes/ticket34-probe-standards-review.md)保留。`498323a`将未收到终止汇总的visit/exclusion计数改为unknown/null，独立保留已收到的owned部分结果；[Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket34-probe-spec-closure.md) /[Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket34-probe-standards-closure.md)均PASS0。原runtime RED 0/1、精确fix 8/0/0、build/fmt/strict日志保留；不把人工Bridge/classic探索或mutable probe EXE当生产/实机证据。
- **49：** 原[Spec PASS0](E:/RIIR/TrafficMonitor-rs-notes/ticket49-spec-review.md) /[Standards两P3](E:/RIIR/TrafficMonitor-rs-notes/ticket49-standards-review.md)保留。`ad35995`仅复用既有partial分类helper并补fixture SAFETY，[Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket49-spec-closure.md) /[Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket49-standards-closure.md)均0。原16 harness/105 passed与cf468必要5 harness/42 passed为不同验证范围，不重复累加或冒称同一编译HEAD；后者与交付d9非MD相等。此前独立preflight已逐项核34/49两清单共76条原件size/hash。

两轴[组合Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket42-combo-spec-review.md) /[组合Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket42-combo-standards-review.md)均PASS0，仅对组合交汇作窄审。原组件报告、原finding、qualification、RED/GREEN及旧失败材料全部保留。

## 精确e92的门禁与固定指纹

作者在同一clean e92上执行fmt及strict all-target Clippy，各exit0；根先核三份原log size/hash并**复用该同源结果，只执行此前未运行的一次组合fullsuite**。根保存[result JSON](E:/RIIR/TrafficMonitor-rs-notes/ticket42-34-49-root-combo-e92b29a-result.json)明确testExit0、前后HEAD=e92、afterStatus空、sourceUnchanged=true；终端ordered-dictionary的Select-Object显示不替代这些保存字段。

merger独立按区分大小写FIFO配对原始stdout/stderr交错的Running/result，重汇 **95 outer harness /415 passed /0 failed /7 ignored**；独立announced422一致，队列无余项，95条记录与[根summary](E:/RIIR/TrafficMonitor-rs-notes/ticket42-34-49-root-combo-e92b29a-summary.json)逐项相符。未把组件定向结果加进组合总数。

| 固定外部材料 | SHA256 |
| --- | --- |
| `ticket42-combo-e92b29a-freeze-manifest.json` | `BC92BCB7055C4E3722FC90305F817B568C74FE1BEADD2F7B030A7B0AFEF9F216` |
| `ticket42-combo-e92b29a-component-audit.json` | `652E0480FE28E0551D09886731DB60231F24E5F6C19219713DA68F3611EE1EB0` |
| `ticket42-combo-spec-review.md` | `99B0F012D6D4907F32B1FFED3DC6BED3F76CD0B84DAD4DBDDE49AC1EB8FACD1B` |
| `ticket42-combo-standards-review.md` | `7B11FD186F3E8A9C33AC29974CB223CEDCBFDC4E2E28E72B1D05262C9945557A` |
| 根`ticket42-34-49-root-combo-e92b29a-tests.log` | `B7D0116421728FADC99ABBA460D8CC1FDCC507505E94036C0EBDCBD7069FB81E` |
| 根同前缀`result.json` | `DFA6D7FC874B9BCCD99A8AB39648E5EE6D265ED005E4A25170D1DF6AF8A1B154` |
| 根同前缀`summary.json` | `5641F41BB74441C1AC552BB6365C3B608F23DE54D7CE22D47F684482A2C3F5B2` |
| 作者组合`clippy.log` | `5EA2B6CB2D3FC0BFFE1B33E0A584D8410FDDA2C5CDF7FBF6023DE51D8D46AAE6` |
| 作者组合`static.log` | `C5A32D1A87E44A0FE1B2EB6613750C851F52DDA869D3F7189B695166ADC8AA5F` |
| 作者组合`fmt.log`（空） | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |

34 reviewfix manifest SHA `B3F7F7E66E2CAAA55539DD82593266083E5EAD126C843921284C297CE0AA220F`；49 review-fix manifest SHA `4A821CB90EF8CAADCC5CDD2796F5E344637A3A779CF3536C4551B15D14F7AEBA`；42 2d manifest SHA `33138AFD41289E239DED140563652C4F3F4A0B332CE3727D4710E1E171125668`。以上均在外部notes下保留，不复制原始进程/端点或用户数据。

## 合流限制与后续编码前沿

合后仅fmtcheck（exit0）、Git whitespace/diff/hash及本文档收尾；没有重build/fullsuite、实际probe/EStats/ETW/TUN、GUI/SCM/UAC/网络、用户文件或cache清理。没有新static EXE/PDB包，不能用旧8d/c4/234e或本次测试缓存身份冒称e92可执行交付。

34只有显式collect才采证的default-off只读准备工具，**Native11嵌入尚未实现**，六AC未勾；49仍受正式父32/03实际缺口约束，六AC未勾；42实际EStats/ETW、与41共存及10 TUN均未实测，六AC未勾。三票Progress仍in-progress，原Status/Blocked by不改，33 Native10/32实际视觉等缺口不被本次组合补齐。

依用户既有先行编码例外，合流后仅docs认领43与55：43父42代码已双审及组合全gate，正式42/41/10仍待；55父11/44已闭、20代码已双审及336-pass全gate，正式20仍依19/10不闭。43原七AC、55原六AC、所有依赖及ready-for-agent标签保持；本merger不实现两票，50独立实现不在本组合。
