# 34: Windows 11 原生任务栏

**What to build:** Windows 11 用户在原生任务栏使用已有监控，系统布局、小组件或任务栏占用变化时保持可见并自动恢复。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-24 按用户扩展的先行编码许可认领：05已resolved，03恢复 /DPI相关代码已实现并经独立双审，正式03通知区宽度条件保持。33的classic代码就绪性已独立双审并合入，但未取得Native10实机证据。本票只先推进Native11真实宿主差异；固定原版对XAML按钮区未预约且已知满栏重叠，不能原样复制后宣称通过。原六AC /Blocked by不改，当前StartAllBack不冒充Native11实机，31/49保持。只读来源见外部 `E:/RIIR/TrafficMonitor-rs-notes/ticket33-34-native-taskbar-source-map.md`，实际系统时段 /配置改变另行协调。

## 验收条件

**准备进度：** [只读宿主观察工具及证据边界](../evidence/34-native11-observer-preparation.md)保留准备历史；NativeLease core/observer已合入，run03在明确版本/布局完成基础嵌入与菜单，只有[记录环境的AC1](../evidence/20261025-native11-app-run03-ac1.md)通过，AC2–6仍open。Blocked by及35/56（主线31/48）不变，工具/基础smoke不能替代布局变化与重建验收。

- [x] 在明确记录版本的 Windows 11 x64 原生主屏横向任务栏完成嵌入与已有菜单操作。
- [ ] 对照基准处理居中/靠左、相关小组件和任务栏按钮占用变化，监控区域不以持续重叠或裁切交付。
- [ ] 在实际支持环境中任务栏重建后 5 秒内恢复，普通权限基础功能继续工作。
- [ ] 无法满足的布局或版本明确记录，不宣称所有未来 Windows 版本均已兼容，不用托盘回退充当成功。
- [ ] 新增路径使用已有附着状态和诊断，不破坏当前 StartAllBack 与已实现 Windows 10 路径。
- [ ] 保留支持版本、布局变化与逐次重建耗时的实机证据。

## Comments

2026-10-24：45bd只读观察准备随已审e92组合ff-only合入；原partial计数P2修正、两轴closure及8项离线记录保留，组合门禁见[42/34/49 merger收据](../evidence/42-34-49-combined-merger-review.md)。工具default-off、真实probe未执行，Native11嵌入尚未实现；本票六AC、Blocked by及in-progress保持，不能把组合95 harness /415 passed当Native11实机支持，31/55不增。

2026-10-25：上述“真实probe未执行”为准备时点历史。用户禁用SAB任务栏增强并重启后，旧只读capture暴露同HWND的Win32/UIA坐标不一致；旧raw及截图原样保留。独立双审PASS0的UIA worker PMv2修正 `9166abab433c1bbb2a16044c49efa7b5cbd659b0` 已由专属merger ff-only合入，四条observer Rust路径+214/-2，16项包hash及RED→GREEN实际UIA10项、strict bin Clippy/正常build原log已核。根已执行一次授权冻结包只读capture，exit0/observed、两侧verified true、同HWND物理root `(0,1528)-(2560,1600)`；见[窄合流及观察收据](../evidence/20261025-native11-uia-dpi-acceptance.md)。Explorer仍有SAB DLL加载，不宣称未注入/卸载；原版随后由用户关闭、根只读确认0进程。工具修正与观察不完成Native11嵌入/预约/占用变化/菜单/恢复，原六AC仍全部未勾、Blocked by03/05及in-progress、35/56（主线31/48）均不变；未合另行准备实验，未重跑全suite/build或执行新桌面/几何/系统动作。

2026-10-25后续：用户明确答复“现在执行”后，根仅运行一次已双审closure的冻结v2 Bridge外部实验；原Spec两P2/Standards PASS及v2两轴PASS0链保留。exit0、hold4015ms/total4137ms，同代Bridge left0→96、width2560→2464、right2560固定，finally恢复0..2560并verified，TrayNotify2092..2560不变。保存的五阶段PNG及七项inventory均已核，空闲布局中左侧空白/按钮右移而托盘时钟完整，见[实际实验与限定](../evidence/20261025-native11-bridge-experiment.md)。此必要正向证据只支持继续实现最窄NativeLease，不证明满栏/hit-test/menu/widgets/center/recovery；Native11嵌入尚未实现，实际实现已另派独立树并须交付前合最新canonical。六AC/Blocked by03/05/in-progress及35/56（主线31/48）不变；session已结束、用户可继续用电脑、未授权自动重试。本次仅docs，无生产hunk/build/test或新实机动作。

