# 34：NativeLease core 代码合流，实际功能验收未执行

2026-10-25，专属 merger 从 clean canonical `407677e50188d50093f73ccb2970f1be63fac338` **ff-only** 接受根精确受测 `42c5eb01aa5d7b381230fac634ebeac343eec184`。连续提交为 `d2b727980d29a06cfcf228373e829c4d11e05321` → `8c45570bcf0ba12169f13b427e104e8635ec497c` → `42c5eb01aa5d7b381230fac634ebeac343eec184`；五条路径 +1178/-65，只有 `src/taskbar.rs`、`src/taskbar/native_lease.rs`、`src/taskbar/ranking_area.rs`、`tests/taskbar_display.rs` 及 UIA 私有 fixture 的 lint follow-up。`AGENTS.md`、Cargo、scripts、examples 无变化，另行修正/审查中的 PowerShell observer 未进入此合流。

**Native11 嵌入 core 现已实现并接受代码审查，尚未执行该生产实现的当前桌面实测。** 此前一次 96px/4s Bridge 实验仍是独立的空闲几何证据，不能当本次 measured monitor/menu/hit-test/full-row/widgets/center/DPI/recovery 验收。34 原六 AC 全部保持未勾，Blocked by 03/05、其他票状态及 35/56 resolved（原主线 31/48）不变。

## 接受的行为与独立审查闭环

Native discovery 选择观察到的 visible full-root direct Bridge，已有 actual classic list 可见时保持 classic priority；有 Bridge 而 legacy wrapper 缺实际 list 时在写入前明确拒绝歧义。NativeLease 将现有 view/ranking 作为 root child，按实测总宽度从 root 左侧预约，只写 Bridge，以未预约 root 重新计算绝对几何；full reset 可重获，未知外来矩形保持，子窗丢失恢复不重复扣宽。cleanup 在 owned witness 尚存时核同 PID/birth/ancestry/DPI/root 与己方 applied rect，恢复后再次核验，再销毁自有 child。公共 TaskbarDisplay API/原 class 名和 classic geometry policy 保留；具体 class registration/ViewState 初始化复用 shared helper。

merger 读取了全部六份独立报告（目录均为 `E:/RIIR/TrafficMonitor-rs-notes/`）：

| 报告 | 结果与 SHA256 |
| --- | --- |
| `ticket34-native-core-spec-review-20261025.md` | 原 FAIL，missing-list ambiguity P2；`95E8F6BED0EA630746DF0D5EDF0C8850F1B20CB65B056CB73F4FE139C892EAE8` |
| `ticket34-native-core-standards-review-20261025.md` | 原 FAIL，Duplicated Code heuristic P2；`DA22AD872671E965ED18019E86247A2BE323E09FED378ABB1123D612B95D3506` |
| `ticket34-native-core-spec-closure-20261025.md` | 8c PASS / 0，核 missing-list 拒绝、restore postcheck/shared helper；`245C564ADB8DD1FE2ADDF9941DB87217943C04E9A68274FA2747FD513606BF00` |
| `ticket34-native-core-standards-closure-20261025.md` | 8c PASS / 0，关闭 heuristic；`538D639863DC915D2C593F3E80B4FA54DC1F669A63A60E4D04B783AC08F39F04` |
| `ticket34-native-core-lint-spec-closure-20261025.md` | 42 PASS / 0；`2AD8BC41EBEC1820994D0FD7537E1BF23DD2D1E4C67AFCEE7C67DDD38C385DD5` |
| `ticket34-native-core-lint-standards-closure-20261025.md` | 42 PASS / 0；`E4984CB105833E2C6289DEE9E4B6A0CB423FFC01AB3863AB12ABB48529812FE8` |

42 相对 8c 只在 `src/bin/native11_probe/uia_tests.rs` +6/-2：带具体资源次序理由的 function-local lint allowance、两处显式 immutable raw pointer；不改生产 runtime 或 fixture 行为。8c 四条 core 输入在 42 完全相同。原缺实际 list、错 parent 和 restore callback 改 root 几何的三份真实 private RED 均保留；merger 已读，最终局部 30 项 taskbar_display GREEN 与 strict lib/main/test Clippy 原日志亦已核。

## 精确源码、全门禁与独立重汇

