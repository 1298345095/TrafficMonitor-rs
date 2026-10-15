# 47: 版本检查与帮助入口

**What to build:** 用户查看 Rust 版的版本和构建信息、打开帮助，并按设置检查新版本，网络失败不影响监控。

**Blocked by:** [01：普通权限桌面程序](01-desktop-basic-monitor.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-15 已完成实现及本机验收，等待集成分支合并。Status 保留分流标签；Progress 记录实际验收状态。

## Comments

- 2026-10-15：任务 01 已合并并通过集成验证；认领到独立分支 `codex/ticket-47-version-help`，由 GPT-6 Astra 实现。

## 验收条件

- [x] 界面明确显示 Rust 项目的版本和构建标识，可与日志及异常材料对应。
- [x] 帮助和项目入口指向本项目实际有效来源，不把原版发布版本误判为 Rust 版更新。
- [x] 提供手动检查及基准中的启动检查开关，设置保存后生效；采用明确的 Rust 项目发布来源。
- [x] 区分当前已是最新、有新版本、无法检查和来源尚未配置，来源缺失时不编造成功结果。
- [x] 检查在后台进行，失败有可理解反馈和诊断，不阻塞基础监控或退出。
- [x] 验证版本比较、无网络、无可用发布及用户关闭自动检查；本票不包含自动下载安装或替换程序。

## Answer

2026-10-15，在独立分支 `codex/ticket-47-version-help` 完成，功能提交 `ac3b599`、与任务 06 日志整合提交 `5f972fe`。已合并集成分支的任务 06 及后续文档变更。未改动任务索引、原版仓库或其运行数据。

- 托盘“帮助与版本”打开独立的原生 Win32 非模态窗口，显示包版本与任务 06 的 `diagnostics::BUILD_ID`。帮助和“本项目说明”分别读取随当前二进制内嵌的 `docs/help.txt`、`docs/project.txt`，离线可用；不猜测远程项目地址。
- 当前仓库没有 Git remote，也没有已确认的 Rust 发布服务器。默认来源为空，明确显示“来源尚未配置”，不访问原版发布源。用户可在此窗口保存维护者明确提供的清单地址；清单必须标识 `project: "TrafficMonitor-rs"`，其 `version` 使用语义化版本。真实生产发布源仍未提供、未验证；这不是“已是最新”的证据。
- `updates.json` 独立保存在桌面用户数据目录。启动检查默认开启，与原版基准 `check_update_when_start=true` 一致；保存后在下次启动生效，关闭后仍可手动检查。手动检查使用已保存来源；保存新的设置会丢弃旧来源尚未显示的结果。
- 仅后台线程执行 HTTP GET，使用 `ureq 3.1.3`（见后述代理修复），10 秒全局超时、16 KiB 清单上限；不下载、安装或替换程序。UI 非阻塞轮询结果，退出不等待线程；全部结果通过任务 06 日志记录，可关联版本、构建和运行。解析使用 `serde_json 1.0.145`，版本优先级使用 `semver 1.0.27`，忽略构建元数据。

验证结果：

- TDD 沿已批准的桌面/用户数据接口进行。先记录缺少发布检查接口的编译失败，再实现真实本地 HTTP 清单获取；随后 `1.0.0+zzz` 被误判为更新的断言失败，修正为版本优先级比较；保存并关闭启动检查的接口先失败，再实现保存、恢复和无请求行为。相关 red/green 输出保存在工作树 `target/ticket47-evidence/`。
- `cargo test` 全部 14 个集成测试通过，其中本票新增 6 个：数值版本、构建元数据、预发布顺序、同版/较旧版、原版项目拒绝、无可用版本、非法响应、拒绝连接、空来源、保存后关闭启动检查、网络未返回时轮询和释放均不阻塞。
- `cargo clippy --all-targets -- -D warnings`、`cargo fmt --check`、`cargo build`、`git diff --check` 通过；既有 `scripts/smoke-desktop.ps1` 通过，普通权限基础监控、托盘、退出继续正常。
- 新增 `scripts/smoke-updates.ps1` 启动本票自有桌面进程，用原生控件消息打开帮助/项目说明、配置本地真实 HTTP fixture、验证新版本/最新/无可用发布/无法联网/来源未配置，重启验证保存的来源和启动检查开关关闭及重新开启。慢响应期间读取主窗口真实内存指标，退出用时 23 ms，未等待 8 秒服务端延迟。脚本恢复之前的更新设置，只操作自己创建进程的窗口，不声称进行了物理鼠标点击。
- 本次 `target/updates-smoke.json`、`target/updates-smoke.png` 保存 UI 及日志证据，截图已查看。被测二进制 SHA-256：`8B6D551DC28C04232C997033290459B1A967B5E811B3779B6842F916399CDF47`；构建标识：`0.1.0-a8eccc4f6adc-1792043191889`。四类结果均在对应运行日志出现，帮助中的构建标识与日志完全一致。构建时间区分此次包含未提交源码的构建；上述 Git 提交保存最终源码。

文档依据：Context7 查询 ureq 的阻塞 Agent、全局超时与响应限额用法；Win32 查询无匹配后核对本地锁定 `windows 0.62.2` 源码签名，并通过实际构建和窗口运行验证。

### 合并后代理环境修复

2026-10-15，合并代理在 `pwsh -NoProfile` 中复现 4 项本地 HTTP 测试失败（`Peer disconnected` / accept timeout）。原验证使用 FastCtx Bash，未主动清除代理变量；该工具进程继承环境不同。PowerShell 环境带有 HTTP/HTTPS 代理及明确排除回环地址的 `NO_PROXY`，但锁定的 `ureq 3.1.2` 完全没有读取 `NO_PROXY`，本地 fixture 请求错误地经过了代理。最小单测试可稳定复现，非随机时序问题。

核对本地依赖源码及[上游 changelog 的 3.1.3 / #1118](https://github.com/algesten/ureq/blob/main/CHANGELOG.md) 后，只将依赖固定版本升为 `3.1.3`，保留生产代理行为，不加入新的代理设置功能，也不修改系统代理或用户配置。新增 `tests/update_proxy.rs` 在隔离子进程环境中验证：明确列入 `NO_PROXY` 的清单直接访问本地源；未排除的源仍经过配置代理。两个端点均为可观察的本地 fixture，未访问真实外部服务。回归在旧版出现明确的 `CONNECT proxy failed ... 503`，升级后通过。已有本地 fixture 测试也改为在清除代理变量的独立子进程执行，避免依赖运行者环境；不在并行 Rust 测试进程中修改全局环境。

`target/ticket47-evidence/proxy-red.log`、`proxy-green.log` 保留 red→green；未清除继承代理变量的 PowerShell 最终运行 `cargo test` 共 17 项通过（含 2 项代理行为与 1 项子进程辅助入口），严格 Clippy、fmt/build 通过。原生更新 smoke 同样在继承代理环境中通过，报告 `target/updates-proxy-smoke.json`；慢请求退出 28 ms，二进制 SHA-256 `F14E0F599E47E8F1645487DEECF9997836896C924F01A46AF3AE2D4BA651BB81`。生产 Rust 发布来源仍未配置、未验证。

