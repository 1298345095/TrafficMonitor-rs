# 20：代码合流复核与正式验收限定

2026-10-24。专属merger从clean `c189708b2620539d1b08153038883c3628c4913a`，在根唯一全门禁最终PASS及canonical写锁授权后，**ff-only**合入clean作者handoff **`839de1495346129596c039c075302f97027bd01c`**。受审/受测源码为 **`9fbbc94df4b3c03dce1e2c04d2e52b093f594f92`**；handoff只增加一份Markdown修复证据，不改变程序、测试或资源。

**仅代码合流，不是20正式闭票。** 20仍in-progress，六项原AC全部未勾，Blocked by12/19不变；19及10真实TUN条件、31/48完成数均不变。32/42的独立claim与TUN工具未在本次合流，不认领新票、不追加测试或人工门槛。

## 身份与独立审查链

- 合前root/作者均clean，c189是839祖先。9f与839的`src`树同为`555e73021f1d12114ffb2fd445b405c5a4a5ac11`，`tests`树同为`8d5a3c60de50c5a19950288f0315b2fcd28bc5b7`；两提交唯一差异为`20-process-import-review-fixes.md`。独立重算1,075个tracked非Markdown Git对象行，SHA256 **`C2233D8CC02D5F2324F703AB4D2AB0B4EA8187736121FC9520505BFBF5E19D55`**，与新manifest一致。
- 原Spec定时调度P2、Spec本地化补充P2、Standards同步I/O责任判断P2原报告均保留；[作者修复记录](20-process-import-review-fixes.md)分别说明自有详情HWND timer、统一语言catalog及owned后台import worker，未以作者说明代替独立关闭。
- 独立Spec closure为PASS0，SHA256 `1F3674FB71961816B8FB0C06C068F28709F96CC713E7759C8299176F50CD5E9C`；Standards source closure为P2源码关闭/0新发现，当时明确必要验证未齐，SHA256 `23E84E07507865B44C43DB3E15665C31C2B10639BB2093C2E9A7CBD997E2A286`；后续独立必要验证addendum为PASS0/证据齐备，SHA256 `A85492757B369C624036DD3E6FA8618386314D5D6683ADC5624FB42EF233E065`。三份均在外部`E:/RIIR/TrafficMonitor-rs-notes/ticket20-{spec-review-closure,standards-review-closure,standards-final-validation-addendum}.md`，没有覆盖历史报告。
- `ticket20-review-final-manifest.json` SHA256 `31921514547199C66B6CB12D798C8368850B2CEA3D38F45632E1633B68293915`。merger核对其20份稳定原件：3原报告、16原日志及原manifest，bytes/hash均匹配。必要8 harness为31/0/0，阻塞worker为2/0/0，注入服务授权拒绝为1/0/0，strict Clippy/fmt均0。manifest的9个EXE明示**当次可变构建缓存指纹**；根在broad前已核，本次不把可能被root编译复用的缓存文件认作冻结交付，也不要求其事后仍有原hash。

## 根唯一完整门禁与原始重汇

根在精确839/9f上执行fmt、locked/offline strict all-target Clippy及串行all-target tests，统一使用外部E盘target `E:/RIIR/TrafficMonitor-rs-notes/build-ticket20-target`、incremental0及默认dev/test debug。`ticket20-root-final-result.json`记录三项exit0、tree_unchanged=true；SHA256 **`1E35B635D8C1466DFA101100A977003AE5D458AA3C00F90BCC5FE3B517C9956D`**。

merger只读取原log，没有重跑。对stdout/stderr可交错的`Running`/`test result`按FIFO配对，得到 **84 outer harness、336 passed / 0 failed / 7 ignored**；84条Running与84结果全部配对、无剩余，独立汇总`running N tests`为**343=336+7**。逐项harness/状态/计数与根保存的FIFO明细一致。

| 外部原件（均在E:/RIIR/TrafficMonitor-rs-notes） | SHA256 |
| --- | --- |
| `ticket20-root-final-tests-839de14.log` | `6EB2CB0C18151F64EA888444C23D9033DAAEA9779D9428A47B320DEF03F35556` |
| `ticket20-root-final-summary.json` | `930C6A52CA5B0BAD15E3B5EFC894AD39F6B0DF74EEB561DF52E6CC5CA9DE38F0` |
| `ticket20-root-final-clippy-839de14.log` | `55C527B0120F1FDB34B4C9CF159D73CD5BD0C0106519F54666CE4D4ABDB05D9C` |
| `ticket20-root-final-fmt-839de14.log`（空文件） | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |

原`ticket20-review-targeted-final.log`在private desktop清理`SetThreadDesktop(original)`发生ERROR_BUSY，条件自有HWND诊断probe随后未复现且已还原，只有一次获准的原样必要补齐通过。本次根独立完整gate也通过；**这些是分开的证据，不证明已找到或修复该cleanup根因**，也不把历史失败改写为通过。中间timer/locale RED及其他保留失败不覆盖。

## 行为与验收边界

设置/历史分别识别、owned source冻结、预览确认、native组默认保护/显式覆盖、原值及未生效状态保留、history导入替换旧贡献而保留native贡献/去重fence，均沿已审实现。v1/v2缺日期锚点，展示的是明确ESTIMATED且固定预览时钟的基准估算，不声称恢复原始绝对日期或历史时区。慢prepare/write不阻塞UI；未确认关闭不提交，确认后关闭窗口可由仍存桌面继续owned工作，跨整个进程退出不保证后台写完，只有实际durable reply报告成功。

作者与根门禁使用自有fixture/私有非输入桌面；它们不构成实际用户资料导入、当前桌面视觉、真实服务/UAC、公网下载或10的TUN实测。正式原依赖与20六项验收仍交根按原票判断。本次merger仅Git/hash/原日志读取及合后fmt、diff检查；未执行新build、suite、native/UI、SCM、网络或缓存清理。
