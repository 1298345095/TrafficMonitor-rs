# 14：采集恢复实施与验证状态

2026-10-17。实现候选分支 `codex/ticket14-collection-recovery`，独立审查源 `439af8a8777c18717c8641f1af08b855ae127da7`；后续 `38098d6` 只改说明文字，`5c28ad8` 合并最新根分支 `779f649` 的已有证据、任务状态和 03 几何验证脚本，没有改变 src/tests。10 的选网 fence 审查修复另外跟进，不把本文件当作最终综合包验收。

## 已执行

- [14 个 library 测试](14-recovery/ticket14-final-lib.log)全部通过：真实私有 Windows 命名管道断连与重新绑定、清除不可用速率、重连不重放已消费快照、非交互 Start 边界、注销终止 latch、native callback 心跳 freshness / replay、无网络包时仍健康、snapshot polling 不能掩盖消费停滞、重试退避预算、PID 创建时间 owner 检查及原有 collector loss 身份验证。
- [10 个 service protocol 测试](14-recovery/ticket14-freeze-service.log)全部通过；没有注册服务或启动 ETW。断连测试用隔离的真实 OS pipe，不把 SCM 状态替身冒称为实际服务退出。
- 最终 [strict all-target Clippy](14-recovery/ticket14-freeze-clippy.log)、[fmt check](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/14-recovery/ticket14-freeze-fmt.log)及 [observer build](14-recovery/ticket14-observer-build.log)通过。综合完整 suite 由根代理统一执行，避免重复运行其他票的实际窗口 fixture。
- [红阶段](14-recovery/ticket14-red.log)记录初始 retry API 缺失；随后行为与 policy 测试转绿。中间合并期间的构建诊断没有被计为通过记录。
- [外部 fault helper 静态检查](14-recovery/fault-helper-static-check.txt)：PowerShell parser 与提取出的 C# P/Invoke / timer 声明编译通过；没有调用任何 fault helper native 函数，没有创建恢复 timer，没有执行暂停或强退。

## 准备的验证工具包

`E:/notes/recovery14-validation-38098d6.zip`，SHA-256 `D4B4B990B0E66232C29FF56AA6B0340B457BDF9F26ACFC50843CFA3BD7DBA857`；[摘要](14-recovery/ticket14-validation-package.json)、[每文件清单](14-recovery/observer-manifest.json)。该包是独立验收工具，不是安装用产品 ZIP。

普通权限 observer 的精确源 `38098d636e3472b8fb8a38c9e6c9714c178ce336`，build `0.1.0-38098d636e34-1792237372053`，debug x64 MSVC；EXE SHA-256 `2B83CD2E0287F6FD266BE17D7A0F78C4A97AD21FC50B8549F59E8A1847BB4635`。匹配 PDB GUID `{28BA14DB-A039-4D02-B204-4CABDC67A2CC}` / age 1，PE CodeView 与真实 PDB summary 已比对；二者连同导入检查原文保留在工具包。它尚未运行。

外部 elevated fault helper SHA-256 `D210D586F4D4AFA1F75C01F2AC5771EF52BE463CDE84D7434043967B24CE72F1`。它固定服务名和 Program Files 路径，验证冻结 EXE 哈希、SCM PID、固定进程创建 FILETIME、pinned process handle、owner record，再验证 pinned thread 的所属进程及 `network-etw-consumer` 原生名字；暂停单个消费者线程，不暂停整个进程。独立 .NET timer 和 finally 只恢复自己的一个 suspend count，保留错误及观察结果。可选外部强退也只能针对同一已验证服务 lifetime。产品没有新增 crash/hang/disconnect 命令。

工具包如用于之后有代码变化的最终综合候选，需从该候选重新构建并冻结 observer/产品 EXE/PDB 清单；不借用本包 build ID 冒称其他二进制已验证。

## 尚未执行、不得打勾

