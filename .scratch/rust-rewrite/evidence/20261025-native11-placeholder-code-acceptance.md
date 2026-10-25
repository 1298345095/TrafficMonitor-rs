# 34：同宿主零宽零高 search placeholder 的窄代码修正

2026-10-25，专属 merger 从 clean canonical `79eed4584a0cb516681ca7bfc1ca93f04e583e33` ff-only 接受 `f032c3fcb25c3982ef6672aae4094dbd713ee695`。author reviewed code 为 `1914ab09ad16652b920989cefbf27318acab62f4`，f032 仅合入最新 canonical failure docs。差异只含 `src/taskbar/native_lease.rs` 九行与 `tests/taskbar_display.rs` 108行，合计 +115/-2；没有 observer/其他脚本、Cargo/build/examples/AGENTS变化，也未合35 WIP或认领36。

`NativeLease::exclusive` 仅额外允许 root direct、同宿主 PID、精确 `TrayDummySearchControl` 且 screen rect **宽和高均零**的 observed placeholder。原 outer foreign-PID guard 保持，非空/单一extent非零/其他未知零面积class仍拒绝。此例外不移动 placeholder，不改变 discovery、lease几何、写入、restore或公共API。原[actual run01失败](20261025-native11-first-app-run01-failure.md)与13项raw仍保留失败，不能由私有GREEN回填实机成功；真实 retry 尚未授权或执行。

## 精确审查、源码和作者证据

独立 `E:/RIIR/TrafficMonitor-rs-notes/fix34-native-placeholder-spec-review-20261025.md` 与 `fix34-native-placeholder-standards-review-20261025.md` 均 PASS / 0 actionable findings；merger已读取，SHA256分别为 `00C9D6D898B85E78E81B299196980C21E64FECE9E6CA1029EEC3E0058D22BBAA` / `DFC24F2490B4146975F75B65D1B843B5C45D57BA2BD995BA9FE5C609832F7719`。

1914→f032 两条Rust路径完全无diff，blob分别为 lease `5f8b620d4da64acd763932c0f3e6bd8b32d47df3`、taskbar tests `5f46a9c3e7d7940dddc5095370afc26e04456577`；作者f032工作树clean。canonical两个文本经CRLF→LF后逐项等作者；不冒称CRLF工作副本与作者LF raw hash一致。

包目录 `E:/RIIR/TrafficMonitor-rs-notes/fix34-native-placeholder-1914ab0-20261025/`，manifest SHA256 `56074AADB31D122042B1DC603ACDB8CF551B5F1715F93FA65A45CB6FF12C5E1D`；全部7项源码/原日志/patch哈希匹配。Git exact f0→1914 binary diff SHA256 `F2ADFDC36D4156E06B685745E15390838664DC5C0C437CCA9CBCABDCBAD7DF6D` 与冻结patch完全相同。

merger已读 genuine public-attach private RED：同class/零宽零高direct child被旧guard拒绝；三个GREEN覆盖measured attach/idempotent reconcile/exact detach且placeholder/legacy几何不变，非空/width-only/height-only及未知zero-size STATIC拒绝无写。原pre-shifted/unknown-occupant guard另1项通过，strict lib/test Clippy通过。没有新增cross-process fixture；foreign-PID拒绝由未变outer condition及双审核对，不能将其表述为本轮新增真实跨进程测试。

## 根的精确 scoped gate 与正常冻结包

`native34-placeholder-f032c3f-root-result.json` SHA256 `1E381575F93A74981CDFC96689C1E3BF0E002EB85CA416CBA03AB95113A302FE`，source exact f032，incremental1/jobs2/固定E盘target49。merger核准四phase各exit0及所有log hash：fmt check；locked/offline strict **all-target** Clippy；locked/offline **完整taskbar_display目标** serial tests；normal main+skin wrapper build。原test log SHA256 `E4E7C9C3933BF525B5105480B117F69D867A1674D785B742302BB3FDBF6D4C29`，独立核为1 outer harness/33 announced/33 named passes/**33 passed /0 failed /0 ignored**。

此次没有重新运行全部Cargo test suite。core42的503 passed/0 failed/7 ignored仍是修正前历史，**不加总成536，也不宣称新f032源码有503项当前fullgate**。现接受依据是两轴PASS、同形RED/负例、根全taskbar33、strict all-target lint与正常build；merger没有重复任何gate。

冻结包 `E:/RIIR/TrafficMonitor-rs-notes/native34-app-f032c3f-20261025/manifest.json` SHA256 `FE054581E7ACDC1336D4F81EC1BC8BF064395C349F414122E18841F3B687D367`。merger独立核准四份EXE/PDB size/hash：

| 文件 | SHA256 |
| --- | --- |
| `TrafficMonitor-rs.exe` | `95005C26736A8D78EA4D8BEE59DFD373445DE7CD394EF01585DAFC3A1CB160C7` |
| `TrafficMonitor_rs.pdb` | `071FC5E0265E4ADA786F9B7294CF109370D3389EA0B7F57650866F78842D1026` |
| `skin_desktop_probe.exe` | `FBED44B5A4C3A2910BE5B2F32719739F15FC7F6B8484E94F671E9CBA1F73CC2C` |
| `skin_desktop_probe.pdb` | `BECF45819D82D044C54E0B16F8AD6B36257A1C12781F4B5E5CA3188049306748` |

权威 `compiler-build-output.txt` 的 BuildID `0.1.0-f032c3fcb25c-1792946980595` 已读取并核精确bytes存于两EXE；compiler log SHA256 `71298CDC125CEB860C1AC2E89BD12455836D61C4547726ED386E12084D11A6CD`。根已对冻结正常wrapper仅执行private-taskbar-probe，exit0/owned non-input desktop PASS，log SHA256 `E079198EEB6F6ABB679AEA4220217989DEA77F1FD69D4D1CA684B624A22CD113`；未launch修正后物理app。

根下一轮只重新绑定相同已审observer脚本（逻辑不变）与新的f032包并协调用户时段，不能将准备视为执行许可或run02结果。34原六AC全未勾、Blocked by03/05/in-progress、35code-only claim和35/56 resolved（主线31/48）保持；35作者须合入该已审修正再freeze。本次merger仅FF、hash/Git/原报告日志阅读和MD收尾，无代码hunk、build/suite/private/native/current query、UI/Explorer/SCM/service/UAC/网络/cleanup或分支删除。
