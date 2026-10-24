# 10 /14：f457实际批次最终范围（2026-10-24）

只读现存原件、hash和受控聚合；不复制全局flows / 拓扑 / 用户路径，不运行产品、helper、服务、故障或新测试。source固定 `f45721c03ebbdf2bc37b77941542f83aac3b9196`，静态包身份及分阶段历史见[准备记录](10-14-reacceptance-preparation-f457.md)。旧33失败、原始NOT READY及preconditions保持不改。

## 四组合与10原六AC

四个实际报告均strict PASS：passed / capture_verified / direction_and_endpoints_match / typed_flows_match / payload_bytes_equal均true；各12个Available正interval、events / buffers loss0，预期及观察到的两端upload / download均为 `[[65536,32768],[32768,65536]]`。birth匹配取自strict结果；stop Idle=true、stop / disconnect requests0。f457两个helper各一次、exit0由根最终批次记录确认，不以清理替代strict。合并者已重核四原件hash及上述布尔 / 计数聚合，没有重跑。

| notes相对路径 | SHA256 |
| --- | --- |
| process-runtime-33f7997d/tcp4.json | 3767a08da57f934354db980faadededf96571285c367c5cfcfc45aa94f087560 |
| process-runtime-33f7997d/udp6.json | 198e5adb22658ad665b83ce2760d391a4321179f49a7c2087970819bc09c7304 |
| process-reacceptance-runtime-f45721c-20261024-run01/udp4-diagnostic.json | 70c159a5c7b5cc8a94c1ff7b082b8b53de213c04b649f6fad4c9c854dc5930e6 |
| process-reacceptance-runtime-f45721c-20261024-run01/tcp6-diagnostic.json | 9be5d434b603e16892b396a7457a4e5cd16478ecec9d0a32421670f72fa6b6b0 |

独立 `ticket10-original-ac-gap-audit.md` 逐条核原六AC：共享LUID/default route及controller选择传递、三模式 / fence / topology / reset / reconnect行为，Interrupted有原因且不伪零，TDH四组合 / TUN分类器与NIC历史只记有效新interval，均已有针对性证据。依据其路径 / 行号，10的AC1 /2 /4 /5 /6完成；**AC3真实TUN疑似同一传输的provenance仍pending**。socket transport取舍 / Copy-Retransmit排除 / 不按虚拟名称全屏蔽已有说明和fixture，不当作实际TUN比较。当前实际网卡切换未观察；无需额外发明当前GUI / 全TUN矩阵 / 七天门槛，14故障缺口也不转嫁给10。

## 14零fault与正常清理

用户fresh同意四次UAC时段，实际只做安装 / 卸载两次、fault0。普通GUI token elevated=false，正常启用 / 释放采集；本批次没有新的SCM故障恢复耗时或dead-owner orphan证据，14保持in-progress。

保存观察窗141294–234785ms，92个view中三帧snapshot=null；唯一非capture_state为tcp_sample归属Interrupted投影，后续恢复Available。相邻有效payload相隔3028ms，保存maxage3207ms；public view过滤非Available typed snapshot，不能用空public projection证明native heartbeat失败，也未读取该空帧自身typed age。原协调guard将snapshot存在等同健康并匹配错误文字，且300秒observer仅余65215ms <90000ms，故停止fault并清理。原NOT READY / preconditions不改，不倒填fault pass。

`assistant-after-summary.json` 的原UTC `2026-10-24T06:12:13.5619843Z`：记录11PID均absent、SCM query exit1060、fixed EXE / directory absent、legacy_four / run_four_views unchanged=true。Release0、desktop / service正常退出有日志，采集启用偏好false；不声称完整Rust settings字节相同。根已独立核实际清理；合并者仅读取该白名单摘要，未查询系统。诊断 / 机器日志仅外部保留。

readiness R2主体SHA `B27ED7FBB616FE117143A5EE287C2CB20BBF321264BD737D07CBF856CDBCEB31`、54项清单SHA `450AEC8E34CC04835C669AA4460DD7C6204C40ACF94121F7D18E73429BE5F3E2`。原22+新12纯数据case、两个独立静态closure PASS0只备下一轮；历史窗NativeHealthy=true而Ready=false因余时不足，RuntimeAuthorized恒false，不能作为新的UAC / native / 服务授权。

## 外部脱敏原件指针

相对 `E:/RIIR/TrafficMonitor-rs-notes/`；仅记录hash，不复制敏感runtime原件。以下size / SHA均已亲核。

| 文件 | bytes | SHA256 |
| --- | --- | --- |
| ticket10-original-ac-gap-audit.md | 6684 | a67314f35cddee1065c3acbb8e5919ebdbd3717e27d3164e5a5d6cc968975ce3 |
| process-reacceptance-runtime-f45721c-20261024-run01/assistant-after-summary.json | 698 | 208735349fe0a6e846b24780efb0be04c660336dfff50d2ce77cc13ea6caebb9 |
| process-reacceptance-runtime-f45721c-20261024-run01/assistant-prefault-empty-diagnosis.md | 3366 | 8ded6f873e990a95a51e71b9c8d83ace336e6ab6f2a2e1b83b5a32a77a4a7fe4 |
| process-reacceptance-runtime-f45721c-20261024-run01/assistant-prefault-empty-exact.json | 5634 | dfe766eee5300ae9dfa64658ee309b7ffd72cce1e986720771c2d366e568c467 |
| consumer-readiness-spec-closure.md | 1968 | 3513b2d88c1f01b4b8ac9468757d60817d48cfef34161f388d79b349eac94471 |
| consumer-readiness-standards-closure.md | 1583 | 6e9959714ce537a7f3307aed0ddd0d0789dd60044451c89724766e7a6a041762 |

本次仅docs。Status / Blocked by不变，10 /14均in-progress；总数30 /48来自其他已闭票。组合源码门禁见[40合流复核](40-merger-review.md)，不将其或纯数据helper测试当作本票真实TUN / 故障接受证据。

## 下一轮14最小复验准备

外部 `ticket14-next-faults-r2-addendum.md` 已冻结（6375 bytes，SHA256 `9E5F3A984B6C2245CAD8E438E1B0BF26AE6CFE829C380ADE659B7CAC6EECBBB9`），独立 `ticket14-next-faults-r2-spec-review.md` 与 `ticket14-next-faults-r2-standards-review.md` 均 PASS /0 findings。仅复用原 f457 包及已审R2纯数据函数，跳过已通过协议测试；正常路径仍为安装、SuspendConsumer、ExitProcess、卸载四次独立UAC。计时从每个observer启动前持续保留，使用保守Now上界 / At=Now及固定300000ms deadline；只在两次故障之间正常更换observer，重建双请求和20秒健康窗。SYSTEM birth的metadata前置与提权injector最终native pin分开。

本补充及双审仅准备，尚无本轮新的用户时段 / UAC授权；没有安装、故障、GUI、网络或新的测试运行，也没有关闭14。实际运行前须重新协调。
