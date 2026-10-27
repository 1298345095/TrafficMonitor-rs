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
