# ProcessDetails历史汇总：不变内容闪烁代码接受

2026-10-27。专属merger从clean `64c1929da7143463c351bf05895b120fbed4e3d6` ff-only合入clean候选 **`5fa549bf58731463d8c49c844d3b3b96858e5ea1`**，固定差异仅三份文件：`src/process_details.rs`、`src/process_details_window.rs`、`tests/process_details_window.rs`。接受本次源码及私有原生回归；**实际DWM / 用户可见闪烁消失的观察仍pending**，不预写用户确认，不将其称为新正式ZIP。

## 范围与两轴接受

[phase1实际报告](22-current-zip-phase1-result.md)的页面为无服务近30天、worker.exe上行120 / 下行240的历史汇总。候选仅为历史range / sort / direction、完整rows和status text均未变、且无待呈现action反馈时跳过重复native刷新；action polling仍先执行。内容、状态、范围、排序或反馈变化走原render路径，Realtime不进该guard，resize / DPI / theme保持独立handler。ProcessDetailsRow仅增加PartialEq用于呈现比较。无日期UI、服务、历史格式、权限、采集 / IPC节奏或依赖变更；动态live table泛化未验。

- [独立Spec](E:/RIIR/TrafficMonitor-rs-notes/process-details-flicker-spec-review-5fa549b-20261027.md)，SHA256 `32F1C4408DF798106ED6576867C98E6210CCF49B37AC103A2B4404ACC0A73F34`：PASS，零actionable发现。
- [独立Standards](E:/RIIR/TrafficMonitor-rs-notes/process-details-flicker-standards-review-5fa549b-20261027.md)，SHA256 `52848DF9DD1D40639CA60F3E4C8B1F54DA8D716B27745737FC2DB07D220DA1E3`：PASS，零规范 / smell发现；两审均针对上述固定三文件diff，未替代实际可见接受。

merger核对的三个Git blob分别为 `9290bf89bdb1ca96211fa05110093a297621654f`、`b7d849cebc34254b5254b12ae7e69504c829900f`、`65b1cedf11a35c3d52fd3121966eda74d55da080`，对应本节开头列出的三条路径。本收据提交只补三份Markdown，所有非Markdown mode/type/blob与5fa候选相同。

## 冻结反馈与开发artifact

[manifest.json](E:/RIIR/TrafficMonitor-rs-notes/fix-process-details-flicker-20261027/acceptance-5fa549b/manifest.json)，SHA256 `81402A6B00DFCFD48D4464FE67FCBABE57134A2E95D53BE72C5C73F6DEE1B699`。merger核全部四份acceptance目录artifact及parent-relative evidence的长度/hash，均匹配；两EXE含确切BuildID **`0.1.0-5fa549bf5873-1793110945688`**。使用incremental1 / jobs2 /固定E盘target49池，日志和冻包在target外。

实际生产WM_TIMER2810、Last30Days combo **index5**、已选120/240行的回归，在旧路径记录 `[list-count,list-erase,list-paint,parent-erase,parent-paint,status-text]=[3,6,3,6,3,3]`；最终相同用例为 `[0,0,0,0,0,0]` 且selection保留，同时核Yesterday空结果、返回Last30Days、同range新增240/480和sort变化。`red-last30.log`、`green-last30-final.log`均按manifest封存。最初index3记录诚实保留为Last3Days，不改标近30天；初次编译失败、Clippy首轮及其他RED/诊断原件全部保留。

保存的六个相关harness合计 **10 passed / 0 failed / 0 ignored**；最终Last30Days focus为1/0/0，fmt与scoped strict Clippy通过。merger仅读日志、重汇十项并核Git whitespace / tree身份，没有重跑suite、focus、fmt、Clippy或build。这些私有非输入桌面 / 自有synthetic历史结果证明不变历史呈现的重复erase路径已消除，不声称人眼 / DWM实测或全动态模式覆盖。

| 冻结dev artifact | SHA256 |
| --- | --- |
| `TrafficMonitor-rs.exe` | `F1D0148CFB09104A8A256E87868D3823C668F7B7B654AA3894A0127026385D78` |
| `skin_desktop_probe.exe` explicit-data-root wrapper | `6D2B2B0FD4DE11D86F344A9DF1299112094927A1313EEEC26FC197432CED77FC` |

