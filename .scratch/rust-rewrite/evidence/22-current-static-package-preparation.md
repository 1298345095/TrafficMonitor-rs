# 22：当前正式静态包准备

## 2026-11-05 当前 c95 回环归属修复包

当前编译source为clean `c95d04c8de30718cc813ed42006e952fa0211840`，BuildID `0.1.0-c95d04c8de30-1793873275185`，ZIP35,433,019B /SHA256 `6969DA1FBC095518D1939DAD58DF72D54A792A96DBBC34277ECCC72F260D4403`。源码与Artifact各经独立Spec/Standards PASS0；12文件与符号/静态CRT/编译权威身份已核，详见[当前包收据](22-c95-static-package.md)。本包运行验收待新窗口，binary_launch_performed=false。22仅原AC2checked、其余七项/Progress pending/23/40of56保持。

以下原批次按其时间保留历史身份与结论。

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

## 2026-10-27后续：b618当前正式静态包

上文2550111为先前包的历史静态准备；该包后来的[phase1实际结果](22-current-zip-phase1-result.md)仍独立保留。当前新正式包来自clean source **`b618b2f571e55c0b02ac6b2115b1909d25892456`**、tree `f4f98b74f533aa75a16c71ea2255210b6f336d03`，包含已审完整controller ProcessDetails修复；后续`bf6c788`只补文档，不冒充本包编译source。

- BuildID **`0.1.0-b618b2f571e5-1793128295145`**；[ZIP](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-b618b2f-20261027-run01/TrafficMonitor-rs-0.1.0-b618b2f571e5-1793128295145-windows-x64.zip)为 **35,544,875B**，SHA256 `D00D509BF025D6AEE3B452BC15A8C77FD8CF204F677A6CFB997AD1622E43D03F`。
- [receipt.json](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-b618b2f-20261027-run01/receipt.json) SHA256 `9005E9D1EAC44012160E71A84501AE87868079679280719C24B0B03DBBDD23CF`；[fresh extraction验证](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-b618b2f-20261027-run01/extraction-verification.json) SHA256 `A69F013BCF8AB21AFAAC434EB4BB3E565467F08943317305AA462FA66EE3F04D`，12文件、`binary_launch_performed=false`。
- main SHA256 `D54B0EBA3D90591AD06DC8C850320D4E2DEAEC60B9D132B947D8165EFC988EF4`；service SHA256 `C2BD060B89F9CF2377220EA0C8F6EF506C857A0AA58DD7F30E572CE1F3447B22`。正式解压产品在上述root的`clean-extraction/`，不混入dev wrapper。

[artifact Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket22-static-b618b2f-spec-review-9005E9-20261027.md) SHA256 `9A239C29C6677112C2AB3C360A6FB90EC16B1D2084C65470A38AA6574A5955C4`；[artifact Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket22-static-b618b2f-standards-review-9005E9-20261027.md) SHA256 `79E0B68DA03C4F7E14D09C3536FBA6953D215709EBB28DD3EF583E111280D053`，均PASS0。两轴各自核ZIP / staging / fresh extraction的12文件大小/hash、PACKAGE及root Cargo JSON唯一compiler-authoritative BuildID、两产品已知BuildID字节与正确EXE/PDB GUID-age：desktop `{FE14CFA6-B90D-4113-A704-AACB8CE5AB2F}`/1，service `{AD882B30-EE1C-4E8A-B054-BD43CB0054F1}`/1。x64、staticCRT，normal / delay imports无外置VC运行库依赖，delay list为空；这仍是静态依赖证据。

root只执行既有`tools/package.ps1`一次locked/offline release `--bins` pipeline，exit0，编译约1分13秒；incremental1 / jobs2 /固定E盘target49，日志和冻结输出在target外保留，打包完成后target已释放。`--bins`的compile-only native probe不进入ZIP是预期；包内仅两产品EXE/PDB对、六symbol metadata、README和PACKAGE。未新full suite，也未运行任何包内产品、`--version`、helper或probe。merger仅核必要收据 / 审查报告hash、source tree与非Markdown对象身份，未重跑pipeline或静态工具。

[FB799受限fixed-only人证](process-details-history-flicker-code-acceptance.md#b618实际fixed-only人证与正常退出)属于b618 dev wrapper及其不同BuildID；旧255 phase1是旧release包的实际事实，均不改称此新release ZIP已完成runtime验收。没有新增portable / data-dir入口，normal main仍用KnownFolder LocalAppData。当前仅离线准备stageA新actual ZIP基本使用与单次用户Explorer重建的最小计划，没有本新ZIP的live操作；普通 / SAB恢复、服务及生命周期、网络 / sleep和诊断等剩余原要求仍需后续具体窗口。22仍pending / 八框未勾，23未开始，40/56（原主线36/48）保持；旧包 / 源码PASS / 失败原件不改写。本次仅两份Markdown，所有非Markdown对象与前置bf6c788及包source b618一致，`.gitignore`和ignored `.codegraph/`不动。

## 2026-10-27最新：82c布局修复正式静态包

上文255 / b618的静态与后续实际记录保留历史身份。当前新正式包source `82c403d6ec199572e0ba6de0e28518c3391ec7ef`、BuildID `0.1.0-82c403d6ec19-1793163600085`，ZIP35,394,270B /SHA256 `3639CF06F1D6902FC1F124936198E8E63404178876FAA68A20D4604598390D96`，receipt `7A53CDD667A9BE86F7DABC0F056F16F812BC01215E580F9FAFB30CD4313FEBD7`，12文件fresh extraction /binarylaunchfalse及独立artifact双审PASS0，详见[布局源码与新包接受收据](22-process-details-layout-code-and-static-package.md)。新包尚无live /DWM /actual-package接受，normal KnownFolder /无portable入口不变；原StageB失败不回填，仅既有AC2checked，其余七框 /22pending /23未始和40/56（主线36/48）保持。
