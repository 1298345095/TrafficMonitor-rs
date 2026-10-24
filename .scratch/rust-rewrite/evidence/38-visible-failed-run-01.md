# 38首次可见Shell：Properties失败，已正常清理

用户日期2026-10-23，以下原始UTC为2026-10-24。用户新确认“现在可以”后，根协调执行一次冻结helper；专属合并者本次只核已有材料并收录文档，没有运行GUI / Shell / native / 测试 / build，也没有合39代码或改runtime。

## 观察结论

根转述的用户实际报告为 **[Window Title] 桌面 / [Content] 此项目的属性未知。** 根随后停止本轮，请用户正常关闭该错误和fixture详情窗。**本轮Properties验收失败**，不将Shell API调用成功写成实际文件属性已经显示。Locate仅有requested / dispatched，没有独立的用户Explorer选中确认，仍未验收。

本轮仅一次helper launch；失败后没有agent UI输入、新Shell重试或无关进程结束。Cancel / 确认结束步骤均未执行，完整normal-exit日志中 **0条operation=terminate**。

## 精确对象与退出

源码 `794318a9816535313649d27d4f7763ad89ded376`，BuildID `0.1.0-794318a98165-1792816231746`；helper EXE SHA256 `3525e8a8cf00aceb924dae22ec5f81fcea52b864e3039e4aae62d0f618ac3d3f`，PDB SHA256 `c2bfaad515161dc7442252c10c4f5bfe7acbb668f001cec3116de7d5d22c23c8`。

| 对象 | PID | 创建FILETIME | 原handle最终结果 |
| --- | --- | --- | --- |
| helper | 6928 | 134372909205833813 | signaled / Exit0 |
| A（按PID升序） | 27744 | 134372909208349111 | signaled / Exit0 |
| B | 34600 | 134372909208804239 | signaled / Exit0 |

详情HWND为 `0x1F109C`。只读记录确认两个子进程image均为冻结helper、parent PID6928；helper与子进程均 `elevated=false`。原创建handle及子进程pins由observer session17312保留至结束。`observer/exit.json` 在 **04:52:48.6835954Z** 记录三个原handle均Exit0；observer自身exit0。正常关闭 / stdin EOF路径与Exit0一致，排除fixture kill / Exit1 fallback；stdin本身没有另做trace，不把这一推论冒称直接观测。

## 独立保留的readiness竞态

首次observer在 **04:48:41Z** 枚举到已创建但尚未show完成的details HWND，立即因visible条件失败；它没有重启或操作窗口。根随后只读观察同一原实例：首个可见结果 **04:49:50Z** 在工具对话保留，较晚的完整子进程 / image / parent / token记录为 `observer/readonly-visibility.json` **04:50:31.4401597Z**。后一次覆盖了该latest-visibility文件，因此不称04:49:50另有独立raw文件。根确认可见后才放开用户操作。

最终observer的 `was_ready=false` 描述上述observer竞态，不是产品crash，也不是第二次launch；该原字段和failure.json均不改写。

## 动作和返回值的证据边界

| 动作 / 结果 | UTC |
| --- | --- |
| Locate A requested / dispatched | 04:50:55.449Z / 04:50:55.908Z |
| Properties A requested / dispatched | 04:51:04.376Z / 04:51:04.437Z |
| desktop normal_exit | 04:52:48.639Z |

两对动作日志均对应A原PID / birth和冻结 `process_actions_manual.exe`；last-desktop-run为 `normal 1792817320918-6928-0`，stderr为空。

`ShellExecuteExW` 是 **BOOL API**。binding成功分支为 `Ok(())`，应用因而记录Dispatched；本次没有捕获native HRESULT / S_OK或数值hInstApp。BOOL成功不能证明目标属性窗口的实际结果，用户明确看到上述错误。

`observer/properties-native-contract.json` 的参数是从不可变 `src/process_actions/native.rs:109–125` 与日志目标重建，**不是instrumented native trace**：literal `properties`、owned绝对lpFile、null/default lpIDList与hwnd、fMask `0x0000050C`（INVOKEIDLIST / FLAG_NO_UI / NOASYNC）、SW_SHOWNORMAL；worker先STA CoInitializeEx成功，调用后RAII CoUninitialize。这里不猜Shell内部目标绑定 / handler / 窗口状态的根因。

## 原件核对与后续状态

外部保留目录 `E:/RIIR/TrafficMonitor-rs-notes/ticket38-visible-failed-run-01/`：原SUMMARY 5056字节 / SHA256 `fbaba259096c454ad76f8eb67e90601eddab6a31d5b1733babebb1f67c20d03d`；原inventory 18795字节 / SHA256 `8b5bb0afac6deb1d6b660f79fb3bf46f24a8306483bad962992c39c1b2a11f3c`。

合并者逐项核 **19组original/copy** 的size、原始SHA256及单列LF规范化SHA；两侧逐字节相同，全部通过。另核全部 **15个runtime/build blobs** 与当前root一致，未改冻结runtime。[脱敏清单](38-process-actions/visible-failed-run-01-inventory.json)仅含包内相对文件名 / 哈希 / 身份摘要，原完整路径与raw内容仍在外部保留。

本轮数据仅使用fresh fixture目录；**没有普通用户数据 / Run前后hash，不声称做过这项核对**。没有采集lease、服务写入、提权 / ACL / 信任存储变化、CPU基准、系统缩放、Explorer重启或自动关闭用户Explorer页签。

38仍in-progress、26 / 48 resolved不变；此前自动证据支持AC1/3/5，实际可见AC2/4/6未通过。原“静态未launch”是代码合流时历史，现由本记录更新。下一步由根另安排离线目标绑定诊断及不可见red seam，根因 / 修复 / 新可见轮次尚无结论，本次不重试或启动它们。
