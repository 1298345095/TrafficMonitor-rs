# 32：外观与图形代码合流限定

2026-10-24。专属merger在唯一canonical写锁下，从clean **`59791b35c59afa4b9c9279402943f8e5359fcfdf`** ff-only合入clean作者final **`de2607ebf6a8a22c9a2f27afd11d79c996a418ff`**。受审/受测源码为 **`2a0a91861b5657923c0315f424581875b02ee16b`**；2a→de只增加候选Markdown证据，所有非Markdown对象相同。

**本次仅代码合流，不正式关闭32。** 32仍in-progress，六项原AC未勾、Blocked by03/05不改；03实际通知区宽度、后续真实OS主题/DPI/图形/恢复视觉仍未验。49仍pending待根另行认领，31/49（原主线31/48）不增。10工具、42及34 probe未在本次合流，不新增前沿或测试门槛。

## 固定身份与独立关闭链

- 合前root/作者均clean，59791是de祖先。2a/de的`src`树均为`1cb2ba475b3688b09e8e44acd8228398a24682ac`，`tests`树均为`5e812ae563adebc84b90c1d0d9d73c1aab02fb2b`；独立重算1,083个tracked非MD对象，SHA256 **`7F67898A0F52F1FA833F7511D7C33B3BF7CBE7570E451D392048DA888AE7F4A4`**，与修复manifest及独立closure一致。
- 原Spec有三项P2：进程左对齐标签/数值重叠、混合列长进程名挤掉普通数值、短导入颜色串缺槽未按Lite回退。修复分别分离名称/数值矩形、排除运行时名称对共享标签列的影响、按当前颜色/四预设上下文逐槽回退；三条真实pixel/import RED→GREEN、原73+1及初候选均保留，详见[作者候选证据](32-taskbar-appearance.md)。
- 最终Spec closure为三P2关闭/PASS0；Standards初审及窄closure均PASS0。最终独立审查者与作者/前置研究者分离。本merger只核身份/关闭链，不替代这两轴代码审查。

| `E:/RIIR/TrafficMonitor-rs-notes/`外部原件 | SHA256 |
| --- | --- |
| `ticket32-spec-review.md` | `81264BDBB02FF4099790B244CF3037EB355EFA9C8AF53FC643FF9EEA7D14035B` |
| `ticket32-standards-review.md` | `8CFF10AE9E1B02A0FAE86CCCF5BEFCA87CE4F38225EC91EE8E8F0BF665C0DCFB` |
| `ticket32-spec-closure.md` | `CB4AEEF49B7C1EE7F7964A40AE0E5E14EB92832A0ABF606EE8C34F6ECD61877B` |
| `ticket32-standards-closure.md` | `18DBF04BC408D32CCB556419F4EB186A17A2057DBE3F0CCD441BD26D225D350E` |
| `ticket32-appearance/review-fix-manifest.json` | `126F8978087F774401F3A510EC4A0380FF30ABA666F721B029D0A52DA15D8C02` |

merger逐件核新manifest九份原件及初manifest五份原件的bytes/hash，全部一致。初10 harness/73 pass与追加布局1 pass不改写；三RED后必要修复6 harness/56 pass、strict all-target Clippy/fmt0保留原范围，不冒称作者已跑完整gate。原颜色顺序研究map SHA`02CE8301…3B9A4F0`保持；单独更正addendum SHA`A2DD757B…E8A553C`明确Lite total在frequency前、frequency ordinal7/offset14、15及缺today槽的预设回退，均亲核，未覆盖原研究。

## 根唯一完整门禁与原始重汇

根在精确de/2a上执行fmt、locked/offline strict all-target Clippy及串行all-target tests，E盘target `E:/RIIR/TrafficMonitor-rs-notes/build-ticket32-target`、incremental0、默认dev/test debug2。result记录fmt0/strict_clippy0/test_exit0/tree_unchanged=true。本次merger只读原log，不重复build或suite。

独立按FIFO匹配stdout/stderr可交错的`Running`/`test result`，**88 outer harness /356 passed /0 failed /7 ignored**；88条Running与88结果全部匹配，无剩余，独立announced总数**363=356+7**，逐项与根summary一致。

| `E:/RIIR/TrafficMonitor-rs-notes/ticket32-appearance/`原件 | SHA256 |
| --- | --- |
| `20-root-final-tests-de2607e.log` | `ACAE79C07649E7CE4FDF2391DB6F1E68CC18607C5B589D4B9ABB05ED39E90EE4` |
| `20-root-final-result.json` | `AE7943AC88F1C9DB5E9634429B8A893851689AC219F3A92DA3404B04A302F4E8` |
| `20-root-final-summary.json` | `4294B0CF8CA279C8F396C2AE6D732B94A660CE52B1A58E05CF9DFA1A8C392B92` |
| `20-root-final-clippy-de2607e.log` | `12542EA3C4137625367ADBFF9616351A2BDE80C8C3CBB40AE42E41E5895CDE2B` |
| `20-root-final-fmt-de2607e.log`（空文件） | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |

## 适用范围

已审代码涵盖字体/逐项色/标签/单位布局/对齐/预设/系统theme及图形、原生预览、16 retained值和native选择保护。文本/图形共享有效BaseSnapshot投影，0与gap区分；重绘不采样或新增publication，有界历史沿既有mailbox发布身份，仍可coalesce，不冒称完整原始采样序列。旧bit1024与共享nativeSI1000含义分开保留；TotalSpeed/TodayTraffic留49，不称已实现。

33 readiness引用的classic discovery、资源归属、reservation/cleanup及attach/update/reconcile API边界保留，但32确实修改font/paint/measure及相关taskbar/desktop源码；**不声称33旧四blob仍相同，也不据此声称Actual Native10支持或新的实际SAB/DPI/theme恢复通过**。私有非输入桌面、GDI内存DC及受控fixture仅证明对应代码行为，不能替代32 AC6与03未完实机条件。

ff后只运行fmt check及Git whitespace/hash/对象核对；没有新build、suite、native/UI/SCM、实际用户数据读写、系统主题/DPI/Explorer操作或缓存清理。原票状态、两轴原报告及所有raw保留。
