# Native34/36 occupancy run01：runtime通过，整体及视觉证据PARTIAL

2026-10-25，用户fresh timing确认后，根只执行一次coordinator，SHA256 `86C5F75A2745E46FD1C5CAEDE8C435CA998DCE42F41B1F5FD6F7CC101F6F2AB8`；未retry。coordinator exit0/preservation true、runtime checks passed，main receipt整体 `partial`，notification width为 `not_exercised`。根已结束session并告知用户可继续用电脑；没有新的实际操作许可。

raw目录 `E:/RIIR/TrafficMonitor-rs-notes/native34-36-occupancy-20a3f32-20261025-run01/`，外部同名 `-inventory.json` SHA256 `6E3A541AC6BBA39AC26A8370C11F1F7B8855BB93F30A1F1530D37DA0ABD8B9C4`；merger逐项核准27文件size/hash且无unlisted文件。main report SHA256 `1183F1A5166715F93AD78611639E56A80E4EC1EF274268A4A9905E1CCBAFC3E6`。

独立Spec saved-evidence audit `E:/RIIR/TrafficMonitor-rs-notes/native34-36-occupancy-run01-independent-audit-20261025.md`，SHA256 `BFD09ADCE8E2358A560735F032DC482E2A7B5E63F6DBCEA0368482FCD749B1D1`，结论PARTIAL。根、独立audit及merger均查看五张原始2560×72 PNG：phase0、phase1、occupants-steady、phase2、final；只读保存图片，没有新capture/query。

## 已支持的结果

- 普通权限main33916/child37900，实际binary/observer source均 `20a3f32616616b9eb5811f9e7857c08f14b3c397`，日志BuildID `0.1.0-20a3f3261661-1792954745299`。记录为Win11 x64 build26200.9457/native11主屏横向，root65810/Explorer12972/birth134374137817442535/DPI144。SAB3.9.27 DLL仍加载；增强已由用户先前禁用是上下文，本次没有新mode-setting测量/修改或未注入结论。
- 四项Upload/Download/CPU/Memory在371px左侧监控strip内完整可读，steady图片显示新增TM occ按钮及应用行压缩/重排。这是本次压力尝试中的可读性证据，不证明每个请求按钮均单独可操作。
- fixture在elapsed1440ms创建12个minimized HWND、发出3个icon visibility requests，3465ms保存steady PNG，18076ms移除。registration/visibility仍未verified，不能把三个请求当实际通知区扩宽。
- main owned HWND在四个sampled layout事件中为396740→2952022→2952022→3017558；原log记录两次Recovered，同root/PID/birth/DPI、view0..371、Bridge371..2560。在fixture变化期间观察到owned-view重建，**没有Explorer root重建或≤5s时序验收**。20秒watch/25ms polling只是sampled geometry，不是连续像素保证。
- actual context menu/public Open/Exit、正确second-instance refusal/no resize通过；main/child exit0、mainchild removed及detach `Ok(Restored)`。Bridge退出后回原 `(0,1528)-(2560,1600)`。root-postcheck记录main PIDgone/12fixture HWND均gone，root-child-postcheck记录child PIDgone；两postcheck SHA256分别 `683C2DB51DC58D130EE04A187A17C52ECA4C25B4CF7DB9A10787D464223A8DFC` / `0B52C8F3792038AE4151A60A2827D6E9AFD5B022DDDD19177B66CBA75C2E61A3`。

## 未获clean occupancy通过的原因与边界

rightmost应用按钮的文字/icon与notification内容在记录的x≈2092边界附近交错；reserved phase0/final及steady帧也可见crowding，phase2含transitional重叠。**没有unreserved control frame，因果未知。** 不归因Rust、Windows/SAB或其他root cause，也不从snapshot推断碰撞持续时间。runtime passed不等于overlap-free crowded delivery；本次不能记clean occupancy PASS。

notification widths为 `[468,468,468,468]`，`not_exercised`使整体partial；03通知区宽度条件保持open。34 AC1的已有记录环境资格保留，AC2保持open并有实际visual crowding诊断待办；alignment/widgets未测。35双设备及36实际auto-hide/方向/版本布局矩阵与组合证据不因本次而完成，原所有checkbox/状态/依赖及35/56 resolved（主线31/48）不变。

selected15路径/11存在文件及两个app-owned Run值的preserved-before/after字节相同，限定该选择范围。旧failed runs、门禁、533 baseline/49 final范围及f032资格记录不改。本次merger仅hash/Git/保存证据读取与MD收尾，无source fix、build/test/live query、UI/鼠标/Explorer/SCM/service/UAC/网络/cleanup；离线诊断准备另行进行，没有新live动作或假设被本记录指定。