2026-10-25 core代码接受：专属merger从clean407677e ff-only合入精确受测 `42c5eb01aa5d7b381230fac634ebeac343eec184`，NativeLease的measured view/ranking预约、classic优先/歧义拒绝、generation-safe恢复现已实现；前述“嵌入尚未实现”为当时历史。原Spec missing-list P2及Standards duplication heuristic均在8c双审closure关闭，42仅UIA私有fixture lint follow-up亦两轴PASS0。根四phase全0，merger逐行FIFO重汇100 outer harness/503 passed/0 failed/7 ignored/510 announced，四冻结EXE/PDB与compiler BuildID已核；见[core代码合流收据](../evidence/20261025-native11-core-code-acceptance.md)。原8cClippy101/未跑suite-build、三RED、首包装regex失败及所有旧raw保留。另行PS observer未合，实际生产Native11桌面验证尚未开始，旧96px实验不是该生产验收；六AC仍全未勾、Blocked by03/05/in-progress及35/56（主线31/48）不变。本次merger不重build/test/native/UI/系统操作、不清理分支。

2026-10-25 observer准备接受：专属merger从clean1204b5c ff-only合入 `deab608ed99592ab0b6460518b7161f4d8e87343`，仅三PS路径；原classic priority P2与integration refusal P2各由窄双审PASS0关闭。12项manifest hash/原log及根两个selected checks均已核；refusal RED为缺policy function，GREEN为实际core42 source/text replay，不是实际app拒绝红绿。全部编译输入等core42，继承503-pass全门禁及原42冻结main/wrapper身份，无Cargo重跑；见[observer窄合流收据](../evidence/20261025-native11-observer-code-acceptance.md)。旧bilingual145/run03宽367 not_exercised/原失败均保留；actual first Native11 app smoke尚未launch，只有此前96px几何实验。原六AC/Blocked by03/05/in-progress、35 code-only claim及35/56（主线31/48）不变；本次无新实机/测试/build/系统动作。

2026-10-25 first actual app run01失败：用户另行批准时段后根只执行一次冻结42 wrapper/deab observer，普通权限PID18184，startup诊断READY后产品因same-shell direct `TrayDummySearchControl`（HWND0x1011a，rect0,1528..0,1528，宽高均零但visible）被unknown visible child guard拒绝。流水线确认discover/exclusive先于owned view创建/Bridge写入，未嵌入；observer exit1，没有occupied/menu/pixel/full-row/二十色块步骤。app日志normal_exit ok、根确认PIDgone，postexit9166只读probe exit0/observed同root/Bridge原矩形，selected15paths/2Run before-after相同；13项raw inventory已核。见[失败及退出限定](../evidence/20261025-native11-first-app-run01-failure.md)。旧“尚未launch”为当时历史，503代码gate仍保留但不替代此次失败；六AC/Blocked by/in-progress、35 code-only claim及35/56（主线31/48）不变。已另派具体窄修正待RED/负例/独立双审，本次未合代码；session结束用户可继续用电脑，没有自动重试许可。

2026-10-25 placeholder窄修正已接受：专属merger从clean79eed45 ff-only合入 `f032c3fcb25c3982ef6672aae4094dbd713ee695`，两Rust文件+115/-2，与两轴PASS0的1914 reviewed blobs完全相同。只允许same-host direct精确TrayDummySearchControl且宽高均零，foreignPID/有任一非零extent/未知class guard保留。genuine private RED→3GREEN/既有guard及根fmt/strict all-target Clippy/完整taskbar33/normal main+wrapper build均核，四冻结EXE/PDB及compilerID已核；见[窄修正收据](../evidence/20261025-native11-placeholder-code-acceptance.md)。本轮不是新fullCargo suite，旧42的503门禁保持历史、不加总或冒称当前f032fullgate。原run01仍失败，真实retry未授权/未执行；六AC/Blocked by/in-progress、35claim及35/56（主线31/48）不变。35作者将吸收已审修正再freeze，未合其WIP/认领36；本次无新build/test/native/实机/cleanup。

