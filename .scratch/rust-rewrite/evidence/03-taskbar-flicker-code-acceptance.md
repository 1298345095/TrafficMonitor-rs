# 03：文字闪烁 paint 修正代码合流

2026-10-25，专属合并者从 clean `f5dcbde1cad307ce5bcf30b535ffc46bb8f2d038` **ff-only** 合入 `68c287b6cd9dfd500aaeef4148375b72df77218b`。仅 `src/taskbar.rs` 的45行 paint diff 及 `tests/taskbar_display.rs` 的262行原生回归；无 Cargo /依赖 /框架变化。现有 Windows Controls binding 提供 buffered-paint API；原 renderer 先完成背景、图形与文字，再由 `EndBufferedPaint` 提交成功帧。SetWindowText、失效通知、layered attributes、布局与恢复路径保持原样。

独立私有 desktop 的真实 production update 路径曾捕获同边界下“可读字形→全白→字形返回”；changing 三次均RED，constant /update-only亦RED，idle /reconcile-only通过。稳定字形 anchor 排除正常数值变化作为该失败解释；单变量 buffered-paint 后 changing /constant /update-only /idle 均无缺字形帧。完整首轮失败、最小化对照、像素和日志保存在 [candidate handoff](E:/RIIR/TrafficMonitor-rs-notes/fix03-taskbar-flicker-candidate-20261025.md)，不覆盖旧失败或把私有 client DC 栅格当实际屏幕 /DWM呈现。

原保存检查为 taskbar_display **51 passed** ＋ taskbar_appearance_native **5 passed**；首轮 strict Clippy 八项 test-only style findings 已修正且失败 log 保留。test-only清理后的最终 fmt、精确两目标 strict Clippy 通过，两条 constant /changing temporal 回归再次 **2 passed /49 filtered**。两份独立产品 [Spec](E:/RIIR/TrafficMonitor-rs-notes/fix03-taskbar-flicker-spec-review-68c287b-20261025.md) / [Standards](E:/RIIR/TrafficMonitor-rs-notes/fix03-taskbar-flicker-standards-review-68c287b-20261025.md) 均 PASS /0 findings，限定固定 `f5dcbde...68c287b` 范围；没有完整 suite /all-target 通过声明。

合并者核准 [candidate inventory](E:/RIIR/TrafficMonitor-rs-notes/fix03-taskbar-flicker-firstloop-20261025/candidate-inventory.json) SHA256 `B0FE95E6DD5E142A1D81DD90648C029104E45D89AE0EBC90B84A55EEF4F00B1B` 及全部48项 size/SHA256；候选 /作者工作副本的两个 Git blob 相等：taskbar `e936899df6683de983e2651fd1e8988f67784896`、test `b746562d4d935ff3f1333a1524e032a2ab7f2c31`。Spec /Standards 报告 SHA256 分别为 `5A74AC1B7CDFFBC78C27B0E005F6B4268620F4CC852278B135E6BAF6EB374265` / `E204EFA049B841A0FE3106B48C7AC97A655BDDA0EE2C92495661A6AA9639C30E`。

根另以该 committed source 构建 main app＋skin_desktop_probe，保存 [build result](E:/RIIR/TrafficMonitor-rs-notes/fix03-taskbar-flicker-build-68c287b-20261025/result.json) 的 BuildExit0 与 [Cargo JSON](E:/RIIR/TrafficMonitor-rs-notes/fix03-taskbar-flicker-build-68c287b-20261025/build.jsonl) 的两个 executable /build-finished success。incremental1 /jobs2，复用E盘串行target；result /JSON /stderr SHA256分别为 `756C260C33D160410076FD064C218267E446F9943A868714E50D2AD10CD093D2` / `BD5B72C2B7EEDE55BD72CDE399B97DACDDFE5C2850B1481F653EEE8A9F2DCBEF` / `5BE72139999F9EB9D033A01F9E3879C2DF8DB8A48783DA866B2C0D689D9DA020`。candidate inventory 中 ApplicationBuilt=false 属作者冻结时点，后续根构建单独保留；此处不提前声称冻结应用包身份或新包实际运行。

**实际屏幕 /DWM及用户所见文字闪烁是否消除仍待协调验证。** 本次只接受已双审的代码、私有RED→GREEN及上述精确范围检查；03仍 **in-progress、原六AC全未勾**，Status /依赖及 **35/56（原主线31/48）** 不变。[此前SAB实际宽度通过与人报闪烁限定](03-sab-width-and-open-flicker.md)、原PASS /raw /hash保持原样。原生Win11满栏仍deferred /未完成，无Explorer DLL；不新增验收门槛。

本次合并者仅 Git /保存源码和日志 /hash检查及MD记证，没有重复 Cargo /test /native /GUI /进程查询 /系统操作。