两EXE及各自PDB仅build / 冻结，manifest `visually_launched=false`。Root正准备fixed-only私有数据的后续可见观察，尚未live；该dev main / wrapper不是正式static ZIP。原2550111包与phase1失败保留原身份，不把5fa修复回填旧包结果。22仍pending、原八AC / Status / Blocked by保持，23未开始，40/56（原主线36/48）不变；ignored `.codegraph/`和已提交`.gitignore`不动。

## 后续5fa实际观察失败：原结果保留

2026-10-27。上述5fa源码 / direct-timer PASS及“可见pending”是当时阶段记录。随后使用正确5fa wrapper、独立私有数据进行fixed-only观察，用户明确说“依然闪烁”，并澄清“实时进程详情一进去不设置时间就已经会闪烁了，30天也闪烁”。因此5fa没有解决该实际可见问题，不能以旧timer GREEN替代用户结果。[失败manifest](E:/RIIR/TrafficMonitor-rs-notes/process-details-visible-failed-5fa549b-evidence-20261027.json) SHA256 `6C3127CE66FF1F2CB9F997EB31404F79D89E1E357B44C473502791EDA7B3F494`，34份文件已核；[失败结果说明](E:/RIIR/TrafficMonitor-rs-notes/process-details-visible-failed-5fa549b-result-20261027.md) SHA256 `21EED81D0D524C0B879B7D15D3087A722A8E7033EC835EE8467EE655A356D067`。原handle exit0、私有数据 / 日志及准备PASS均保留原身份；没有新截图 / 连续帧证据，不把255截图改标5fa。

## b618：完整controller路径的源码接受

专属merger从clean `310186b03604a802c1eafa69c91140af9f779670` ff-only合入 **`b618b2f571e55c0b02ac6b2115b1909d25892456`**，仅五文件：`src/desktop.rs`、`src/desktop_metric_label.rs`、`src/lib.rs`、`src/process_details_window.rs`、`tests/desktop_exit.rs`，423行新增 / 82行删除。后续收据提交仅两份Markdown，所有非Markdown mode/type/blob与该受审候选相同。

完整controller会持续产生新的精确历史平均值，而整数格式化后的单元格仍相同；5fa的raw-row equality不足以覆盖该路径，重复status / 同bounds layout也能暴露背景。新实现正常更新精确rows / action身份 / sorting输入，以实际十列显示字符串同时作为owner-data通知和呈现比较依据；仅count改变时更新item count、cell显示改变时失效列表，view / sort变化才更新header / arrow。status同文去重，layout以尺寸 / DPI / 包裹高度 / live-history及connection模式去重；真正变化仍按原路径更新。变化status复用既有buffered native STATIC适配器，经library共享一次，renderer算法未改。无日期UI、格式 / 计量 / 历史模型 / 服务 / 权限或依赖变更。

[源码Spec](E:/RIIR/TrafficMonitor-rs-notes/process-details-controller-spec-review-b618b2f-20261027.md) SHA256 `325EECB42E97E60589B32F374B9CA8D553445324A2CA6FCC2D4C8E3FDE33BE2F`；[源码Standards](E:/RIIR/TrafficMonitor-rs-notes/process-details-controller-standards-review-b618b2f-20261027.md) SHA256 `666FB7A94275840D6CB2C90365167FA8F686EE6D48A729A01ABD03C8AE6995AE`，均PASS0。源审与实际人证分别记录，原审查时“可见pending”不改写。

[作者冻结manifest](E:/RIIR/TrafficMonitor-rs-notes/process-details-controller-flicker-20261027/acceptance-b618b2f/manifest.json) SHA256 `35B7BD3E0FBB26603703A75D17CEBF3156C2CA50E5F35D7E1C03DB4D67B13A58`：acceptance目录四份dev artifact、parent目录16份evidence的长度/hash均匹配。BuildID `0.1.0-b618b2f571e5-1793114531948`；dev main SHA256 `B271F6E777B6E63DF49240D716DDD08A32AE6DB50CBDFF082A636084B658A776`，wrapper SHA256 `2EAB55B85B5CBD8B956C19FC57ED5C859DB2AF6BB5A0BC6BDF609B356DD83F89`，对应PDB由同一manifest绑定。作者冻结时的`visually_launched=false`保持，不因后续root实际运行改写它。

