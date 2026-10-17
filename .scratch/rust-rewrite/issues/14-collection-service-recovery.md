# 14: 采集故障自动恢复

**What to build:** 采集服务异常退出或卡住时，任务栏基础指标继续更新，进程数据标明不可用；随后自动恢复采集，无需再次响应 UAC。

**Blocked by:** [09：进程 TCP 流量贯通](09-process-tcp-monitoring.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [ ] 分别处理服务进程退出、通信断开和采集进度停滞；不能只检查服务仍在运行就判定采集健康。
- [ ] 退出恢复与卡住恢复具有可验证路径，日常恢复不申请交互式提权。
- [ ] 故障期间主程序、菜单与基础监控继续响应，相关进程指标显示不可用，旧速率不持续冒充实时数据。
- [ ] 恢复后重新建立会话及计数基线，不重放旧数据、不产生负速率或重复累计。
- [ ] 恢复尝试不会阻塞 UI 或形成持续快速重启；记录故障类别、尝试及最终结果。
- [ ] 通过可控服务退出、采集停滞和断连分别验证，并保留关联桌面/服务记录与恢复耗时。

## Comments

2026-10-17：实现本机异步 controller 的断连/超时/重复快照检测及普通权限重连/已安装服务启动；真实 ETW 消费回调心跳、10 秒停滞检测、采集重试退避、独立 30 秒服务循环 watchdog、SCM 2/10/60 秒恢复动作、进程创建时间及精确会话 GUID 所有权记录。私有真实命名管道、native callback fixture、重试预算与 owner lifetime 测试已执行。生产进程未加入 crash/hang 测试命令。

尚未执行实际 SCM/ETW 故障批次，不把 synthetic callback 或 EventWrite 成功当作目标机器实际心跳投递证明。本票继续 in-progress；实际消费者线程暂停、watchdog/SCM 重启、孤儿会话回收、基础 UI 连续性与耗时记录等待根代理协调。工具、原理及有界实测步骤见 [collection-recovery.md](../../../docs/collection-recovery.md)。

2026-10-17：冻结 `33f7997d` 的产品 / 独立工具包与六次分别 UAC 的运行计划已通过独立静态复核；产品 / helper 的实际 manifest、EXE/PDB 身份、旧版本基线及新鲜解压记录见 [静态准备证据](../evidence/process-validation-static.md)。故障脚本仅完成解析 / 声明编译，未调用故障方法；真实升级策略迁移、心跳、停滞 / 退出 / 断连恢复仍待协调器组织新实测。没有在本次准备中执行服务、GUI、网络或故障操作，也没有记录新的用户许可；Progress 保持 in-progress。

