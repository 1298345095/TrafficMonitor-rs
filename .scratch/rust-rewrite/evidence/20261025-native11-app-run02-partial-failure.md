# 34：run02 实际 Win32 附着有部分证据，完整 observer 仍失败

2026-10-25，用户另行批准后，根仅执行一次 reviewed retry coordinator，SHA256 `EC30396BA51D2E3535569CDC27BE57C45579FFA08E12CE933C8B8431EBAA8A3D`。使用已冻结 f032 app 与相同 deab observer，未改变 observer 逻辑。**实际 Native11 root-child 附着和初始预约已被 Win32 元数据观察到，但整个 app smoke 在递归 occupied transaction 失败，不能记为完成或独立视觉通过。**

根已结束本 session 并告知用户可继续使用电脑，没有自动重试授权。34 六 AC 全部未勾、Blocked by03/05/in-progress、35 code-only claim及35/56 resolved（原主线31/48）保持；run01原失败与旧33-test/503历史门禁身份限定均保留。

## 精确原始证据

raw 目录 `E:/RIIR/TrafficMonitor-rs-notes/native34-first-app-f032c3f-20261025-run02/`，21项 inventory 为外部同名 `-inventory.json`，SHA256 `9E49090857E9DE1878AB1A0D4CA26B859C6FF1A9564BC37EF36E9CB70850FF54`。merger逐项重算21项size/hash；读取main/child两报告、两startup/日志、coordinator及保存的postexit/preservation材料，不覆写任何raw。

| 主要raw | SHA256 |
| --- | --- |
| `taskbar-smoke.json` | `B147E2F78A7E5EF0B175EF15AE3E6CD26A32E214376EAD5DCBCAF5D0F973858C` |
| `taskbar-smoke.occupied.json` | `06437343BBF1D713438D96C0AA3BBB49D5EA94C8FC0A28D020BFFCEEE602643C` |
| main `desktop-1792947439072-31296-0_rCURRENT.log` | `8D0ACACFF50B9CACE7AD556BA1349F712CD90B306459EAC8B5CE8D6B1EBE8EFA` |
| child `desktop-1792947439722-32056-0_rCURRENT.log` | `13538760DDC59F407DFC141FBAFAE78E49CEE5EBEA2DBEF40DE1F63C749D3515` |

BinarySource `f032c3fcb25c3982ef6672aae4094dbd713ee695`、BuildID `0.1.0-f032c3fcb25c-1792946980595`；正常 `skin_desktop_probe.exe` SHA256 `FBED44B5A4C3A2910BE5B2F32719739F15FC7F6B8484E94F671E9CBA1F73CC2C`。ObserverSource `deab608ed99592ab0b6460518b7161f4d8e87343`。main PID31296、occupied child PID32056均普通权限，独立run02数据根，child再用 `data/occupied-probe`。

## 已观察到的部分结果

同 Explorer PID12972 / birth FILETIME134374137817442535、root HWND65810、Bridge66182、DPI144。root/parent物理 `(0,1528)-(2560,1600)`。main报告 `Taskbar: Attached`，实际owned view HWND526998为root child，初始rect `(0,1528)-(372,1600)`；Bridge为 `(372,1528)-(2560,1600)`，ranking为null。initial double-order read跨11ms为stable。这是本次短时实际Win32附着/预约的正向部分证据，既不等于连续显示覆盖，也不是文字/布局/菜单/命中区域的独立像素证明。

occupied child的before Bridge left为372；其产品诊断正确报告 `native taskbar requires an unreserved primary horizontal full-root bridge`。child没有owned view；当前observer在无owned direct/nested view guard之后进行surface same-rect检查，实际在 `Assert-SameRect` 抛 `Geometry changed at left`。main与child两报告result均failed，coordinator ObserverExit1；occupied transaction整体未通过，不能只凭正确诊断将其改判成功。

**child AFTER surface rect没有记录在raw中，不能补写为371或推断由child改动了Bridge。** main原log在 `timestamp_unix_ms=1792947439786` 记录正常 `reconcile result=layout_changed` / `LayoutChanged`，同view.right为371；startup attach日志的文本仍为 `Upload Sampling ...`，该日志是truncated片段。main的372→371变化与occupied检查时段重合，支持startup测量/内容变化与observer事务窗口竞态的诊断假设；它不单独证明assertion的exclusive原因，也不证明Sampling文本造成该变化。已知raw不支持将其归为child非法写几何或新的Rust产品缺陷。

merger只读核对已合observer的实际顺序：先initial geometry、root-child/WS_CHILD/visible/native strip校验，再于 `scripts/smoke-taskbar.ps1:583–588` 执行递归occupied probe，之后才在 `:592` 等待稳定numeric samples；refusal policy在 `:314–315` 先核无owned view与surface same rect。throw使after rect未进入最终receipt。此次没有进入numeric-ready、20秒watch/二十色块、菜单、独立PNG或physical mouse步骤，也无任务栏重建计时通过结果。

## 退出与保留范围

main原log记录 `detach result=ok details="Ok(Restored)"` 及 `normal_exit result=ok`；child亦记录normal_exit ok。根报告两PID均已消失；没有猜测raw未记录的数值app exit code。保存的postexit9166只读probe由根执行一次exit0/observed，root_changed=false；同PID/birth/DPI144，root/Bridge均回原 `(0,1528)-(2560,1600)`，coordinate verification保持。`postexit-taskbar.json` SHA256 `5095ABD007005052C76012DECEE6ABB662B4588A860F6C43E2BEEBE2B0D45176`。这是本次退出后几何及日志的恢复证据，不自动完成原六AC中的全部持续显示/恢复要求。

preserved-before/after JSON字节相同，SHA256均 `7F6A89840F9184691E36045C68956EB9DAD61947983E57B143BF77C2CA97FAC7`；selected15路径/11存在文件（7个Rust顶层文件和8个命名legacy路径中的4存在/4缺失）、2个app-owned Run值保持。coordinator比较true；不扩大为所有用户数据或注册表完整核对。环境仍是记录的Win11 build26200.9457/native-style taskbar且SAB DLL加载，保留原限定。

## 下一步与本次文档边界

根已另派独立observer分支，仅诊断PowerShell的readiness/order/evidence；本次没有指定或合入新的Rust产品修正。35候选仍在独立审查，不合WIP或认领36。任何新实机动作须另行协调，当前session不延续。本次merger只核hash、保存的raw与source顺序，并追加此收据/34评论/README；无代码hunk、build/test/live query/UI/鼠标/Explorer/服务/SCM/UAC/网络/cleanup。
