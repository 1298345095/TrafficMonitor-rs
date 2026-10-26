# 15: 登录自启与采集生命周期

**What to build:** 用户登录后应用以普通权限自动运行，并按已保存选择启用进程监控；退出或注销后停止采集，无人使用时服务保持空闲。

**Blocked by:** [09：进程 TCP 流量贯通](09-process-tcp-monitoring.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [x] 提供可保存的登录自启设置，实际登录后以普通权限启动桌面程序，不强制安装服务或弹出 UAC。
- [x] 已安装且已启用的进程监控在登录启动后自动连接并采集；未安装服务仍可使用基础功能。
- [x] 主动退出、注销或桌面连接意外断开后释放对应采集请求；关闭详情窗口不等同于退出应用。
- [x] 无人登录或没有应用采集请求时不持续记录用户历史，服务可以保持空闲。
- [x] 正常退出导致的停止与服务故障能够从状态和日志区分，不因用户退出而自动重新开启采集。
- [x] 验证一次真实登录自启、退出、注销及连接失效，记录服务是否空闲及用户历史是否停止增长。

## 实施记录（2026-10-17）

- 已实现 `login-settings.json` 版本 1 的 `login_startup_enabled`、`process_monitoring_enabled`；独立于宿主显示设置及导入快照，读取损坏/更新版本时保留原文且不自动启用采集。
- 托盘/任务栏菜单“登录与进程采集设置”提供明确应用入口，使用当前用户 Run 项，无 UAC；程序启动只读取选择，不自动注册。服务面板启用/停止经过桌面保存选择，详情窗口不是采集所有者。
- 桌面共享控制器只在应用启动时恢复已保存的采集选择；主动退出及已提交的 `WM_ENDSESSION` 永久终止请求并停止基础历史采样。`WM_QUERYENDSESSION` 和取消的结束请求不停止采集；正常停止日志区别于服务故障。
- 自动验证使用非启动 HKCU 测试键、独立临时用户数据和不可见私有桌面；真实 Run 项、服务安装状态及当前登录会话未改动。具体设置键与真实登录/退出/注销/连接失效验收步骤见 [操作与验证说明](../../../docs/login-lifecycle.md)。
- 真实登录自启、实际注销、无人登录时历史停写尚未执行，验收复选框继续保留待验证，Progress 仍为 in-progress。
- 补齐宿主 `auto_run` 映射：确认导入使用与原生设置相同的注册边界，独立 `login_baseline` 保护后续新版选择；覆盖需显式重导入。旧收据在普通启动仅补存希望的登录选择，既有原生选择优先，并明确显示实际注册待应用。界面和日志比较实际 Run 命令，不将希望的选择当作实际启动已验证。
- 已合并 11 号详情控制器与 14 号恢复控制器，启动及基础网卡选择变化同步到共享进程控制器；不产生窗口私有采集租约。自动验证及真实验收边界见 [15 号证据](../evidence/15-verification.md)。


2026-10-25 code-only progress: complete quoted Run-command UTF-16 length validation and restoration compatibility are accepted at root-tested `d8d25ff`; all six gate phases exited 0. See [code acceptance receipt](../evidence/20261025-run-startup-two-fix-acceptance.md). No real Run/login/logout or disconnect acceptance is claimed; original ACs/dependencies and in-progress state remain unchanged.

## Comments

- 2026-10-25 绑定5a静态RC的15 packet已两轴PASS0 /七文件hash匹配，保存ValidateOnly通过；根另显式执行一次只读SnapshotBaseline exit0：SCM /fixed file缺失、0monitor、两个Run不存在、91字节原startup /collection=false偏好已raw备份、host history存在 /process history缺失。仅single boundary，非历史稳定或生命周期验收，未改产品 /Run /偏好 /服务。根已询问具体10–15分钟、两次UAC安装 /卸载、临时Run /偏好、一次真实注销 /登录、一次verified owned-main断连及恢复时段；本记录时答复pending，不据准备包授予运行许可。原六AC /Progress /Status /依赖及36/56（主线32/48）不变，见[packet与baseline收据](../evidence/15-bound-packet-and-baseline.md)。

- 2026-10-26 首次授权真实注销 /登录run01未通过：用户未看到Rust /UAC，查询范围无自动main /新log；旧31584在注销时session_ending并释放Idle0。15 /16保存反馈确认Codex与实际Explorer文件 /非启动HKCU视图不同，但恢复前Explorer旧Run未捕获，不能证明确切历史原因或归因legacy。09精确恢复own Run /91字节偏好，10第二次实际UAC卸载exit0，17无monitor /service且cached历史两边界稳定；用户legacy自启选择与两份变化历史保留。62项hash全匹配、独立Spec /Standards PASS0仅审失败 /清理，见[run01证据](../evidence/15-login-run01-context-mismatch.md)。无替补手动main /owned kill，断连未执行；修正packet仅准备草稿，无新UAC /注销授权。原六AC全未勾 /in-progress /Status /依赖及36/56（主线32/48）不变。

- 2026-10-26 后续Explorer operator与exact-absence restore准备均完成独立两轴PASS0 /file-only验证；context GREEN /exact叶清理保留首次pre-mutation token失败，另一次明确只读Explorer baseline确认普通根 /偏好 /历史 /两Run均不存在、SCM Missing /0monitor，不创建profile。restore未执行，保留普通根 /新历史 /日志 /cache /legacy选择；InspectMain仅manual broker，真实Run不加parent门槛，使用语言无关证据。保存pins全部匹配，见[Explorer准备收据](../evidence/15-explorer-preparation.md)。新8–12分钟 /两UAC /一次实际注销登录 /一次owned-main断连恢复问题原pending，随后用户回复“现在可以复测”已授权该时段；本条不预写run02动作或验收结果。六原AC /in-progress /Status /依赖及36/56（主线32/48）不变。

## Answer

2026-10-26，修正ordinary Explorer上下文后的真实登录、正常Exit、真实注销、一次精确自动main意外断连与恢复 /卸载均完成。用户确认自动启动无UAC；自动8760普通token /精确image /command /`login_launch=true` /单采集请求及Available有关联证据，详情关闭保留采集，Exit /注销 /断连均释放Idle0。原六AC独立Spec及Standards均PASS0，65项原件size /hash核对通过，结合既有15 /14回归闭票，**37/56（原主线33/48）**。详见[逐AC映射、限定与清理收据](../evidence/15-corrected-login-and-closure.md)。

断连报告顶层7.2950418秒与实际host7.1385684秒 /process7.1383313秒区分；签出停写为no-writer关联推断，logout-old active flag只针对old PID，`previous_exit not_recorded`不等同crash或marker修复。own Run /测试偏好恢复原缺失、SCM /fixed image /main均无，普通根 /新历史 /日志 /cache与legacy选择保留。首次失败及旧pending /in-progress记录保留为历史，Status /Blocked by不改。新报主控制台（类似设置界面） /浮窗 /黄色tooltip闪烁独立未解决；本票不宣称全部UI无闪烁，不关闭其他票或34原生延期。
