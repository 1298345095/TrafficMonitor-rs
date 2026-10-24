# 10：TUN源证据工具代码准备合流

2026-10-24。专属merger在根唯一完整gate PASS及canonical写锁授权后，从clean **`19f55bd18dcdbdf8a87043211a967444954716d9`** ff-only合入clean作者final **`6391a8022973eed047bbf869a247716a68bbc594`**。组合静态/窄验证源码为 **`234e514b6fc0adaa52c469039b1c8895890cc9a0`**，已继承32的正式源码；10组件双轴关闭源码为 **`4d81f80a0ca142b4d3be97510bc46c0680e97b48`**。

**仅代码与静态准备合流，真实TUN完全未运行。** 10仍in-progress，唯一未勾AC3保持，另外五项既有勾选不动；19/20等原依赖不关闭，31/49（原主线31/48）不增。32功能已随本次同源组合门禁验证，但32/03及33/34的真实OS、SAB/DPI/theme/恢复视觉条件不补齐。未合42、34 probe或49代码，不新增认领或测试门槛。

## 源码、报告与修复身份

- 合前root及作者均clean，19f为6391祖先。234e→6391全部非Markdown diff为空；独立重算两者均为1,086个tracked非MD对象、摘要 **`872B380E43E3D03B7CC4FF165AB81BE97F1CD1E0D57D0EBD5F6E8ADE42A62E6E`**。组合src/tests树与静态manifest分别一致为`a4cc3d80a5ef1d249b14c58c169cf6ca5bb9b926`/`a27c813b0371c2f8d872a536156a63890222c8cf`。
- 逐件核manifest七个10实现/测试blob，在4d81、234e和6391全部一致：process_monitor.rs、etw.rs、fixture_provenance.rs、service.rs、runtime.rs、tun_fixture.rs及fixture_provenance集成测试。继承32后的desktop/paint/import/publication变化属于已审组合，未把整体树错误声称等于较早4d81。
- 原Spec P2为fixture封桶绕过实际owner selection/after_sequence边界；关闭后普通回复与fixture共用owner实际projection，选择变化使窗口失效，先selected/fresh ETW-ready再Arm，服务端再校。原Standards判断性P2为读取全文件后才检查4KiB；关闭后`Read::take(4097)`实际限制读取再拒绝>4096。真实private-pipe owner RED→GREEN、CountingReader实际5000→4097的RED→GREEN及最终55项结果按[作者准备记录](10-tun-source-evidence-preparation.md)保留；组合只另做20项窄交汇，不把它称为all-target suite。

| `E:/RIIR/TrafficMonitor-rs-notes/`稳定原件 | SHA256 |
| --- | --- |
| `ticket10-tun-spec-review.md` | `0D9535C4F714C4A759FE3A6F534CDD7BEAF113777BDE399DC9038AE1EDAB35A8` |
| `ticket10-tun-standards-review.md` | `B4FE126E99344129875E1EAE477817F4557DECCAE5875694780D304BAAF908F8` |
| `ticket10-tun-spec-closure.md`（PASS0） | `32A68AFFA1EA860ED0FD8676C67808C4577B98563307C51F3278F90C7B31F4CF` |
| `ticket10-tun-standards-closure.md`（PASS0） | `B02595281521798431C232107CD64B0F7013C63826A66351186A853C3D284244` |
| `ticket10-tun-final-gate-handoff-6391a80.json` | `DF3375B1C70996A78B0DF1C4C3895E24D97F11A7025F9D9B85304B56AE6B7A18` |

merger不是本工具作者或最终独立审查者；此次核独立报告关闭链及身份，不替代两轴审查。原805发现/52项材料、17cf包与原报告/日志不覆盖、不回填为当前实机证据。

## 静态组合包身份

`E:/RIIR/TrafficMonitor-rs-notes/ticket10-tun-candidate-234e514/manifest.json` SHA256 **`B7B9E02B7914E05DC89EE0DC9FC4C9C97762D1E4F59BB25FE12260C58F48C8A5`**。merger逐件核六份静态EXE/PDB的bytes/hash、六份组合原日志hash及source.patch hash，全部匹配。App/service二进制各自静态提取到唯一embedded BuildID **`0.1.0-234e514b6fc0-1792868361920`**；helper只按同源构建与确切EXE/PDB身份，不声称独立embedded BuildID。

这是独立留存的234e静态六物，**不等于根gate的受测EXE/CompileVersion身份**。根gate证明精确6391/同源234e组合源码的检查结果，未以它覆盖静态包原hash/BuildID，也未启动这些静态EXE或证明真实TUN经过路径。

## 根唯一完整gate与独立原始重汇

根对精确6391运行fmt、locked/offline strict all-target Clippy及串行all-target tests，target为`E:/RIIR/TrafficMonitor-rs-notes/build-ticket10-tun-target`，incremental0、默认dev/test debug2；result记录三项exit0及tree_unchanged=true。merger仅读取原log，按FIFO配对可交错stdout/stderr的Running/result：**90 outer harness /367 passed /0 failed /7 ignored**；90头/90结果、无剩余，announced **374=367+7**，逐项与根summary相同。

| 外部根gate原件（同notes目录） | SHA256 |
| --- | --- |
| `ticket10-tun-root-final-tests-6391a80.log` | `77954A918299A3B9FBE3AAE36F9AFB47E31991ECB57BF704CB9ACC450197DEC6` |
| `ticket10-tun-root-final-result.json` | `9418E6FEA04DC7201F43D4B357B03D785AA8BA713E058A0B32F718FF200B30E0` |
| `ticket10-tun-root-final-summary.json` | `3E14982CD66E392E9B0DC895409B6932A00504BE1E09CDE2A455D3FC7D1EDB82` |
| `ticket10-tun-root-final-clippy-6391a80.log` | `3D6EA84561866F785E3288343E6489E73002E38A4CACDC0B3629AFC8D2FBCAA1` |
| `ticket10-tun-root-final-fmt-6391a80.log`（空文件） | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |

工具默认off、精确fixture lifetime/tuple及单次有界Arm、loss/cap/epoch/owner失效边界保持；mapping SHA只引用外部映射，非loopback端点也不独立证明TUN，receipt.complete不等于所有事件送达或真实TUN判定。后续真实same-transfer/同service区间源事件比较仍由根另协调，不在本次合流授权运行。

ff后仅fmt check、Git whitespace/hash/对象核验；没有重build/suite、实际机器/网络/ETW/SCM/UAC/UI、用户flow/配置访问或缓存清理。10原票、其他依赖与完成数均保留。
