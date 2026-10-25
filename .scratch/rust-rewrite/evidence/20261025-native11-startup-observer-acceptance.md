# 34：startup observer 顺序及失败证据修正合流

2026-10-25，专属merger从clean `6ddd1fc2b3718079c97141f787c45616d1f45c63` ff-only接受 `cdbe441138c1ab783d827f35d5a1db988e92ba71`。authored fix为 `6357ef7f7c648e78e531ac15f6f6c9db9347ef74`（base a473）；最终merge仅吸收run02 docs，四条已审PowerShell文本不变。差异仅 `scripts/smoke-taskbar.ps1`、`tests/taskbar-startup.ps1`、两个新 `tests/taskbar-observer-{startup-transaction,geometry-evidence}.ps1`，+122/-18。未合35 WIP/其refusal regex与test-extraction anchor变更，未认领36。

**这是fresh basic fixture的startup观察准备，不是实际run03或完整Native11 smoke通过。** 34六AC全未勾、Blocked by03/05/in-progress、35code-only claim与35/56 resolved（主线31/48）不变。根将在包绑定就绪后另协调实际时段，当前未获新的实际retry授权，也没有自动重试。

## 接受的窄行为及独立审查

既有三个相隔1100ms的numeric memory brackets现在先于initial baseline和递归occupied probe；在同一未延长的deadline内，还要求完整owned-view文字清除中/英文Sampling状态、sample前后view geometry一致、accepted samples间geometry不变。观察到geometry变化清空prior accepted count，不用任意sleep或宽松foreign comparison替代。receipt保留 `future_owner_layout_frozen=false`：它不能锁住后续owner/shell合法layout，也不声称所有collector都数值可用。

`Assert-SameRect`仍拒绝变化；在throw前保留comparison context、changed coordinate、expected/actual geometry中的HWND/PID/DPI等标量，实际observer catch写入structured `geometry_failure`后仍抛错。native refusal recognition与 `tests/taskbar-observer-occupied.ps1` extraction anchor未改，35独立兼容工作不混入本次。

merger读取独立 `E:/RIIR/TrafficMonitor-rs-notes/ticket34-observer-startup-spec-review-20261025.md` 和 `ticket34-observer-startup-standards-review-20261025.md`，均PASS/0 actionable findings；SHA256分别为 `083C88FA437CD49BC003B7F9EBB0C1D374B6F4229B14B868F50D4EE6723651D2` / `F37AFEB37117185FE885A89ABB190D591F0C705B64F82FE0E31FE9A89E417DBF`。审查仅接受所述startup范围，不给实际pixels/menu/watch/recovery或AC结论。

## 精确包与已有验证

外部 handoff `ticket34-observer-startup-handoff-cdbe441-20261025.md`、manifest `ticket34-observer-startup-manifest-cdbe441-20261025.json` 均位于 `E:/RIIR/TrafficMonitor-rs-notes/`。manifest SHA256 `43C9D310F02F02CA46D9987936AAD72AB7572A5EE90CDCDE7424C37B39AE9BF2`，merger独立核准全部24项size/hash。作者final工作树clean；6357→cdbe四脚本无diff，canonical文本CRLF→LF后逐项等作者。

冻结candidate patch SHA256 `05D9976478813A7B73EA27C05E5480B8A20CEA2A2FA53E5AB5F6C9422A0D4482`含CRLF；normalized后逐字等exact a473→6357 authored delta，Git LF SHA256 `30AFE2D25496744FAF9B73223605CF6D04328A5192EBA3FFE8B1E38896030789`，不冒称raw字节相同。

七项作者final命令均exit0，merger已读其hash-bound日志：actual startup command-order受控replay；12项private non-input-desktop startup（含memory已numeric但CPU/network仍Sampling拒绝、完整content ready并1px relayout、numeric后1px变动reset）；actual assertion/observer catch/report replay；native/private discovery；immutable core42 source/text refusal replay；145 captured brackets（142 numeric/1 sampling/2 races）及bilingual/mismatch；旧run03宽367px仍 `not_exercised`。三份原RED分别为受控372→371时命令次序失败、memory过早接受、失败receipt缺expected/actual字段，全部保留；不是新增真实app RED。

根针对exact cdbe只独立执行两项replay，均exit0：transaction log SHA256 `3D74973CAA665243B4B142C4231BECA528725382860A22FF8C76F9C9150012B7`；geometry assertion/report log SHA256 `53E85411976C887763EABC12FBC96E2AC9CE4DFD57D9D12B08BBB64FDE494933`。`native34-startup-cdbe441-root-result.json` SHA256 `A814E8C16D73EE153FA1CEE317E81EB902440DC54C5181992BF14636EFB228AA`，merger重算匹配。saved root geometry replay receipt SHA256 `0080BE2134A96A3EBFBDC4FF6835309B748B5DB17FDF29306F617C38A4C961AE`，result仍failed且expected372/actual371与context清楚保存；这是明确controlled输入。

原actual run02的child AFTER rectangle仍unknown，不能从上述controlled371补写实机raw或证明live cause。merger另核旧21项inventory/size/hash全部未变；两report仍failed、main371日志仅支持ordering hypothesis。[run02部分/失败收据](20261025-native11-app-run02-partial-failure.md)及run01/旧观察与全部历史限定保留。

## 编译身份与未执行范围

merger核过f032→cdbe **全部非Markdown差异恰为四条PS文件**，Rust/Cargo/build/examples/resources/AGENTS不变。冻结app仍 `E:/RIIR/TrafficMonitor-rs-notes/native34-app-f032c3f-20261025/` / BuildID `0.1.0-f032c3fcb25c-1792946980595`，继承[精确f032的fmt/strict all-target Clippy/完整taskbar33/normal build](20261025-native11-placeholder-code-acceptance.md)证据；无Cargo重跑或EXE重建。旧core42 full503为placeholder修正前历史，不能改称cdbe当前fullgate或与33加总。

本次merger只FF、Git/hash/原报告日志读取和Markdown收尾，无代码hunk、build/test/private-native/current query/UI/鼠标/Explorer/SCM/service/UAC/网络/cleanup/branch删除。下一次actual basic run须新包绑定及根另行协调，不能把此startup gate解读为未来owner geometry永久固定或实机成功保证。
