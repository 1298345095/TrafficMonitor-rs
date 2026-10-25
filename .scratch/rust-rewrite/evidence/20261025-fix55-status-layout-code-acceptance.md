# Fix55 status clipping：800f834代码接受，rebuilt-app实测待验

专属merger从clean `dedea286d610aa6ac5d87788a43976be7e4422a6` ff-only接受双审PASS候选 `800f834d55f5357e8a1c3d38979a9cabc18e6fdc`。仅 `src/process_details_window.rs` / `tests/process_details_status.rs`，+287/-17；没有依赖、Cargo/build/resources、公共API、主题/文字/collection/taskbar策略变更。production/test blobs为 `ebc7bd17ad4b8a8600bfddd5dee5df21237ec7d1` / `f414656544a068c6951383af4a5173917193f164`，与clean author及root验证source一致，canonical合入后再次核准。

Details STATUS2801用实际文字/borrowed WM_GETFONT及native DrawTextW word wrapping，按本次planned新宽度测高，保留52DIP minimum，必要时只增加后续按钮/action/history/list的纵向offset；恢复GDI selection并释放temporary DC，不改变字体。补的是已确认英文状态clipping，不解释旧restart-frame外观。保留immutable20a RED：720DIP/144DPI required90px/client78px；production HWND/font、non-input desktop私有fixture GREEN单次WM_SIZE宽→窄→宽为required/client60/78→90/90→60/78，font/间距/短文minimum及widen复原均验，非current desktop视觉结果。

外部 `E:/RIIR/TrafficMonitor-rs-notes/fix55-status-layout-20261025/` handoff SHA256 `571F2982A31CE5EAEC8FEFCC1CC1D4F9EAD26C3B7F0DF6057CD5F6E276A9AA18` / candidate-proof `49488BDA3BCDFA1BB02E343B946D22E1B604DDE2A7B989AF574F032A622FA119`、六author evidence pins与immutable源码已核。Spec review SHA256 `CF169A9ABE17C8D9DE775DF4B7A45E800231DB7B36225F3010F12ACBD124967A` /Standards `0600141A286710B1B408A6733C95C62B071ED06E0EFD46213007346AFCEFA8B0` 均PASS0。author同Rust blobs的8native fixtures/fmt/strict all-targetClippy通过；两个中间Clippy失败留作历史，无重复Cargo执行。

root唯一full suite及正常main+skin_desktop_probe build在exact800f完成：merger按FIFO逐项匹配103 outer harnesses、535passed/0failed/7ignored/542announced，无孤立start/result，不加算内部child输出。root result source=800f、full_test_exit=0/build_exit=0；build.jsonl末success=true，主bin及正常wrapper artifact存在（main fresh=true、wrapper fresh=false）。target49/incremental1/jobs2仅描述既有执行，merger不重跑。

| `fix55-status-layout-root-800f834-20261025/` raw | SHA256 |
| --- | --- |
| result.json | `649BC0008F7FE18EDC7B3BBD20555C7DFF62A235B60751E671325343DB27F779` |
| all-targets-test.log | `BF8F1CD6A5B21F828BE95E0D5F8AD4CEE924308ECCC665A856E65BE08399B955` |
| build.jsonl | `EC4BEFEAB39CF61F52D49CED491C0308829142C4D8D756A61B3FE72638966E59` |
| build.stderr.log | `842E93B074FCCE68CE651779245C832C7A386FD3F64021FD2EE9F705EAFAB996` |

此处仅代码接受；actual rebuilt-app verification尚未进行，旧actual55/Run07证据不混入，也不替代full55 AC。55AC/Progress/依赖及35/56 resolved（主线31/48）不变；Native34 architecture choice仍由用户待决，本提交不批准/改Spec。仅Git/hash/保存日志及MD，无merger build/test/native/GUI/service动作。
