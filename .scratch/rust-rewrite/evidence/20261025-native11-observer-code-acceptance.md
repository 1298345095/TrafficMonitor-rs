# 34：Native observer 三条 PowerShell 路径合流

2026-10-25，专属 merger 从 clean `1204b5c5f66dcae67eaabbfcc0c97bb2cf76a8d9` ff-only 接受 `deab608ed99592ab0b6460518b7161f4d8e87343`。该 merge 保留 canonical 已接受 core/docs 与 35 code-only claim；observer authored fix 为 `29161c717b9f7efe7b07b70f612a652bd85e2b59`，原候选为 `87768a5ae445eb2f96c69a900daf6ac431770a15`。对合前 canonical 的完整差异仅 `scripts/smoke-taskbar.ps1`、`tests/taskbar-observer-native.ps1`、`tests/taskbar-observer-occupied.ps1`，+337/-37；三文件在 29161c7 与 deab608 间无差异，作者 final 工作树 clean。

**这里只接受 observer 策略及准备工具，生产 Native11 当前桌面 app smoke 尚未启动。** 先前 96px Bridge 实验仍是独立空闲几何证据。34 六 AC 全未勾、Blocked by 03/05、35 code-only claim、其他票状态和 35/56 resolved（原主线 31/48）保持；没有 35 WIP 或 36 claim 进入本次合流。

## 原发现与窄闭环

merger 逐份读取外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket34-native-observer-{spec-review,spec-addendum,standards-review,spec-closure,standards-closure}-20261025.md`：原 Spec FAIL 的 classic priority P2、独立 integration addendum FAIL 的 native second-instance refusal P2 均保留，原 Standards PASS 不改。两份最终 closure 均 PASS / 0 actionable findings。

- 先确认 active actual classic list，再进行会拒绝重复 Bridge 的 native lookup；有 active classic 时无关 Bridge 不使观察失败。hidden-list native duplicate 仍拒绝，missing-list+native Bridge 明确歧义拒绝，与 core42 一致。
- native pre-reservation refusal 仅接受 core 的 exact 中/英文 public taskbar diagnostic line，且必须没有 direct/nested owned view、surface HWND/PID/DPI/rect 不变、startup backend/surface/process generation 与 root rect 不变、同 shell positive DPI/right-edge full-height 预预约形状成立。不能以任意 `occupied` 文本接受 native 失败；classic 路径保持自身 policy。
- private priority RED 是 owned non-input desktop 上 duplicate Bridge 先于 classic priority 被拒的真实 helper 回归。refusal RED **只是缺少 policy function**；GREEN 从 immutable core42 Git 对象抽取真实 error literal、desktop propagation 和 English resource 后做 source/text replay，不是实际应用拒绝 RED→GREEN，未执行 core/app/smoke。

Spec closure SHA256 `9A86E7B2FB02CDD561D0F0CADBD9A112189B567B1645C9C3C8C1338FB5F37B65`；Standards closure SHA256 `76936B4BDFFAA82E27490CC8EFE7931A06A1B340AC683448FA753A3ABF747D82`；原 integration addendum SHA256 `A72B160F9932FC789CAB33BFA6C8AD721E9C8E64CEBA9BF96987EB58DE72EBF7`。

## 精确文件与已有验证

`E:/RIIR/TrafficMonitor-rs-notes/ticket34-native-observer-v2-handoff-deab608-20261025.md` 及 v2 manifest 固定源码、handoff、delta patch、全部七份原测试/RED日志。manifest `ticket34-native-observer-v2-manifest-deab608-20261025.json` SHA256 `139D6E6CC0D1A0B25F5853D0FDBD0867901271262B57BD88908C04D80B4D256A`；merger 独立核对全部 12 项 size/hash。冻结 patch SHA256 `24E352F42C001979837FBFAAAD0A7513B070772932D56B8A09D40A6E9BC3E321` 对应 CRLF 文件；Git LF 输出 SHA256 为 `E4D290DE5F56C63D3DCB292FB78352B063E165C8B4BE9208C755226A8EBEB805`，CRLF→LF 后逐字等于 exact877→291三路径 delta，不冒称 raw bytes 相同。

作者最终日志已核：两项正向 native geometry、11 geometry refusal、7 private native/classic discovery fixture；actual core42 source/text provenance 的双语 refusal replay 和 10 negatives；既有 9 private startup cases；run01/02 bilingual replay 的 145 brackets（142 numeric / 1 sampling / 2 races）及 mismatch rejection。run03 捕获的 367px 宽度仍为 `not_exercised`，不因 observer 修改改为通知区变化通过。全部旧报告/manifest/RED/raw 保留。

根针对 exact deab608 仅独立执行两个 selected checks，均 exit0，未运行 ordinary smoke。`native34-observer-deab608-root-result.json` SHA256 `CBF9A36A23163CA1458DB86A069E664761BD75B80CDE5EE43073A9A2291FFBC0`；merger 独立重算两 log：native private `A08AAC7D17E662C94CAE7C31A61EDF4B406AC6571CC3E8B58AA2305860B16C09`、occupied source/text replay `E382F1F3EFF95C04179116CA517A5A0D890A222F713059D6C83CC4501F9F3054`，与 result 及作者对应 log hash 均相同。

merger 核过 core42→deab608 的**全部非 Markdown差异恰为上述三 PS 路径**，Rust/Cargo/build/examples/resources/AGENTS 输入不变。因此继承[core42 的精确 100 harness / 503 passed / 0 failed / 7 ignored 全门禁](20261025-native11-core-code-acceptance.md)，不重复 Cargo build/test。冻结正常 main/skin wrapper 仍是 `E:/RIIR/TrafficMonitor-rs-notes/native34-app-42c5eb0-20261025-v2/`，BuildID `0.1.0-42c5eb01aa5d-1792944310056`；当前文档/observer HEAD 不能冒称新的 EXE 编译身份。

根另行准备仅 smoke script/manifest 的 overlay 来引用该 core42 冻结包，不因 PS 合流重建或复制 EXE。本次 merger 只做 FF、hash/Git/原报告日志阅读及 Markdown 收尾，无新 test/build/private-native/current-desktop/UI/鼠标/Explorer/SCM/service/UAC/网络/cleanup；actual first Native11 app smoke 由根另协调用户时段，不因本收据自动执行。源文本/同步 metadata replay 不是原子 shell 状态保证或 full-row/widgets/center/menu/hit-test/recovery 证据，03/34 的原 AC 缺口保持。