2026-10-25 run02另获用户批准后只执行一次f032/deab：main31296实际native root-child526998初始view0..372、Bridge372..2560，11ms双序metadata稳定/rankingnull；这只是短时Win32附着预约正向部分证据。递归child32056正确拒绝pre-reserved Bridge且无owned view，但surface same-rect在left变化处失败，main/child reports均failed、observer1；child AFTER rect未保存，不补值/不归因其改Bridge。main原log另记LayoutChanged/view.right371且startup文本Sampling，支持measurement/order竞态假设、不证明独占原因或Sampling因果。未到numeric-ready/watch/二十色块/menu/PNG/鼠标；见[run02部分与失败收据](../evidence/20261025-native11-app-run02-partial-failure.md)。两normal_exit ok/mainDetachRestored/两PIDgone、postexit原fullroot/Bridge及selected15paths/2Run不变、21raw hashes已核。根结束session告知用户resume/no自动重试；独立PS observer诊断中、未指定Rust新修正。六AC/Blocked by/in-progress/35claim与35/56（主线31/48）不变；本次仅docs，不合35WIP/认领36。

2026-10-25 startup observer接受：专属merger从clean6ddd1fc ff-only合入 `cdbe441138c1ab783d827f35d5a1db988e92ba71`，四PS+122/-18，与两轴PASS0的6357文本相同；24项manifest及根两replay哈希匹配。既有3个1100ms numeric brackets加完整view无Sampling/stable geometry/reset，移到baseline/recursive occupied前且deadline不变；严格sameRect保持并在throw前保存expected/actual/context/HWND/PID/DPI。12private startup/actual command-order controlled replay/assertion-catch replay及既有native/refusal/145bilingual/367width均PASS，见[startup窄合流](../evidence/20261025-native11-startup-observer-acceptance.md)。controlled371不是actual run02缺失After，旧raw与失败全保留，未来ownerlayout未冻结；35 regex/anchor工作不混入。Rust输入仍f032/frozenID，继承33 scoped gate、旧503仍历史，不build/Cargo重跑。真实run03尚无新授权/未执行；六AC/依赖/35claim/35of56（主线31/48）保持，本次merger无测试/native/系统操作或cleanup。

2026-10-25 run03另获授权并实际通过：普通权限production f032/observercdbe，main30596/root-child8194342 view0..371、Bridge371..2560，numeric/stable启动后occupied17836正确拒绝且不改surface，两report passed/exit0；actual context menu/Open40001/Exit40002、readable独立PNG、fullroot restore/childremoved/PIDgone及preservation通过。21raw hashes与独立saved-evidence audit均已核，按[run03收据](../evidence/20261025-native11-app-run03-ac1.md)只勾AC1，限Win11x64 build26200.9457/主屏横向左对齐/DPI144；SAB增强禁用但DLL仍加载，不宣称未注入/增强SAB复验。20s watch是sampled geometry，notification仍unknown/单468；没有布局压力/widgets/center/rebuild≤5s/physical clicks或双屏结果，AC2–6仍open、in-progress/Blocked by/35claim/35of56（主线31/48）不变。run01/02保持失败且raw不改；session已结束用户可用电脑，本次仅docs，无35合流/36claim或新live动作。

2026-10-25 fresh授权occupancy run01执行20a一次，runtime passed/coordinator0但overall PARTIAL，notification468×4/not_exercised。27raw hashes、fixtures create/steady/remove、main33916/child37900 exit0/PIDgone/12fixture HWNDgone、fullroot Bridge restore及selected preservation均核，见[实际压力PARTIAL收据](../evidence/20261025-native34-36-occupancy-partial.md)。五原PNG四metrics完整可读、TM occ压力出现，但reserved phase0/steady/final右侧应用与notification在x≈2092附近交错，phase2有transitional重叠；没有unreserved control、原因/持续时间未知，不归因Rust或OS，不记clean occupancy PASS。AC1保留，AC2保持open并有actual visual crowding诊断待办，alignment/widgets仍未测；samehost内owned view两次Recovered不是Explorer重建/≤5s证明。03通知宽度及35/36实际matrix不变、35/56（主线31/48）不变。session结束用户可用电脑，无自动retry许可；仅docs，无新source/build/test/query/cleanup。

2026-10-25 boundary-control v1 fresh授权执行一次但mechanics failed_or_incomplete：WITHOUT三帧完成，WITH/AFTER缺失；raw-string image路径表示比较失败，early controller未就绪导致app_cleanup失败，finally active-log hash IOException遮蔽primary于工具stdout。根DriverExit null/driver.log空，operator qualification非rawstdout替代；见[失败与manual normal cleanup收据](../evidence/20261025-native34-boundary-control-v1-failure.md)。根另核samepath/hash/privateCLI后owned Exit40002令39304正常exit0，后置PID/12fixture HWND gone/root+Bridge fullrestore已核，原receipt app_exited=false保留原时点、不改PASS；18stable artifact hashes/selected preservationtrue。没有paired-control verdict或app/tray/XAML因果，旧crowding仍未解；AC/状态/计数35/56（主线31/48）不变。session结束无retry许可；helper v2离线修正/双closure再另协调，本提交无sourcefix/build/test/nativequery/cleanup。

