# 34：UIA worker DPI 修正合流及只读观察收据

2026-10-25，专属 merger 从 clean `a6127c08cb7a1907487890e02f3b8edee3c271f9` 在 canonical `codex/rust-rewrite` ff-only 接受 `9166abab433c1bbb2a16044c49efa7b5cbd659b0`。本次仅修正独立观察工具的坐标可信度；**Native11 嵌入尚未实现，34 的六项 AC 全部保持未勾**，原 Blocked by 03/05、其他票状态及 35/56 resolved（原主线 31/48）不变。

## 不可变代码与审查

- 唯一提交改动四条路径 `src/bin/native11_probe/{model.rs,native.rs,uia.rs,uia_tests.rs}`，+214/-2；没有生产任务栏附着、预约或恢复代码变化。`AGENTS.md` 与 parent 相同；作者工作树及合流前 canonical 均 clean，祖先关系及单提交范围已核。
- UIA worker 在 COM/UIA 初始化前进入并验证 PMv2，使用既有 RAII guard 恢复先前 context。输出新增 `uia.coordinate_space_verified`；全局 `physical_screen_px` 和 `observed` 需要 Win32/UIA 两侧明确验证。初始化失败保留 unknown/partial，不通过比例换算改写观察值。
- 独立 Spec：`E:/RIIR/TrafficMonitor-rs-notes/fix34-dpi-spec-review-20261025.md`，PASS、0 actionable findings，SHA256 `FF5F5ECDF08A09AEA65A9AA4EBCB9B36CD5BAE48C393A4EA5F5AEB4FE7171CE6`。
- 独立 Standards：`E:/RIIR/TrafficMonitor-rs-notes/fix34-dpi-standards-review-20261025.md`，PASS、0 documented-standard violations / actionable smells，SHA256 `F7C512CB422C5AFBF8BCB1D887B6B52DB181059C3FD501BE26D48AE3844F1FAB`。merger 已逐份读取，两份均针对上述不可变范围。

## 冻结包与已有验证

包目录 `E:/RIIR/TrafficMonitor-rs-notes/fix34-dpi-9166abab/`。merger 独立重算并核准 manifest 内全部 16 项源码、原日志、EXE 和 patch 哈希；Git 对精确范围生成的 binary diff 与冻结 patch SHA256 相同。

manifest 的四项源码 SHA256 对应作者 LF 工作副本；canonical 的 `core.autocrlf=true` checkout 为 CRLF，四项 raw byte hash 因此不同，不冒称它们字节相同。merger 另核四条 canonical `git hash-object` 均等于已接受提交的 blob（model `c603990971634115eeffd319113bb7ab7aac1057`、native `b51b512524a7463289d7d948c8cdad97ef70a033`、uia `f903d6073cb02a7c314d4249eac183dd96f7ac3c`、uia_tests `8b2f7fb8fe9694768170358e449202e395f28e81`），CRLF→LF 后源码逐项等于作者文件；Git 无源码修改。

| 产物 | SHA256 |
| --- | --- |
| `manifest.json` | `03CE0A121B98EA26055A1E052D3C79609C324C2FD6098705C6F5E260B14F7272` |
| `implementation.patch` | `825D6E3283D33EB7A0A0998FFFDE7E7E19D585ADBD9A56B843E2B6A9436887F0` |
| `native11-taskbar-probe.exe` | `F57FC059C5A298F926CFD02534A5B6A205A095D8A4132658D64567E7851D0400` |

正常非 test EXE 的 BuildID 为 `0.1.0-9166abab433c-1792941248610`。原日志已独立读取：

- `fix34-dpi-red-20261025.log` 以实际 UIA worker 在非 input 的私有桌面观察 owned HWND，144 DPI 下 Win32 `(300,240)-(900,420)`、UIA `(200,160)-(600,280)`，同 HWND 比较失败。
- `fix34-probe-tests-verified-20261025.log` 中同一行为路径 Win32/UIA 均为 `(300,240)-(900,420)`，10 passed / 0 failed / 0 ignored；覆盖 DPI context 恢复及初始化未验证时不得声称物理坐标。该回归未切换 input desktop。
- `fix34-probe-clippy-final-20261025.log` 的 strict bin Clippy、`fix34-probe-frozen-build-20261025.log` 的正常冻结 build 均成功；作者记录 fmt / diff check 成功。构建使用 incremental1、固定 E 盘 target20 池。

此次合流只复核已有窄验证，不重复 build/full suite。此前 d8 的 490-pass 全门禁属于历史；这次四条 Rust observer 路径已变化，**不把 490 项声明为当前提交的全量门禁**。当前接受依据是精确窄测试、构建、双审及以下已授权只读采证。

## 根已执行的只读实际观察

根在合流前已核准冻结 EXE 并执行一次用户授权的只读采集，merger 没有重跑：`E:/RIIR/TrafficMonitor-rs-notes/native11-observation-9166abab-20261025-01.json`，SHA256 `74A2A88602FEBE8CC28FD59EBA695E8BD875A80A475EEAE2955F735BC038ED05`。根记录 exit0；原 JSON 为 `observed`、56ms、`root_changed=false`、`version_trusted=true`，Win32/UIA 两侧 `coordinate_space_verified=true`。同一 HWND65810 / Explorer PID12972 / creation FILETIME134374137817442535 的 root 在两侧均为物理 `(0,1528)-(2560,1600)`，DPI144；UIA 54 visited、0 failures。该次结果只证明有界元数据观察自检及两侧 root 坐标一致。

旧 `native11-observation-20261025-after-reboot-01.json` SHA256 `440B27B062B79B4366FC1CBDC4B8B6E223F61DDD84B4B88A6EAD9C40191FE279` 已重算，原件完全保留。旧同 HWND UIA/Win32 不一致及其错误的全局物理标签不被回写、比例缩放或追认为新观察。现场上下文、原截图及脚本见 `E:/RIIR/TrafficMonitor-rs-notes/native11-after-reboot-20261025-observation.md`；截图 SHA256 `5CE8833478C7FF2846DE0ADE2DF390A849800E73974EF4BEB44A959877658A6A` 是旧时点，仍含原版显示。

用户报告已禁用 StartAllBack taskbar enhancement 并重启，截图是 native-style 左对齐任务栏；Explorer 仍加载 StartAllBackLoaderX64.dll / StartAllBackX64.dll，不能宣称完全未注入或已经卸载。用户随后关闭原版，根只读检查 `Get-Process -Name TrafficMonitor` 为零匹配；这一事后事实不改变旧截图和旧采集。

本次没有执行任务栏几何修改，也没有交付预约、占用变化、菜单或重建恢复通过证据。另行准备的实验没有进入此合流，也未作为双审或真实桌面验证结果。合流者只做 Git、hash、原文件/日志阅读及本收据/34评论/索引文档更新；无 suite/build/UI、系统配置、网络、服务、UAC、清理或分支删除。所有原失败、未完成条件与依赖保持。
