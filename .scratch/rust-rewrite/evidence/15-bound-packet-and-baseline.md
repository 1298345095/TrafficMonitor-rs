# 15：绑定RC packet与单次只读基线

2026-10-25，冻结 [ticket15 bound packet](E:/RIIR/TrafficMonitor-rs-notes/ticket15-rc-packet-5a18145-20261025/manifest.json) SHA256 **`431E2DF8D4ACDBCEEBDBEAF455CF7E7CCFEF7FB7E1398F9787DF5BABA4360D5C`**，绑定[5a静态RC](21-static-rc-5a18145.md)的普通main＋相邻service、BuildID `0.1.0-5a1814595a7b-1792980825292`。完整带引号Run命令含suffix为128 UTF-16 units。独立 [Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket15-rc-packet-5a18145-spec-review-20261025.md) /[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket15-rc-packet-5a18145-standards-review-20261025.md) PASS0；保存的 [ValidateOnly](E:/RIIR/TrafficMonitor-rs-notes/ticket15-rc-packet-5a18145-20261025-validateonly.log) 为file_and_AST_validation_passed，未live query /执行产品。七packet文件size /SHA及RC pins由合并者核对匹配，没有重新执行preflight。

根另显式执行一次已审 `SnapshotBaseline`，exit0，保存 [baseline.json](E:/RIIR/TrafficMonitor-rs-notes/ticket15-rc-baseline-5a18145-20261025-run01/baseline.json)。该单次边界记录SCM Missing、固定service文件不存在、0现有monitor、Rust /legacy两个Run值均不存在；91字节原始v1登录偏好startup=false /collection=false，raw备份 SHA256 **`273097DC6820E8180272E5BA695409E3708838146BCA4C720FBD7DD88E2EEB64`**。宿主history存在、process history不存在；已存在legacy文件hash /metadata跨本次读稳定。原typed /unexpanded Run备份也已保存。ActiveRequests /CollectionState均null，不由Missing推导运行时Idle或历史停写。

这是单个boundary，**不是历史稳定区间、登录 /注销 /断连或15验收**；根的执行未launch产品、改Run /偏好 /服务或终止进程。合并者只读保存文件：baseline SHA256 `5EF1C05F5A98A5286DFC364962E32DE77FA9C402D7A11DA0D6EC2ABEAD0048D3`，original-run-values.clixml `0E9CE83B01BBE32FB1B8AD05B5A1AFAF2CD72A0CBFCFB78D206BF67ECC3D6FC4`；ValidateOnly log `995B126DD63B179331AD119E1F87B553B53A501D23217A58162DE0D1FEF1DD10`，Spec /Standards报告 `709A0FB1FD39811725B50E34B647B9EDAEDE1A16D389FEDDBE635CE0A990C43C` / `C854C2269B1A99B44E337D68A2130EFFAEFE0FCDC632E8078BD6A77C0EDA3991`。

根已向用户提出具体10–15分钟时段：Missing分支两次Install /Uninstall UAC、临时本应用Run /偏好、一次真实人工注销 /登录、一次经验证owned normal-main lifetime断连及恢复原状态。**本收据时用户答复仍待定**；packet /baseline不授权这些后续动作，不记录未来回复或把先前SAB重新登录当15验证。人工recipe仍须按实际许可、原生命周期和恢复边界执行，不添加新验收门槛。

15保持 **in-progress /六原AC未勾**，Status /Blocked by /源码 /测试不变，总数 **36/56（主线32/48）**。本次仅三处MD记证及保存hash /Git检查，无新query /runtime /build /native /产品或系统操作；03 /21既有resolved不变，10 /19 /20 /22 /23等未完成条件保留。
