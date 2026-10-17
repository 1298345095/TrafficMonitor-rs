# 03：恢复实施后的真实 Explorer 复测

2026-10-17，用户要求继续，并确认由其退出原版。集成源为 `2c14f862ab30`，精确归档 EXE 的 SHA-256 为 `AE51072D2FE9CEA4B7FC5EC7FAF2957226DB543AE0899FB83B07CCF666883FDF`，构建 ID 为 `0.1.0-2c14f862ab30-1792232438370`。EXE/PDB GUID 与 age 经归档脚本核对；[清单](03-resume/symbol-manifest.json)，实际文件保留于 `E:/RIIR/TrafficMonitor-rs-notes/resume03-symbols/`。

仍为 Windows 11 `26200.9457`、实际 Explorer 加载 StartAllBack `3.9.27`、150% 缩放。沿用先前批准的三次重启额度：先前失败一次，本次执行余下两次。计时为 first-observed 新 root 至唯一可见且边界正确的 child，轮询请求间隔 25 ms，不声称精确的系统创建时刻。

| 序号 | Explorer PID | 恢复耗时 | 正常退出与清理 | 原始材料 |
| --- | --- | --- | --- | --- |
| 2 | 13832 → 51752 | 248 ms | 退出码 0，child 移除，当前代按钮矩形恢复，正常退出日志 | [观察](03-resume/resume03-real-explorer-02.json)、[操作](03-resume/resume03-real-explorer-02-action.json)、[截图](03-resume/resume03-real-explorer-02.png) |
| 3 | 51752 → 48232 | 419 ms | 退出码 0，child 移除，当前代按钮矩形恢复，正常退出日志 | [观察](03-resume/resume03-real-explorer-03.json)、[操作](03-resume/resume03-real-explorer-03-action.json)、[截图](03-resume/resume03-real-explorer-03.png) |

两次均恢复同一组上传、下载、CPU、内存监控内容；child_count=1，native 菜单和双击消息打开入口通过，没有声称物理鼠标点击。第二次观察到 ReBar 右边界 2193 → 2430 → 2343 → 2229 → 2193，各阶段监控窗口随之贴合；未采集 TrayNotifyWnd 几何，不能把这些变化单独当作通知区调整的充分证据。

## 验证脚本适配与未通过的准备检查

任务 05 已把任务栏从仅内存扩展为多个监控项。第一次准备检查仍要求全文恰等于内存标签，因而失败；随后改为在组合文本中核对内存标签。嵌套占用实例检查假设既有按钮右边界静止并发生失败，现有材料不足以区分动态布局采样竞争与产品缺陷。本次新增显式 `-SkipOccupiedProbe`，仅用于恢复专项，不声称重测过占用实例拒绝；原占用入口保留。一次初始边界检查也未通过，保留原始 JSON，不把它隐藏为产品通过。其后独立基线与两次完整恢复检查通过。

准备检查的原始记录在同目录 `resume03-explorer-02*.json`；无 Explorer 重启发生于这些准备失败期间。成功基线见 [baseline](03-resume/resume03-baseline-diagnostic.json)。

## 用户暂缓的实机项目

已开启缩放观察后，用户明确选择“暂缓缩放验证”。操作方对本次 PID 22312 的已核实控制器发送正常菜单 Exit，实际退出码为 0；脚本因观察期间进程退出而报 failed，这是主动取消验证，不能认定应用意外退出。见 [取消记录](03-resume/resume03-live-dpi-cancel.json)及[未完成观察](03-resume/resume03-live-dpi.json)。未改变显示缩放，未执行任何额外 Explorer 重启，结束后无本次测试进程残留。

03 保持 **in-progress**：真实缩放、实际通知区域宽度变化及初始几何准备检查的后续核对仍待完成，不以私有 fixture 或两次重启成功替代全部验收。

## 独立复核

原始 JSON 经独立只读复核，确认上述恢复时间、退出和边界清理证据。新增加的可选 TrayNotifyWnd 元数据查询可能与 Explorer 销毁竞争；已改为保留查询竞争事件和 null 元数据，不让可选观察绕过既有核心恢复期限。未为此再重启 Explorer。原始初始几何失败仍不推断根因，后续应沿同一一秒期限采集稳定、完整的当前窗口几何后再判断。

## 初始几何观察补充

后续仅修改 smoke 脚本：初始 parent/buttons/view 按两个相反顺序查询，保留每次完整样本或查询错误，最多接受一秒内完成且两次一致的几何。稳定后仍执行原来的可见性、边界、预留空间及退出前后矩形断言；稳定但错误的布局不会因此通过。独立复核提出的清理基线放宽和迟于一秒仍接受样本的问题均已修正，见[复核记录](03-resume/initial-geometry-review.md)。这不能追溯证明先前初始失败的原因。

同一归档 EXE 在当前实际任务栏完成一次普通基线检查：PID 1956，首个双向样本一致，菜单和打开入口通过，退出码 0、child 移除及预留空间清理通过；[原始记录](03-resume/stable-geometry-baseline.json)及[截图](03-resume/stable-geometry-baseline.png)。本次明确跳过嵌套占用实例，未重启 Explorer，未改变 DPI、通知区策略或安装服务。脚本通过 PowerShell 语法解析及 diff 检查，03 继续保持 in-progress。

## 按钮占用实测与通知区观察

同一归档 EXE 的 PID 21008 完成 15 秒观察。脚本临时创建 12 个具有独立 AppUserModelID 的最小化窗口及 3 个通知图标，创建至移除为 11,733 ms；占用期间保持唯一、可见且预留边界正确的监控窗口，[稳态截图](03-resume/03-notification-occupancy.occupants-steady.png)显示 12 个测试按钮及完整的四项监控文字。测试窗口与图标已清理，应用正常退出码 0、child 移除且按钮矩形恢复。菜单与双击入口检查发生于移除测试占用之后，不冒称已检查占用期间的菜单交互。见[原始记录](03-resume/03-notification-occupancy.json)及[独立复核](03-resume/occupancy-review.md)。

实际 TrayNotifyWnd 的范围始终为 x=2193..2560，宽 367 像素；3 个已创建图标没有造成通知区宽度变化，不能据此完成通知区域调整的验收。未修改通知可见性策略，未改变 DPI，未重启 Explorer，未安装服务；嵌套占用实例仍显式跳过。03 保持 in-progress，真实通知区宽度变化与用户暂缓的缩放仍待完成。

候选 `2ff2d10748d45b917a0958f24c7579fb647581af` 在 24 之后通过 `593b215442f114cb48f9c9d39021be5276b61aa0` 合入。独立 merger 复核仅有 smoke 脚本和上述证据变化，合入后 PowerShell Parser 及接受原始 JSON CRLF 的 diff 检查通过；未重新操作实际桌面，也未据此修改 03 的未完成验收。
