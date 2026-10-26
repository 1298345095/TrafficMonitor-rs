# 21：5a18145 corrected formal static RC

2026-10-25，根完成修正后的正式静态pipeline；专属合并者仅核对保存材料。精确clean source `5a1814595a7b9eb57c99a558d88dcb273243694a` /tree `123b53324fb8e3dcbcf462f83016de5fc4a4074c`，BuildID **`0.1.0-5a1814595a7b-1792980825292`**。Cargo metadata的exact root package /version及build JSON唯一对应build-script ID匹配，build-finished success；Rust1.98.1、release x86_64-pc-windows-msvc、`-C target-feature=+crt-static`。源码 /Cargo /build /资源的runtime输入与已审68c相同，不以新的构建身份冒称新运行行为验收。

冻结输出根为 [preview-static-package-5a18145-20261025](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-5a18145-20261025/offline-artifact-summary.json)。ZIP **35,463,209 bytes**，SHA256 **`76593E41C3A3070D16D6EF7986AFBFFD5073DBBAC4E211F3ED2F220ED85E4190`**；[receipt](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-5a18145-20261025/receipt.json) SHA256 **`638F231E2B80EA9DB2EA80739695FD8DDFE346ED6AFF4C151F364CE9E347305E`**；PACKAGE SHA256 **`D99E152915512AD181975B4C2A1469896E1FB897A8F9217A7116FB40085CC4E1`**。合并者重新核准ZIP pin、全部12项staged /既有clean-extraction size /hash及PACKAGE的11项payload一致；未重做解压。

包内是普通 `TrafficMonitor-rs.exe`、相邻 `traffic-monitor-service.exe`、两PDB、README /PACKAGE与六symbol记录，无example /probe EXE。两个已知BuildID字节均匹配；desktop EXE SHA256 `BF735DE512E04845FD659F54483FC82B967EF223BC086E1E0353CC1F8E2E3416`，service EXE `765407FD41C9DEC1C4ED9FE69B2C7C9F6A5468DF00C273E3A2B096C4289B0E82`。外部symbol archive的EXE /PDB hashes与包相同；保存CodeView /PDB reports一致：desktop `{D7D34DD5-542A-4A06-A274-3C97D54D6B21}`、service `{A5A93432-9231-416B-A310-46539C035B7B}`，均age1。两个保存x64 import report无未随包提供的VC /UCRT依赖；未重新执行LLVM工具。

独立artifact [Spec](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-5a18145-spec-review-20261025.md) /[Standards](E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-5a18145-standards-review-20261025.md)均PASS0，SHA256分别为 `ECFD8F89AF4CF1F37A76C6420D5D355CC96C527268FBC676E0476FB2D1B6A91C` / `38F2A8A0B87CB6059B0EC3363729E5626E357F1703D9D2568B9466B13C6486DE`；offline summary SHA256 `8CCCAF5FDBFC06D89CD232FD5DB72A8FBD0C6516DB6FB362FA3B99D6D1269335`。先前[68c编译成功后的regex失败](21-package-buildid-authority.md)、失败产物及[工具合流时未重试限定](21-package-buildid-merger.md)保留为当时历史，不改写或重标旧产物。

**本包仅达到供15绑定的普通main /相邻service静态artifact就绪状态。** 未运行产品 /probe /`--version`，没有GUI /SCM /登录 /Run /注销 /断连或15 /22实际验收，也未公开发布。后续15最小辅助人工packet仍仅准备 /preflight未执行；用户尚无本轮新UAC /Run /注销 /TUN授权。本次不新增门槛或借记证启动这些操作。

21既有resolved、03resolved及所有AC /Status /Blocked by不变，**36/56（主线32/48）**；10 /15 /19 /20 /22 /23等仍未完成。本次仅MD记证、Git及保存文件hash /metadata /review检查，无新build /test /LLVM /解压 /runtime /native操作。