作者包 `E:/RIIR/TrafficMonitor-rs-notes/ticket34-native-core-8c45570-20261025/manifest.json` SHA256 `E89B09B785163688FF663FAFD8548C1094BB961F5E84D8369FD5856323F6F991` 内全部 13 项源码/日志/patch 哈希匹配。Git 生成的 base→8c patch SHA256 `D335F4B1CED191BF597793BA91883A2CC7B633F6C18BCE606623C363198C8F81`、d2→8c closure patch SHA256 `B9B4D096A3D600E2B8A44894AE7B5F96268D1441205FD8A91E4068B0737687D4` 与冻结包相同。作者 42 工作树 clean；canonical 四条 core 文本经 CRLF→LF 后逐项等作者，Git 无源码修改。manifest raw 源 SHA 对应作者 LF 文件，不冒称 canonical CRLF byte hash 相同。

根在 exact clean 42 的 `native34-core-42c5eb0-root-gate.ps1` 使用 incremental1、jobs2、固定 E 盘 target49，四阶段全部 exit0：fmt check；locked/offline strict all-target Clippy；locked/offline all-target serial tests；normal main + `skin_desktop_probe` + `observe_recovery` + `ranking_acceptance` build。result SHA256 `78F020540CC045F0F6AF777B3909AE2D275CF31EA04A27EAD611E0B50DE5FE54`，四份 log hash 均由 merger 重算匹配。

merger 从原 `native34-core-42c5eb0-root-tests.log` 以 case-sensitive outer Running/result FIFO 和独立 announced FIFO 重新逐行聚合，并逐项比较根 summary 的全部 100 行：**100 outer harness / 503 passed / 0 failed / 7 ignored / 510 announced**，没有加选中/嵌套 child 的测试数量。raw SHA256 `BDEC6F25A2F3CBA062D9F57138077A607FDB1C22CE04CEB2D922199D94AFD466`；根 summary SHA256 `782F884E707BE14E0DBC3A8DA61E643C37CA1316ACBC63D2752AD101216957D0`。独立逐行结果另存 `E:/RIIR/TrafficMonitor-rs-notes/native34-core-42c5eb0-merger-summary.json`，SHA256 `C6D204648B8E6B62A73FF67C838071C50C09C66D829CC0D2BFCE60DEA14C5CF3`。

前一 exact 8c 根门禁 fmt0、Clippy101（private UIA fixture 的函数长度及两处 pointer-style diagnostics）后停止，未运行该次 suite/build；原 result/失败 log 保留。42 的全门禁独立覆盖修正，不将 8c 失败改写成功，也不复用此前 490-pass 历史门禁冒充当前结果。

## 正常二进制冻结及包装失败限定

冻结包 `E:/RIIR/TrafficMonitor-rs-notes/native34-app-42c5eb0-20261025-v2/manifest.json` SHA256 `41665D9E723A3531242E42A432B97010022E6B1ABEF08288B443DA5A065F48C8`；全部四份 EXE/PDB size/hash 已独立匹配：

| 冻结产物 | SHA256 |
| --- | --- |
| `TrafficMonitor-rs.exe` | `C162B285BE961C87817D6F78ECD7111035B854FB5FDA853FA3DD474A31AB65DD` |
| `TrafficMonitor_rs.pdb` | `F062D70BAEF15DCC99B6519B13F1A69E1ACB4E790795793103B32A29751D1F87` |
| `skin_desktop_probe.exe` | `D40F60056D526F63693B0D91A267468456C3A59A3B2E65228DEACE334F34E7A1` |
| `skin_desktop_probe.pdb` | `323EFF3978E23E5583C8B0B7FAFD1A3548E22DBF74C30E804676A668748782B2` |

`compiler-build-output.txt` 给出权威 BuildID `0.1.0-42c5eb01aa5d-1792944310056`，merger 读取 compiler 输出并核该精确 byte sequence 存于两 EXE；不使用可变长度 string-pool regex 的“唯一 match”推定编译身份。根仅对正常 wrapper 执行 `--private-taskbar-probe`，exit0，保存的 `normal-example-private.log` 为 owned non-input desktop PASS；这不是当前物理任务栏 launch。

首个 partial 目录 `native34-app-42c5eb0-20261025/` 及 `native34-app-packaging-first-attempt-20261025.json` 原样保留：regex 贪婪吞入相邻常量的数字，得到尾部 `...00568`，同时正确 compiler ID `...0056` 已在字符串池中。该失败是包装提取边界，不是产品 BuildID mismatch；未因此重建，首尝试也未运行 private probe/物理 launch。

此次合流者只做 FF、Git/source/hash/原日志检查和 Markdown 收尾，无新 build/suite/private native/current-desktop/UI/Explorer/网络/service/SCM/UAC/cleanup/分支删除。实际生产验证还须合适的新 observer、冻结身份核对及根另行协调；未以本次代码接受开放任何自动实机操作或闭票。
