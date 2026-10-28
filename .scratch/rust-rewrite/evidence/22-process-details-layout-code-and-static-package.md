# 22：ProcessDetails布局修复与82c正式静态包

2026-10-27本地日期。接受本次源码 / 私有GDI回归和新正式ZIP静态准备；**尚无新live / DWM / actual-package接受**。先前StageB用户可见布局失败及277文件证据保持原结论，不回填为通过；22仍pending，仅既有AC2勾选，其余七框 / Status / Blocked by、23未开始和40/56（原主线36/48）不变。

候选 `1a06a0a36560ad6f94d8614000a964b07a0b4cfe` 经双审PASS0，专属merger将其从b618开始的确切补丁cherry-pick到canonical为 **`82c403d6ec199572e0ba6de0e28518c3391ec7ef`**、tree `a6bf0f283498cf52d1ec239613c2eb889da29704`。五Rust文件535行新增 / 9行删除，canonical delta与候选delta逐字节相同；本收据之后的文档HEAD不冒充编译source。
原因定位于child移动时的中间重绘留下旧button边缘 / action text残影。修复仅在layout变化时推迟各child移动重绘，完成bounds / visibility / text后一次重绘完整parent及children；既有unchanged-layout cache early return保留。位置、内容格式、actions、service / network / profile语义不改；其余新增均cfg(test)支持及隔离回归，release不引入测试worker / SCM / IPC / collection lease。

[源码manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket22-layout-offline-b618-20261027-run01/manifest.json) SHA256 `DA2287760D4A1552F169B4302912A7D8ECADB8D28CDE0EEEB16191CE7E8AF3EC`，源码审独核五source及69 evidence条目；merger核manifest身份及精确source patch。
[源码Spec](E:/RIIR/TrafficMonitor-rs-notes/process-details-layout-spec-review-1a06a0a-20261027.md) SHA256 `AA7F0E08DA1A3E7EE812FEEFCEA37BA6FA10ED29750C075EFC8AB09AC39EB11E`；[源码Standards](E:/RIIR/TrafficMonitor-rs-notes/process-details-layout-standards-review-1a06a0a-20261027.md) SHA256 `41061732B27CE5C6BCC719041D99694B01AD9E5AD5F201E153523CFEDA4724FA`，均PASS0。

私有production-window回归先复制既有GetWindowDC / BitBlt / GetDIBits像素，再调用显式修复重绘oracle，不用PrintWindow。旧路径在member展开 / 选择后两次长→短status-height reflow即RED **3888 stale ROI pixels**，当前geometry并无overlap也不否定该绘制错误。最终fresh private data / 非输入desktop自包含test10为 **ROI0**，full-client0仅diagnostic；断言非空像素、三次unchanged refresh的parent / list paint-or-erase全0，四次capture资源释放 / 无GDI增长。临时PROBE / STEPS及捕获文件依赖已移除。
保存的自包含测试、fmt / diff check及strict scoped production Clippy通过；RED、最小化反馈和原失败均保留，未运行新full suite。这是native GDI/source反馈，不替代新可见观察。详见[root源码 / 包聚合说明](E:/RIIR/TrafficMonitor-rs-notes/process-details-layout-result-82c403d-20261027.md)。

## 新正式静态交付身份

source clean82c / tree如上；BuildID **`0.1.0-82c403d6ec19-1793163600085`**。[ZIP](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-82c403d-20261027-run01/TrafficMonitor-rs-0.1.0-82c403d6ec19-1793163600085-windows-x64.zip)为35,394,270B，SHA256 `3639CF06F1D6902FC1F124936198E8E63404178876FAA68A20D4604598390D96`。
[receipt](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-82c403d-20261027-run01/receipt.json) SHA256 `7A53CDD667A9BE86F7DABC0F056F16F812BC01215E580F9FAFB30CD4313FEBD7`；[fresh extraction验证](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-82c403d-20261027-run01/extraction-verification.json) SHA256 `820BFBDE3F7BB28E885233D9BA0CE2179B4EA827C3C0C2DFBC6504B47DEFBDF1`，12文件、`binary_launch_performed=false`，产品在同root `clean-extraction/`。
main SHA256 `9A4486A6F10B5B9D58144E55832B8A878F376F6273FF6A60206BD896B657D131`；service SHA256 `89B57DEC538C4F3EE25DA48A01F8ED765DDB7EFCD1012E8C8AE8025DD6F6FAA4`。这是新82c release包，不混同旧b618正式包或dev wrapper。

[artifact Spec](E:/RIIR/TrafficMonitor-rs-notes/process-details-layout-package-spec-82c403d-20261027.md) SHA256 `8F3841A48A3F71DA9D6DF0292E39ADC3E7CE29F73F4F0A3FFF20772D167C9756`；[artifact Standards](E:/RIIR/TrafficMonitor-rs-notes/process-details-layout-package-standards-82c403d-20261027.md) SHA256 `CFF47F5A51E853E621EAF193CA933A4F132056615C0DE9872E5804B29BF6947E`均PASS0：12文件ZIP / staging / extraction、root Cargo唯一compiler-authoritative BuildID与两EXE已知字节、optimized non-test x64 MSVC / staticCRT和角色正确的EXE/PDB GUID-age均匹配。desktop `{F89D880E-4E64-4443-8803-54F0AF5BCA7E}`/1，service `{8E3877F6-9DDA-4DB5-934D-4AD05FDCEB6D}`/1；保存imports无外置VC / CRT运行库依赖。这些是静态证据。
既有pipeline实际仅一次，exit0 / 1分16秒，incremental1 / jobs2 / fixed E盘target49，日志与冻包在target外；旧FastCtx launcher记录拒绝发生在创建输出前，原件保留，不算第二次产品build。打包后target49已释放，未启动产品 / service / probe / GUI或normal `--version`。normal main仍为真实KnownFolder LocalAppData，无portable / data-dir入口，不能用wrapper替代actual ZIP。

旧255 phase1、b618 timed恢复 / devwrapper人证和StageB部分TCP4 / 布局失败均保留各自身份，不改称82c新包已runtime通过。上轮已经卸载 / 恢复且无清理义务；新可见 / 服务接受仍需后续具体窗口。本次不新增验收门槛，也不改原票或计数。
本次merger仅核必要冻结 / report身份并提交本收据、当前包pointer及22 comment，所有非Markdown对象与前置82c相同；无新build / test / native / profile / GUI / SCM或审查环，`.gitignore` / ignored `.codegraph/`不动。