2026-10-25 boundary-control v2 run02：用户离开期间免重复方便时段询问的有限普通测试授权下，冻结双closure/wrapper-binding PASS packet执行一次，mechanics/driver exit0、preservation与正常cleanup通过。24stable+17inner hashes及九原图已核，见[v2 run02收据](../evidence/20261025-native34-boundary-control-v2-run02.md)。固定12fixture的WITHOUT/AFTER各三帧边界干净，WITH三帧右侧应用/通知交错；WITH1 CPU/Memory空白，2/3完整。独立agent_vision（非human）判定本session whole-app presence association/定性RED；原raw pending_HITL未改，visible Floating等仍属处理条件，不能隔离reservation-only或证明根因。main38072正常exit0、driver11528及fixtures gone、fullroot恢复。旧失败/partial保留，AC1保留、AC2及其余AC open、03宽度/35–36matrix/依赖/状态/35/56（主线31/48）不变；本提交docs only，无新live动作或产品修复。

2026-10-25 v3最小化比较见[收据](../evidence/20261025-native34-boundary-v3-minimization.md)：同20a app、两模式floating hidden、仅taskbar_visible不同。run03/on三WITH帧四metrics完整但右侧应用/通知交错，六control帧干净；run04/off九帧均干净。独立agent_vision、非human，原pending_HITL不改。症状在visible floating移除后保留，关联收窄到taskbar-enabled path，不证明reservation-only或根因；off不是显示/托盘回退验收。两run mechanics/normalexit0/preservation/12fixture清理/fullroot恢复通过，23+23stable/17+17inner hashes已核。AC2及其他剩余AC不勾，AC1/03宽度/35–36实际matrix/Progress/依赖/35/56（主线31/48）不变；旧raw保留，本提交仅docs，无新runtime/desktop/build/test动作。
2026-10-25 [Run05/V4只读metadata收据](../evidence/20261025-native34-boundary-run05-metadata.md)：mechanics/normalexit/preservation/cleanup通过，六controls干净、三WITH交错且四metrics可读；raw pending_HITL/human=false不改。Bridge client2560→2189→2560/right2560，唯一InputSite child始终零extent，仅origin0→371→0，无positive-area content HWND。所有观测PMv2/DPI144，own-context未重复，不是dual equality。H1预测未观察/simpleH3不支持/H2未证，不能resize零child或确定根因/修复；AC2等剩余验收仍open，计数/依赖不变。下一geometry-only仍准备，未冻结/执行，本提交仅docs及保存证据读取。
2026-10-25 用户接受路线选项1：先完成StartAllBack首个预览版、继续其余票，再处理本票原生Win11满栏适配。普通桌面主程序＋可选采集服务两Rust进程不变，未批准Explorer DLL；本票in-progress/AC1既有限定与AC2–6 open、Blocked by、最终原生目标及Run06/07失败/恢复证据全部保留，35/56（主线31/48）不变。用户已返回，away免询方便时段授权结束；根请用户自行启用主屏横向SAB增强、保持150%，遇注销或Explorer重启提示停止，尚不记录系统已改/重新验证。见[路线选项1](E:/RIIR/TrafficMonitor-rs-notes/native34-next-route-options-20261025.md)和spec执行顺序确认。本提交仅docs，无source/build/test/native/UI/system动作。
2026-10-25 路线checkpoint补充：用户报告SAB enabled选择需要注销后应用，当前仅pending application。根请其保存工作并等待durable docs checkpoint后自行注销/登录；尚未取得classic-host观察/新login测试结论，代理没有注销授权或操作。待用户登录后返回确认，再另行准备观察；原AC/计数不变。


2026-12-04：补充[原生背景与布局记录](../../native-taskbar-backdrop/issues/01-preserve-native-backdrop.md)中的混合 DPI 双屏验收。修复副屏被前景原生桥覆盖、但仍带 WS_VISIBLE 的兼容列表误选问题；正式包 `0a92ad1` 在 VM build 26300.9974 完成主屏 1920×1200/150%、副屏 1600×1200/100% 的设置往返、断开回退和同设备重连恢复，同一应用进程正常退出。背景取样、唯一监控/排行和无按钮重叠通过，原拓扑及 8 个用户文件已恢复。该结论补充此前多屏未测的范围，不替代本票其余未完成场景。
