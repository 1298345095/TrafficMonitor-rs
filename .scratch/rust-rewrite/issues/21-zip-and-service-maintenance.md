# 21: ZIP 分发与服务维护

**What to build:** 用户获得可解压运行的 Windows x64 交付包，基础功能直接使用；需要完整进程监控时可安装、更新或卸载服务，并保留自己的数据。

**Blocked by:** [08：可选采集服务安装与启停](08-optional-collection-service.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [ ] 交付包包含可运行程序及必要资源，记录版本和构建标识；无需开发环境也能以普通权限启动基础界面。
- [ ] 明确提供服务安装、更新和卸载入口，服务使用固定安装位置，移动解压目录不会悄悄破坏已注册服务路径。
- [ ] 更新时正确处理服务停止、替换和重新启动；失败明确报告实际状态，不声称已经更新成功。
- [ ] 卸载移除对应服务注册与安装内容，保留用户配置和历史；不会删除原版程序或数据。
- [ ] 安装、更新所需的管理员授权与普通日常运行区分，取消操作仍能使用基础程序。
- [ ] 打包步骤保留构建信息和对应符号的可追溯关系；在干净解压位置验证基础启动及服务安装、更新、卸载流程。
- [ ] 此票验证分发与维护流程，完整首版功能是否齐备由 22 验收。

## Comments

- 2026-10-17：独立审查 P2 已修复：维护辅助进程不再使用 collector 的运行标记，改为独立 maintenance 日志/保留预算/`last-maintenance-run`。实际文件 red→green 回归证明成功及失败维护均逐字节保留活动 collector 的 `last-service-run`，后续仍能发现 collector 缺失正常退出。全目标 90 个测试及严格 Clippy/fmt 通过。旧候选 4 仅保留历史证据、不得安装；当前候选 5 的干净源码为 `19e4af4`，完整冻结身份见 [21 verification](../evidence/21-verification.md)。未操作真实 SCM/UAC，验收仍未完成。

- 2026-10-17：独立分支 `codex/resume-21-package` 实现显式服务更新、固定目录 staged copy、停止/替换/恢复原运行状态、失败回滚及实际 SCM 状态报告；保留诊断和用户数据。三个实际临时文件事务测试及全目标 89 个测试、fmt/check/严格 Clippy 通过。提供 locked/offline x64 静态 CRT ZIP 打包、EXE/PDB 配对、完整哈希清单与干净解压验证。当前冻结候选 4 的源码为 `2d9a177`，包和验证原始材料见 [21 verification](../evidence/21-verification.md)。未触发 UAC、未操作真实服务、未启动可见桌面；新包基础启动、Update 取消、固定目录移动、安装/运行中跨构建更新/卸载仍待父代理协调，Progress 保持 in-progress。已停止状态有文件事务及 SCM 契约覆盖，额外真实已停止更新为可选覆盖；活动历史允许正常增长，验收保存已有历史贡献，原版文件仍须不变。