当前机器服务在 09/21 批次后已卸载，本代理未执行 SCM 更改、真实 ETW session、桌面启动、实际用户注销、消费者暂停或服务终止。实际系统 logger 中 private provider 的 heartbeat 消费、10 秒停滞、30 秒独立 watchdog、SCM 重启、精确 orphan GUID 回收、普通权限 GUI/基础指标连续性、故障恢复耗时及最终清理都等待根代理协调。

`EventWrite` 成功、synthetic callback、SCM Running 和服务新 PID 均不足以单独证明这些验收通过。详细有界步骤及官方 API 依据见 [collection-recovery.md](../../../docs/collection-recovery.md)。14 继续 `in-progress`。

## 升级路径补充

独立修复 `4e78e0b144f0b0d96e3210a29b1f9595b5cf6c1e` 让 Install 与 Update 共用 `configure_recovery`。源码路径检查：Update 在取得 SERVICE_ALL_ACCESS、核实注册/状态及固定目标目录后、进入 binary transaction 前应用 2/10/60 秒策略。若之后 binary rollback 恢复旧文件，新策略有意保留；没有声称所有配置字节不变。新增独立 `recovery_policy` maintenance 事件区分 applied / failed，保留精确 Windows 错误及策略确认状态，不覆盖 collector run marker。

[诊断红阶段](14-recovery/ticket14-policy-log-red.log)、[4 个真实文件事务/maintenance marker 测试](14-recovery/ticket14-policy-log-green.log)、[strict Clippy](14-recovery/ticket14-policy-final-clippy.log)及 [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/14-recovery/ticket14-policy-final-fmt.log)通过。测试记录给定 native 结果的日志语义，没有调用 SCM，也不作为 native 策略修改证明。实际批次需对旧 09/21 注册先后执行 QueryServiceConfig2，并核对实际 2/10/60 秒重启；仍待根代理协调。

## 综合源收敛

冻结综合源 `95adba57acf6cd957d48dd46c0ab90f53e72d5a9` 已保留合并 ancestry：10 的 `491dd94` / `5d04a21` 选网 fence 与原管道 framing 修复、11 的 `12cf8d3` / `af63bd0` 后台逐 interval 累加、14 的 `4e78e0b` 升级策略和根分支 `ae34f3c` 磁盘监控。12 排名增量仍由根代理单独审查，此源不包含它。

合并只需在桌面启动处保留 login 与 disk 两种 retained promotion；新 disk desktop probe 同时声明新增 login/details 窗口模块以修复综合构建缺少 import。首次综合编译暴露该 fixture import 缺失，修复后 [all-target check](14-recovery/ticket14-disk-convergence-check.log)通过。[8 个综合 controller 回归](14-recovery/ticket14-convergence-controller.log)、[strict all-target Clippy](14-recovery/ticket14-convergence-clippy.log)及 fmt check 通过。没有运行实际服务、ETW 或 GUI；最终完整 suite 仍由根代理统一执行。先前工具 ZIP 的源与哈希保持原样，它不代表此综合源的最终二进制。

## 33 实测时序失败后的诊断

协调器之后运行的 `33f7997d` 批次发现退出后的新 PID 在 fault stopwatch 335 ms 即出现，未满足已确认的 SCM 2/10/60 秒退避；该验收仍然失败。本作者只读取协调器复制的实际日志，没有增加实际 SCM/ETW/UAC/GUI/故障操作。先构造两客户端及最小单客户端真实私有 pipe 的 worker 红测试，记录三个排序可证伪假设，再修复 native stopped error 被丢弃所导致的普通 Start 越过 SCM 边界；保留 0/1077 正常日常启动，failed stop 全局留给 SCM，包括新建 controller。原始 UTC/stopwatch、实际 Start 日志、因果限制、红绿检查及冻结源见 [专项诊断](14-scm-delay-diagnosis.md)。实际重新验收仍待协调，既有 ZIP 不能代表该修复后的二进制。
