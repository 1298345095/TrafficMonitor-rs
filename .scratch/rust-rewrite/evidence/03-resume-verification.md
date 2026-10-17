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
