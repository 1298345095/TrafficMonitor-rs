# 22：当前正式静态包准备

2026-10-26。当前正式静态候选已由既有pipeline完成并通过独立Spec / Standards静态审查，均PASS、零阻断发现。**这是静态准备，不是22原八AC的现场接受；22仍pending、八框未勾，23七日试用尚未开始，完成数40/56（原主线36/48）不变。**

## 冻结交付身份

- source `2550111aa6631a6cea4ff7c332a021a7111dfb4a`，clean managed worktree；source tree `9d9a1ebd24920d9eacde69b20b57dac7633d8e8e`。后续 `214714bc387362d5e2a90260baf984be7d4f1ce9` 仅提交用户要求的 `.gitignore`，不是本包编译source，不改回该提交。
- BuildID **`0.1.0-2550111aa663-1793078419179`**；x64 MSVC release、`-C target-feature=+crt-static`。
- [ZIP](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-current-20261026-run01/TrafficMonitor-rs-0.1.0-2550111aa663-1793078419179-windows-x64.zip)：**35,473,045 bytes**，SHA256 `25420ED2B655F2E4C5DD299DA4A1ACEC0A4F0569E7C22D66811F5259EFE45265`。
- [receipt.json](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-current-20261026-run01/receipt.json)，SHA256 `AC7DEEB134D8ADDF2F3BDB125FA5CF18F6C87D5F6E45C8C6F220E4E3A0A7666B`。
- [fresh extraction验证](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-current-20261026-run01/extraction-verification.json)，SHA256 `5C9963DD226C9372D0A60C69A1F4332B413CDCB0A94BE7D5CF2EF6706B9BA796`，12文件，`binary_launch_performed=false`。解压目录为同root的 `clean-extraction/`。

专属merger独立核对ZIP大小/hash、12个archive entry与receipt的大小/hash及fresh extraction逐字节一致，PACKAGE的clean source/tree和BuildID匹配，并核两个EXE内存在确切BuildID字节。包内仅两产品EXE、匹配PDB、role symbol证据、README与PACKAGE；无probe / Explorer DLL。产品身份为：

| 产品 | SHA256 | EXE / PDB GUID，age |
| --- | --- | --- |
| `TrafficMonitor-rs.exe` | `20B66EBCAD609F95F75832C71FB165C362DB6C03D2E37B4B8D7AE7547AED8E36` | `{C2EAC210-432B-42E3-A825-7B945C745E3A}`，1 |
| `traffic-monitor-service.exe` | `C70CF3C7A9516D3CE6B382BF4B966C5AEE2CA538C86CB4AFE56E95A1285F91E6` | `{8E0E94C6-6E1E-4F6C-855E-E4A5769E94EE}`，1 |

## 独立静态审查与来源范围

[Spec报告](E:/RIIR/TrafficMonitor-rs-notes/ticket22-current-package-spec-review-2550111-20261026.md) SHA256 `A5EFF5104E9E1CDAB8C16CF1E6EDDACE682FF5245D46D7557139F987B38C3118`；[Standards报告](E:/RIIR/TrafficMonitor-rs-notes/ticket22-current-package-standards-review-2550111-20261026.md) SHA256 `7D820462FC2579EAFAECB72C49A4367A9D44126F638727DB479747D64C742722`。两轴分别独核ZIP、Cargo root build-script唯一BuildID、source metadata、正确role的PDB GUID/age1及imports；直接PE imports为Windows系统DLL，不含VCRUNTIME / MSVCP / CONCRT / UCRTBASE / api-ms-win-crt运行库导入。该静态依赖结果不冒充运行证明。

pipeline使用 `CARGO_INCREMENTAL=1`、jobs2和固定E盘build-ticket49 target池，build / metadata / verification日志与冻结输出保留在disposable target外。专属merger确认 source managed worktree仍clean；`ad079c6..2550111 -- src examples tests Cargo.toml Cargo.lock build.rs app.manifest`差异为空。因此当前正式包已包含三处flicker修复；既有540/0/7、最终17项回归和有限可见观察仍是原始源码/构建身份下的历史证据。本轮pipeline成功不称新full suite，未重复测试或重新打包。

旧5a正式静态包、ad079 development main / explicit-data-root wrapper及所有旧失败保留原身份；当前包不混入wrapper。实际ZIP的normal main固定使用KnownFolder LocalAppData，没有portable / data-dir入口，不能用wrapper替代本票actual ZIP，也不能以normal `--version`作只读检查。详见[当前ZIP readiness](E:/RIIR/TrafficMonitor-rs-notes/ticket22-current-zip-readiness-20261026.md)，SHA256 `A0814BF5D6FF8C70E91E96D575E67E99F9D4D7F79A79A6BA91E14CBB0502F7D3`。

22下一步仍须具体协调本包普通Explorer上下文、profile精确保全与已审来源样本、实际主程序/服务集成的原八AC窗口；TUN轮次授权不自动延伸到22。尚无本包产品launch、GUI/UAC、Explorer、注销登录、网络/休眠或实际用户目录操作。本次merger仅保存三份Markdown，全部Status / Progress / AC / Blocked by及23保持不变；产品/源码非Markdown对象与前置214714b相同，ignored `.codegraph/`不触碰。