新的私有测试经真正`desktop::run_with_data`、OPEN_PROCESS_DETAILS和生产controller / Details消息泵、timer进入两模式。旧完整路径RED在默认Realtime / Last30Days均丢失稳定status字形；最终两个模式八项native计数全0，分别758 / 675次采样无字形缺失。变化status仍先RED：1386次 / 537缺失，后GREEN：1517次 / 0缺失，并验证全部200次native text replacement；既有controller变化文字4041次 / 0缺失。它们是受控保留像素反馈，不泛称全局DWM证明。

保存的`scoped-native.log`为九harness / 13项，`final-controller.log`再三项，合计 **16项不同测试通过、0失败 / ignored**；`final-details-layout.log`另四harness / 八项复验，不重复计为新distinct覆盖。fmt及scoped strict Clippy通过；旧source RED、变化status RED、各窄probe和两次lint失败均保留。merger只读日志重汇与Git whitespace / identity核对，没有重新build、test、fmt、Clippy，也未触碰root占用的候选工作树、branch或target49。

## b618实际fixed-only人证与正常退出

[最终实际manifest](E:/RIIR/TrafficMonitor-rs-notes/process-details-visible-b618b2f-evidence-20261027.json) SHA256 `FB79961C55B1ABD58AD021103B5674F967CF646DC2EE63D8A8DDC417592F622A`，36份文件长度/hash均匹配；[冻结实际结果](E:/RIIR/TrafficMonitor-rs-notes/process-details-visible-b618b2f-result-20261027.md) SHA256 `ACCDB8854096ECEA5B4C54CADB5F7B853D49D4EB42D86CBC2D57EBD1FEB951F2`。操作packet manifest SHA256 `F302B82BBC4EB39EC9F7CC4D3EB1ED8686EC3DB0144359DC4BEB1F7F202B5CBA`复用已双审代码并绑定上述artifact；实际ordinary Explorer子进程为medium / 非提权，正确wrapper image/hash/source/BuildID、唯一独立E盘数据根参数及原生birth均由started / completed与原SafeHandle串联，不使用actual ZIP main。

用户针对“默认Realtime约20秒→近30天选中worker.exe120/240约30秒→托盘Exit”的具体观察授权“现在可以，打开新观察版”，随后答复 **“没问题了”**。这接受本次fixed-only、默认页和历史页的受限人证；没有分别测量页面时长、连续gaze、视频或新截图，不扩大为active collector / 全theme / 所有动态表格或actual ZIP接受。

completed保持同一原生birth / 原SafeHandle、OriginalHandleWait=true、exit0，完成时刻 `2026-10-27T19:05:36.3350500Z`。原birth到完成50.151267秒仅为lifecycle，不能当单页gaze计时。匹配私有默认日志12081B、SHA256 `EE9079175B1905A9334DA77A56EB8002E8F205A59E6552B3EFFCE00CDA6C1253`，同BuildID / run身份，startup collection_enabled=false / desired_startup=false，记录user_exit、taskbar detach `Ok(Restored)`和normal_exit。synthetic worker.exe历史仍120/240且字节不变；私有数据和日志保留，没有真实profile恢复或service卸载义务。本结论不冒称做过新的全局process / service查询。

[实际Spec审计](E:/RIIR/TrafficMonitor-rs-notes/process-details-visible-final-spec-audit-FB799-20261027.md) SHA256 `305BF68CD64FF42F65BCAB69214125B19ADCF0FCBF3F99A4A311FA4AF7A1D5F5`；[实际Standards审计](E:/RIIR/TrafficMonitor-rs-notes/process-details-visible-final-standards-audit-FB799-20261027.md) SHA256 `2C8C865D3DE7CDEFAC5EAB910F4437D56429BC63FB6D41D6184456645240AFDD`，均PASS、零阻断。先前实际255 ZIP phase1的恢复manifest957513独立保留；5fa实际失败不会被本次成功回填。

当前是dev wrapper组件观察；新正式静态ZIP仍由root另行pipeline，尚未在本收据接受。22原八AC / Progress / Status / Blocked by不改，23未开始，40/56（原主线36/48）不变。merger无新产品 / native / GUI / 服务 / Run / 清理动作，已提交`.gitignore`和ignored `.codegraph/`不触碰。
