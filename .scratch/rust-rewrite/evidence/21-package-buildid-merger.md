# 21：打包BuildID权威修正合流

2026-10-25，专属合并者从 clean `f64fbc2929b53db21c47c2c9571fea54cfe63138` **ff-only** 合入 `5a1814595a7b9eb57c99a558d88dcb273243694a`。五文件110+/10-：既有packager改用exact root Cargo package build-script JSON权威、27行共享检查、55行实际反馈回放及两份文档。Rust /tests /Cargo /build.rs /examples与runtime68c287b完全相同，无依赖或产品运行体变化；21既有resolved /AC /依赖及 **36/56（主线32/48）** 不变。

原clean68c静态编译成功后，旧二进制regex误将main中的正确 `0.1.0-68c287b6cd9d-1792979553002` 及相邻ASCII0产生的 `00.1.0-…` 当成两个ID，因而停止；service仅正确ID。这不证明旧源码编译或陈旧产物，亦未产生已接受ZIP。原EXE /PDB、compiler output /脚本与[失败收据](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-68c287b-20261025/failed-artifacts/failure-receipt.json)保留，SHA256 `5AF1C41DCB5A358CAF0ED75A15AC4A8D58655619FE83984AB09A83A602646E0A`。

修正要求metadata的确切root package /version、唯一该package build-script事件和唯一BuildID env pair，校验version /commit /timestamp，并在两个产品字节中验证该已知ID；不再从任意二进制字符串发现身份。静态CRT、symbols、导入拒绝、ZIP清单 /干净解压及clean-source门槛保留。原packager assignment AST对实际旧EXE重放为RED；新边界[十项反馈](E:/RIIR/TrafficMonitor-rs-notes/fix21-package-buildid-feedback-candidate-20261025/results.json)全通过，含实际冻结release bytes、foreign /missing /duplicate /ambiguous /wrong commit /version及任一产品缺ID。JSON fixture明确来自实际dev Cargo消息结构加另存release build-script authority，不冒称旧release捕获过Cargo JSON。三份PowerShell AST解析及diff检查通过；未为此执行Cargo或产品。

独立 [Spec](E:/RIIR/TrafficMonitor-rs-notes/fix21-package-buildid-spec-review-20261025.md) /[Standards](E:/RIIR/TrafficMonitor-rs-notes/fix21-package-buildid-standards-review-20261025.md)均PASS0。固定[handoff](E:/RIIR/TrafficMonitor-rs-notes/fix21-package-buildid-candidate-5a18145-20261025/handoff.json) SHA256 **`CDD47C5106B4AC11B7FE808166ED34A85AD6E36DAB910AEB4EAC9C5E5DDDB54D`**；合并者核准五source size /SHA256 /Git blob、六evidence pins、四实际反馈inputs及旧失败收据均匹配，原十项result=passed。

此处接受已双审的工具修正及保存反馈，**修正后的正式静态pipeline /ZIP尚待根另行放行与记证，不声称已通过**；旧68c EXE不改称5a产物。21的既有历史正式验收不重写，22首版集成、15登录与10真实TUN等仍未完成。本次仅Git /保存文件hash检查及MD记证，无新Rust suite /build /native /产品 /GUI /SCM /Run /网络操作；held作者工作树保持原源码供另一次正式pipeline使用。
