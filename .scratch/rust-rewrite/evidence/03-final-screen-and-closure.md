# 03：实际屏幕文字闪烁对照与原六AC闭票

2026-10-25，根授权依原票六项条件正式闭票。专属合并者从 clean `30fa47e23bcb3498c6b2e4747e08fd56aa29b1db` 核对累计证据及独立审计，确认父02已resolved、原六AC均有支持；本次仅MD记证，03置 **resolved**，总数 **36/56（原主线32/48）**。产品 /tests /Cargo /examples仍等于已双审的 `68c287b6cd9dfd500aaeef4148375b72df77218b`；无新测试、构建、native /UI /进程查询或系统操作。

## 本次实际屏幕结果

原件在 [OLD→FIXED run01](E:/RIIR/TrafficMonitor-rs-notes/taskbar-flicker-screen-68c287b-20261025-run01/coordinator.json)。同 classic SAB3.9.27 /150% /DPI144、root65818 /Explorer14812 /birth134374486462679193、parent65876，371×60 view 位于1822,1540..2193,1600；每帧身份 /几何 /时间前后括号稳定。两阶段初始三个private profile hashes相同。

| 实际阶段 | 源码 /BuildID | 样本与静态CPU标签ROI | 实际跨度 /采样start-gap median、max |
| --- | --- | --- | --- |
| OLD | 9a5c967 /0.1.0-9a5c967ddbb7-1792971497225 | 743帧；120 /145 /277 /685四帧CPU标签全白，其余91 dark pixels | 14971.9586ms；16.1455 /41.9241ms |
| FIXED | 68c287b /0.1.0-68c287b6cd9d-1792977397150 | 727帧全部91 dark pixels；0缺失 | 14991.2535ms；16.2701 /40.4962ms |

独立审计视读18张原帧：四组OLD缺失及相邻帧均为完整文字→仅Upload保留、其他文字变白→完整文字；FIXED的0 /120 /145 /277 /685 /726均完整可读。根另视读OLD119→120→121和FIXED120。prospective CPU标签crop排除变化数字；全1470帧hash /尺寸 /alpha /ROI统计及身份几何括号均经独立重算核准。用户直接回应第二段修复版：“**已看不到之前的闪烁**”，保存于 [human-observation.json](E:/RIIR/TrafficMonitor-rs-notes/fix03-screen-sequence-analysis-20261025/human-observation.json)，不虚构观察时长或回复时间。有限采样不能保证帧间或所有未来环境绝无闪烁；结合实际OLD复现、FIXED样本、用户确认和私有production-path RED→GREEN，接受本次修复。

两个helper /app均正常exit0，menu /Open、child removal及classic reservation恢复通过；OLD normal_exit早于FIXED startup，capture /storage errors为空。十五原路径及两个Run名称前后字节相同。事后保存的 [environment.json](E:/RIIR/TrafficMonitor-rs-notes/flicker-screen-after-session-20261025-01/environment.json) 记录同SAB /root /Explorer birth /DPI，buttons74..2193、notify367、无monitor进程及query DPI上下文恢复；本次合并者未另查现场。

## 原六AC逐项依据

| 原AC | 接受依据与范围 |
| --- | --- |
| 1 占用 /通知区 /缩放后可见可操作 | [实际SAB宽度收据](03-sab-width-and-open-flicker.md)：12按钮、367↔403px、独立403px像素；[121实际120→144成对像素](03-11-dpi-1216818c-v2-final.md)；本次实际文字闪烁对照与menu /Open。交互按其实际阶段记录，不声称占用期间物理点击。 |
| 2 新任务栏建立后5秒内恢复 | [首次原始观察](03-real-explorer-01.json)311ms；[恢复复测](03-resume-verification.md)248 /419ms。均从first-observed新root计时、名义25ms轮询，不声称精确系统创建时刻；首次整体Exit失败仍保留。 |
| 3 同内容 /菜单 /无重复窗 | 三次恢复事件child_count1，复测四指标、菜单 /打开入口有记录；本次同样保持嵌入及公共操作路径。 |
| 4 附着 /变化 /恢复 /失败日志和可算时间 | 原action /observer记录、DPI记录、当前原始帧UTC /monotonic括号、startup及精确build app日志保留。 |
| 5 反复变化后正常退出、记录版本步骤耗时 | 第二 /三次Explorer正常退出，DPI原handles exit0，本次两阶段正常退出 /恢复；DPI `buttons_exactly_match_baseline=false` 的绝对旧边界限定继续保留，不改成完全相等。 |
| 6 不通过 /约束保留、不降格托盘 | 首次整体失败、旧failed /partial、原raw `INCONCLUSIVE_PENDING_VISUAL_REVIEW` /unreviewed、统计classification及先前闪烁addendum均不改写；本次另记实际嵌入像素 /人证接受结论。 |

历史Explorer复测源码为2c14f862，首次失败自有身份；DPI为1216818c，宽度为9a5，本次FIXED为68c287b。它们不改称全部最新源码实机；已接受的私有恢复 /DPI及35 /36审查仍保留其范围。[代码接受收据](03-taskbar-flicker-code-acceptance.md)记录私有RED→GREEN、56项相关和最终2项temporal /精确两目标strict Clippy /fmt、产品两轴PASS0。此次screen [packet Spec](E:/RIIR/TrafficMonitor-rs-notes/fix03-screen-packet-spec-review-20261025.md) /[Standards](E:/RIIR/TrafficMonitor-rs-notes/fix03-screen-packet-standards-review-20261025.md)亦PASS0，manifest SHA256 `19C3A6DCA9D8F49077D12EB94B08D29C805DBAE5CCFA5ACAC01C1746A066F0AD`。

## 固定身份与交付边界

[独立最终审计](E:/RIIR/TrafficMonitor-rs-notes/fix03-flicker-screen-independent-audit-20261025.md)明确原AC1–6累计Yes，SHA256 **`076F8C3E65268B74238B49E41F0C9810B1D5010BEB5217364519B0F27C4C04E3`**。[1507项小型索引收据](E:/RIIR/TrafficMonitor-rs-notes/fix03-flicker-screen-independent-artifact-hashes-20261025.json) SHA256 **`35276AA3D30DF16B073820B2151A73C2973E2FF1ABB1F121D0C95FE493E5C73D`**，覆盖1470帧、31其他raw、analysis /after-state /scripts。合并者重新核对该固定索引及全部1507项size /SHA256、两个wrapper /app manifest pins；未重跑像素分析。图像和大索引留外部，不复制入Git。

03的原依赖链接 /AC文字 /Status不变。10真实TUN、15登录生命周期、19受10阻塞、20受19阻塞及22首版集成仍按各票未完成条件推进；22新ZIP集成、23七天和48最终验收不随03关闭。原生Win11满栏34仍deferred /in-progress、未通过，无Explorer DLL。03闭票不添加新物理矩阵或替代其他票验收。
