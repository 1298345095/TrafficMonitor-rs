# 36：方向/隐藏保留代码合流，原AC1–3受控证据通过

2026-10-25，专属merger在根明确GO后从clean `2c6194d91bdf1d34e26cf5a9a287e09b27a2f74a` ff-only接受 `20a3f32616616b9eb5811f9e7857c08f14b3c397`，链为62f263b→2a891e2→20a3f32。10路径/+1472/-173，零merger手工hunk。Cargo/lock/build/app.manifest/AGENTS未变；末次20a相对2a只把Classic成功路径的单个ShowWindow调用换为 `show_owned(true)`，另加98行ranking recovery regression，没有其他production/API/script/resource变化。

按独立Spec closure的原AC映射，只勾1–3：记录适用矩阵与controlled axis/render/hit/hide/reveal行为；4–6仍open。36继续ready-for-agent/in-progress、Blocked by35不改，resolved仍35/56（主线31/48）。没有实际orientation/auto-hide/vertical XAML、物理DPI/副屏组合或版本兼容性PASS；旧34 f032主屏结果不是35/36当前实机验证。

## 代码与双审闭环

shared Axis/MeasuredLayout使预约、paint/graph和hit使用同一measured RECT；classic按主轴尾部、known native full-root bridge按头部保留，ranking沿同轴相邻。保存的内容排列不被shell方向覆盖；归一化到当前parent origin的strip证明保留同代纯translation/hide-show，PID/birth/ancestry/size/DPI/live-witness和35 failed-release保护继续适用。未知root/device role、foreign edits与不足空间保持拒绝或pending，不强制shell显示或创建overlay。

原62 Spec FAIL三P2（numeric fit、saved-host DPI proof、current device role）及Standards FAIL同DPI P2完整保留。2a Spec closure PASS关闭三项；2a Standards closure关闭DPI但新报Classic fit recovery后ranking仍hidden。20a只改shared owned-show调用，genuine RED→GREEN验证已有view/ranking HWND保留、两者重新visible、ranking click dispatch WPARAM(2)、guarded detach恢复及销毁。两最终narrow closure均PASS0，merger逐份读取，原FAIL与所有中间closure不覆盖。

最终Spec `ticket36-spec-final-closure-20a3f32-20261025.md` SHA256 `D5D873F7F017C2BBAA7288B7861BA0C46016E60E27A6EA1A7A67AE96E7E864FB`；Standards同pattern SHA256 `2BA9B7FE697FF360EBB55C4C3CBE97CC45F0C94B469D826AC6EFF17D8EDB5786`，目录为 `E:/RIIR/TrafficMonitor-rs-notes/`。

## 不可变证据与分开的两轮根gate

preflight已核原62/2a两份269-input Git proof及22+16原log size/hash；final `ticket36-ranking-final-source-proof.json` SHA256 `19A0D4CD95B04C739370501DCF7F7EDC2F9BB6D6DAE328654945F7842325B87A` 的269 Git blobs/作者raw SHA逐项匹配，作者20a clean。`ticket36-ranking-final-log-hashes.json` SHA256 `02F1123E21955C810A00C6DDD4606D72B713F8637208226CB5BC38CA08A0C581`内5日志全匹配；final handoff SHA256 `C27320AA5F17A811710CFCD02A1B175ED59FA718936C9F13609B116C6989F5C2`。

根两轮均使用incremental1/jobs2/固定E盘cache49。merger独立核对每轮四phase/log hash全部exit0，并从raw按case-sensitive outer Running/result FIFO与announced FIFO重汇，逐项比较所有root summary rows：

| 精确源码与范围 | 独立结果 | raw tests SHA256 |
| --- | --- | --- |
| 2a891e2：fmt/strict locked-offline all-target Clippy/完整all-target serial tests/normal main+3examples build | 102 outer /533 passed /0 failed /7 ignored /540 announced | `AC95E8FCA0D1CF20BEA3D8AD9B6A68070D4D4CF908F5F009FBAA911DB271AD9C` |
| 20a3f32：fmt/strict locked-offline all-target Clippy/完整taskbar_display serial target/normal main+skin,observe,ranking examples build | 1 outer /49 passed /0 failed /0 ignored /49 announced | `C6D77B5A9935E7C17DA81CB53C476793A264BA7361302FA57EE36D938619CF02` |

独立逐行结果：`ticket36-2a891e2-root-merger-summary.json` SHA256 `07CFE488806AF56282AB3E6891E58FDEF09E95E08BFF00E58634703CE8A71DEC`；`ticket36-20a3f32-scoped-root-merger-summary.json` SHA256 `9071998B6DA716210D1D604781BC50C5A0A7309FB684100F055AE794E2BE5AA8`。533属于2a baseline，**不是exact20a fullsuite**；不与49加总。最后只有一处visibility调用及针对性test变化，未为此重复全suite；最终root scoped result SHA256 `D21F2B6490450D2E3AC3B8BAD6C4A12517CCA14B9D9F84DB68B498EF71A1D593`。

## 保留的反证及原AC边界

原62横向pixel-equality失败保留、原因未知；unchanged-source isolated与完整5renderer两次有界复查通过，2a root全gate第846行该test亦通过，都不证明原失败根因或把它称作既有flakiness。修正期layered-child creation两次error0与早期ABI compile失败均是setup-blocked、原因未证实；genuine host-DPI144 resolver RED/2GREEN使用regular owned child加真实lease/geometry，验证public resolve_root，不能冒称该unit覆盖layered public attach；另有integration suite覆盖附着。

| 原AC | 本次映射 |
| --- | --- |
| 1 | [适用矩阵](36-code-readiness.md)与固定来源/目标能力限定已记录；native四边功能是否在本机暴露仍unknown，不以build号推定。 |
| 2 | 受控classic/native vertical extent、排列/文字/measured hits、numeric-fit拒绝及保存排列/方向返回通过。 |
| 3 | private parent translation/hide-show/隐藏时更新与恢复、view/ranking visibility/message routing通过；限定机制证据，不描述为真实Explorer边缘唤出/动画像素。 |
| 4–6 | 实际≤5s重建时序、真实Windows/SAB版本/layout matrix、vertical-DPI/secondary组合记录尚缺，均未勾。 |

本次merger仅FF、Git/hash/原报告日志读取、独立汇总及MD/checkbox更新；无新build/test/private-native/live topology/UI/Explorer/系统设置/SCM/service/UAC/网络/cleanup/branch删除。根另行冻结精确20a root输出包；本收据不冒称已有物理运行结果或新EXE身份。旧35/36及Native34失败与验收资格均保留。
