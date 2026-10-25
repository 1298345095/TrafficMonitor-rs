# Native34 boundary-control v2 run02：mechanics PASS，保存图像定性 RED

2026-10-25 用户离开电脑时明确授权“不用再问是否方便暂停直接操作直到回来通知”：对已准备、有限、普通权限的测试免去重复询问方便时段，直至用户通知返回。这个时段授权不扩大 Explorer/DPI/全局设置/UAC/服务/远程认证操作范围，也不证明电脑 CPU 空闲。根仅执行本次冻结 run02 一次；本收据不发起新执行。

wrapper SHA256 `9101D97FCF2B01A02FA9B003FC3C9337CF597C466D9FCCF2ACEA8EF90383CDF5` 调用 v2 driver `8FF2296A818423BA43B37E3323D18C4A0FBF0E068A6E9B115E503ABED1A0AB4D` / manifest `0C0CB7B5C95C42CADAF51FD4FD674A615A30ABF4271C6B517B99A55044397303`。merger核对16项packet、双方narrow closure及wrapper binding PASS；冻结20a wrapper EXE仍为 `EFD21E49DBB4F097DD304E5722E0B8F271D01EA5CAA000E2B8E320CA14B5AE86`，helper为 `43BCF8A0BCCC9DABB64352306C80D15D4D9DB2D1A4E02A7B772261CDB91BEAF7`，canonical Rust输入与20a相同。

raw目录 `E:/RIIR/TrafficMonitor-rs-notes/native34-boundary-control-20a3f32-20261025-run02/` 及同名 `-root/`；stable inventory SHA256 `409B1EB564BC96214F5E9D6A3B4468C33F7F487E4282FEB1CDD8338F47548FE3` 的24项和inner inventory的17项size/hash逐项匹配。原receipt SHA256 `CA7077418B7ABA4BB2BAB35BB4F40D1751796850567D4CF509C4BCBC8662BB92` 保持 `mechanics=passed`、`visual_verdict=pending_HITL`、`causation=unassessed`，无failure，不回写视觉结论。

三个WITHOUT、三个WITH、三个AFTER全部完成；18个capture-side states使用相同12个fixture HWND，每帧before/after metadata一致。root65810 / Bridge66182 / Explorer12972、birth134374137817442535、DPI144固定；WITH的view/Bridge分界为371。main38072/birth134374318508893364的controller隐藏，但自有 `TrafficMonitorRs.Floating.v1` 可见，普通app/tray/floating效应均属于处理条件。

merger查看九张保存原图，符合独立agent-vision记录：WITHOUT三帧及AFTER三帧的右侧应用/通知边界干净；WITH三帧约原图x2110–2290的应用文字/overflow与通知符号交错。WITH1仅Upload/Download可见，CPU/Memory区域空白；WITH2/3四项完整可读。因此numeric readiness不等于第一帧完整绘制，也不证明连续像素行为。独立报告 `native34-boundary-control-run02-independent-visual-review-20261025.md` SHA256 `41912241921B104EB311A7501CC75DD5C472C2D37DEC00AB0B7542EED5B0505A`；配套 `-agent-vision-receipt-20261025.json` SHA256 `8A35BA6E81BBC14569EB05852614D8825020BB7B7895BA477C17B7CBA6E902FA` 明记 `reviewer_type=agent_vision`、human confirmation false。

这是本session的whole-app presence association，支持crowded-boundary定性RED；没有隔离reservation-only原因，也没有app/tray/XAML/OS根因结论。34 AC2不勾；不外推03通知宽度、widgets/center、Explorer重建时限或35/36物理matrix。

app_normal_exit记录38072 exit0；root coordinator Driver11528 exit0/TerminalError null，后置保存检查确认两PID gone、12fixture HWND gone、同root/Bridge full `(0,1528)-(2560,1600)`/DPI144恢复。cleanup四标志true。selected15路径/11存在文件/两个Run值的前后snapshot逐字节相同；这是选定范围的preservation。旧v1失败、manual cleanup及此前partial原件与结论不覆盖。

34保留AC1、AC2–6 open；35/36原qualified AC、状态/依赖及35/56 resolved（主线31/48）不变。本次仅保存证据/hash/Git/source读取和MD提交，无新source修复、build/test、桌面/原生查询、输入、设置或cleanup。
