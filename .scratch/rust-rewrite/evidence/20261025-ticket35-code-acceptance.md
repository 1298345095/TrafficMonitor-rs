# 35：单一任务栏目标代码合流，六项实机AC仍open

2026-10-25，专属merger从clean `b5f3ce33a9e2091759c53dc5faf03227a97fcbb3` ff-only接受final union `26fa6a02c2f5e1767047a9adbcb2cb0eea230786`。相对合前canonical为19条路径/+1582/-105，包含35代码、两条observer兼容路径及author readiness MD；零merger手工hunk。作者final工作树clean，工作树/原分支保留。

**只接受代码，不resolve35、不勾其六AC。** Status仍ready-for-agent、Progress仍in-progress，Blocked by33/34及35/56 resolved（主线31/48）保持。已保存的Native34 run03是f032/cdbe身份，只覆盖其记录环境的34 AC1，不是35当前选屏或物理双屏验收；所有旧失败/raw与环境限定保留。36另行认领，不在本合流实施。

## 接受的行为与审查闭环

设置选择主屏或一个副屏任务栏并保存；请求设备与实际fallback分离，以monitor device-interface instance identity保留用户意图，目标缺失/歧义时有效目标回主屏，不把继承显示编号的另一设备当所选设备。恢复相同device instance可重新使用，legacy ordinal从已确认保留snapshot只绑定一次，不静默clamp到另一副屏或重读原文件。selected-root的classic/native lease沿既有测量、DPI、ranking/history/action路径使用；没有全部屏幕同时显示或vertical/autohide扩展。

原Spec两P2分别为旧strip释放失败后下一次retry误附着新root，以及native refusal文本与observer不一致。493 closure采用borrowing `try_detach`，失败保留active lease/owned witness/slot，不能在旧预约未释放时宣称retarget成功；真实host/layout接管才可另判断。classic写后读回核验；final consuming detach/Drop仍保留终结资源清理语义。observer只接受exact历史/当前句子的optional `primary `，保留full-line/无owned view/same-surface/PID/DPI/pre-reserved-shape guards。

独立原Spec FAIL / 两P2、原Standards PASS及两份493 closure PASS0已全部读取；外部 `E:/RIIR/TrafficMonitor-rs-notes/` 原件保持：

| 报告 | SHA256 |
| --- | --- |
| `ticket35-spec-review-20261025.md` | `396424C0200766E932A0CF999B325311ED3B013D5EAA5DEE8671114210A7BC85` |
| `ticket35-standards-review-20261025.md` | `2E651429F4D0CE0A8FDB3FD6D152D8A72ECB4F1271182049E76377614B70423E` |
| `ticket35-spec-closure-20261025.md` | `1E48AF87BA5A9E310DAFF95F3C763724C5AD2E74597A32F661C5F97F40150BC9` |
| `ticket35-standards-closure-20261025.md` | `C68637F82247A3AC02C24EEF32C2DB5A86357DE4DA6363272AE6885F6D708EF2` |

真实private Win32 restoration-veto RED、repeated retry/retained witness/takeover/final Drop GREEN及source-text refusal RED/双版本GREEN均已读取并保留；不是物理双屏或实际app refusal验收。

## 精确identity、原gate与combined PS

最终handoff `ticket35-union-handoff-26fa6a02.md` SHA256 `97CB9EE3D13A42B5951A1DC5B3F9DAE69B7CB55B6C35236E84489696A642C7DE`；final identity proof `ticket35-union-26fa6a02/final-source-identity.json` SHA256 `D99DC3EDD9AD21A9D2449A1903A7B8A4A7C5CB3074ECA7CD05567BDAED713835`。merger以Git对象独立验证全部234条Rust/Cargo/build/examples/resources输入等exact根受测 `49355da439d9b5e5f96edc9bc2e512c07baf4993`。

完整tree差异已另核：493→PS-tested `b413ad61df3fecc5455ee1028975d56fc8ffbdb6`为4PS+3已接受MD；493→final26fa为4PS+4已接受MD（多了run03 AC1 receipt）；b413→26fa只有README/issue34/run03 receipt三MD。源码与PS在combined checks后均未变化，不把“4PS+3MD”误写成final→493范围。最终manifest SHA256 `BB79AEF0299D562FF9907138384CCD2F98E06A7FF38576D62F80FDF66F7DEEB1`内50项size/hash、前493 closure manifest `ADCEF20BD254126379D63EECC42414253964A362D58333BB21EE869942ADE9FE`内13项EXE/PDB/source/patch/log全部匹配。

根在exact493使用incremental1/jobs2/固定E盘target49完成fmt0、locked/offline strict all-target Clippy0、all-target serial tests0、normal main+skin/observe/ranking examples build0；四phase/log hash已核。merger从原test log独立按case-sensitive outer Running/result FIFO及announced FIFO逐行重汇并比较根全部102行：**102 outer harness /522 passed /0 failed /7 ignored /529 announced**，不加nested child/selected测试数。raw SHA256 `C06CF8ED0CF58B812DBECEE4B06EBC466673DCC14E4320E9DC495272830E262B`；独立结果 `ticket35-49355da-merger-summary.json` SHA256 `F2798D8ED96C35A8294FFE2AE96005B1089DE17775959A60D69ACFD1F62A6093`。

PS-tested b413的8条combined checks全部exit0/log hash匹配：startup transaction、structured geometry failure、12private startup、native/classic metadata、current493/historicalf032两refusal replays、旧145 bilingual captures、旧367px width仍not_exercised。`ticket35-integrated-b413ad61/combined-result.json` SHA256 `9913AF504179A2729E67586B4DCE43B310699EDFA225601CEC0F45FA1F72FA90`；六份capture input before/after及当前hash逐项一致。controlled372→371仍不补写实际Native34 run02缺失After，replays不冒称新app执行。

因为compiled inputs与PS inputs分别保持精确受测identity，继承该522 gate/8PS结果，无重复Cargo/binary rebuild或PS执行。本次未制作/launch一个冒称26fa identity的新实机包。真正多设备选择、物理不同DPI、拔除/重现、Native10/11/SAB适用版本与重建耗时仍按原六AC待环境协调；不从fixtures推断第二设备存在。

本次merger仅FF、Git/hash/原证据读取、独立log汇总和MD收尾；无新build/suite/private/native/live topology/UI/Explorer/系统DPI/SCM/service/UAC/网络/cleanup/branch删除。旧503/33门禁、原715/P2/RED及34 run01/02失败/限定run03均保留自身范围，不相互改写。

后续原AC审计限定：本收据“六项physical/全open”的概括保留为代码合流当时历史；[原AC证据审计](20261025-ticket35-original-ac-audit.md)按既有受控fixture核准AC1–4行为，只有AC5–6仍需所列版本/物理matrix证据。未改原AC正文、未将模拟转为实机、未resolve35或改变依赖/计数。
