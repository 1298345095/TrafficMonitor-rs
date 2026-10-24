# 38：进程右键操作 — 已实现，真实可见 Shell 验收待协调

2026-10-24最终：本文件为794交付阶段历史；其当时待可见的项目已由bcc真实GUI对照 / fc49生产PIDL修正及原owned-child证据覆盖，专属merger按原六AC正式完成38，总29 /48，见[最终合流闭票](38-properties-merger-review.md)。下述失败、未launch或in-progress均保留其原时点，不覆盖raw或冒称bcc执行了End。

2026-10-23后续状态：根已协调首次可见run，Properties出现用户报告“桌面 / 此项目的属性未知”，失败并正常清理；Locate仅dispatched未独立确认，取消 / 结束未做。以下静态未执行描述为源码交付时历史，最新见 [可见失败摘要](38-visible-failed-run-01.md)及[脱敏清单](38-process-actions/visible-failed-run-01-inventory.json)。Progress仍in-progress，26 / 48不变，没有据BOOL成功宣称属性已显示。

## 固定来源与结论

- 基线 `be4491b097763d148be40d25af469d79d8fd8ce5`；功能首版 `29fe8a4667437c35314453808bd238df5a1fa32e`，审查修正 `e6010bc19833d5ac95984841b941afab1a7b0982`，最终源码 / 测试冻结 `794318a9816535313649d27d4f7763ad89ded376`。本文件之后仅收取文档与证据，没有重建或改 runtime。
- managed worktree：`C:/Users/ctrls/.codex/worktrees/ticket38-actions/TrafficMonitor-rs`，分支 `codex/ticket38-actions`，target / 原始日志位于 `E:/RIIR/TrafficMonitor-rs-notes`，构建 jobs=2。
- 最终 gate：fmt、strict Clippy、`cargo test --all-targets -- --nocapture` **72 suites / 252 passed / 0 failed / 6 ignored**、bins 与 `process_actions_manual` example build 均通过。6 ignored 为原有 5 项专用人工 / 子进程入口，加 1 项本票 child-only inert fixture；本票两个 native 行为测试通过 `--ignored` 显式调用该入口，未忽略行为断言。
- **尚未启动**可见 fixture、Explorer 定位或系统属性窗口；不将 adapter 的 Dispatched 当成实际窗口已经出现。38 仍 in-progress，26 / 48 resolved 不变。

## 对外行为和实现边界

菜单按命中的具体成员冻结 owned identity / path；键盘菜单按当前选中成员，空白右击不作用于旧选择。聚合行明确要求展开并选择成员。菜单及确认的嵌套消息循环不持 model / rows 的 RefCell 借用；重入排序和 PID birth 替换不能将菜单重定向。

三个操作在桌面后台执行。定位使用已观察路径的 PIDL 和 `SHOpenFolderAndSelectItems`，属性使用 `properties` verb / STA / `SEE_MASK_NOASYNC`。路径缺失、文件已消失和原始路径错误有明确反馈；Shell 调用失败保留操作及 Windows code。文件动作不重新按 PID 解析另一条路径，不新增缓存或服务请求。

结束必须通过具体 name / PID / birth 确认。后台同一个普通权限 query / terminate / synchronize handle 负责 birth 校验、存活检查、结束及最多 3 秒完成确认；未知或不同 birth 不结束，提前退出与失败可区分。超时只报告“已请求，尚未确认”，不冒称成功。无 runas、特权调整、任意服务命令、进程树或同名组结束接口。

确认退出写入 model 自有 presentation overlay，以 PID + birth 为键，并受 authoritative retained 成员集合约束。生产 desktop 用公开 `replace_activity` 接缝更新真实累计投影；overlay 跨刷新保留并清除孤立键，controller 的累计 Arc 不被改写。末区间仍接受一次，已退出成员保留累计、隐藏旧连接、当前呈现归零，新 birth 不继承退出状态。`row.active` 继续只表示区间流量。

操作请求先沿 37 的 `set_log` / 现有 RunLog 记录，再进入 worker；结果记录原始目标和失败 code。2807 为独立可滚动只读操作结果 EDIT，只有内容变化才改写，常规刷新保留用户选区，避免读/复制长错误时不断跳回。

## 验收映射与明确未执行项

| 原 AC | 已有证据 | 当前边界 |
| --- | --- | --- |
| 1 明确单实例 / 文件，聚合组成员选择 | model target snapshot、私有真实窗口聚合反馈 / 成员菜单 / 空白右击、重入排序和 birth 替换 | 自动验证通过 |
| 2 定位已有文件 / 系统属性，缺失反馈 | 后台 adapter 分别路由 LocateFile / Properties；真实删除 Unicode / 空格 fixture 文件后的 native 预检失败 | **实际 Explorer 选中与系统属性可见性尚未执行** |
| 3 明确触发结束与 birth 防复用 | 私有窗口确认取消；真实两个 inert 子进程，取消 / 缺 birth / 错 birth 均不动，只结束确认实例 | 自动验证通过；没有声称实际 OS PID recycling 已发生 |
| 4 普通权限与拒绝结果，不扩服务特权接口 | 最小权限 desktop native 边界、当前 token 的 owned-child 结束、受控 code5 adapter 显示 / 日志、无 service diff | 可见文件动作的普通桌面流程仍随 AC2 待验；没有改 ACL / privilege 来造拒绝样本 |
| 5 UI / 历史更新，取消 / 提前退出 / 拒绝可理解 | 同 model update 及实际 desktop replace 接缝回归、末区间18/10不重计、同组另一实例不变、新 birth 不染；owned child 提前退出；code5 / cancellation UI | 自动验证通过 |
| 6 三类操作与失败路径由受控进程验证 | 结束为真实 owned child；Shell 为受控外部边界 / 私有窗口路由及文件预检 | **三类可见流程尚待下面静态 fixture 的新协调** |

未开启采集、服务安装/管理、外部流量、系统缩放、Explorer 重启、人工 CPU quiet / load 实测。最终全目标套件含仓库既有普通 native provider 读取；不将该 suite 当作票27的空闲验收。

## 红绿与审查保留

- 原首版完整 gate 在旧 `process_details_dpi` list top=104DIP 的断言失败；原 PMv2 / 字体 / 大小检查通过。原始 [29fe8a4 suite 失败](38-process-actions/ticket38-freeze-29fe8a4-all-targets.log)保留，与同次 [Clippy 通过](38-process-actions/ticket38-freeze-29fe8a4-clippy.log)分开。新 DPI 回归检查 2807 的 PMv2 / 字体 / 全边界、按钮→结果→列表无重叠、可读高度和最小列表宽高 / 边距，没有把新 top 常量作为测试契约。
- [原 Spec P2](38-process-actions/ticket38-spec-review.md)：整对象 controller→UI replace 丢失 ended 标记；[真实 replace red](38-process-actions/ticket38-desktop-replace-red.log)复现后，[public replacement green](38-process-actions/ticket38-desktop-replace-green.log)和生产调用修正关闭。[Spec closure](38-process-actions/ticket38-spec-closure.md)：PASS / 0 remaining。
- [选区 red](38-process-actions/ticket38-feedback-selection-red.log)记录旧刷新把选区清零；[green](38-process-actions/ticket38-feedback-selection-green.log)保留用户选区。[Standards / FFI 原审查](38-process-actions/ticket38-standards-review.md)为 0；[窄 closure](38-process-actions/ticket38-standards-closure.md)无新增。
- e6010bc 的一次 strict Clippy 仅因测试中 decimal bitwise expectation 失败；794318a 改为显式 packed hex literal 后最终 strict Clippy 通过，旧日志保留。
- [最终全目标原始日志](38-process-actions/ticket38-freeze-794318a-all-targets.log)、[strict Clippy](38-process-actions/ticket38-freeze-794318a-clippy.log)、[build](38-process-actions/ticket38-freeze-794318a-build.log)、[post-review targeted](38-process-actions/ticket38-post-review-targeted.log)及其余各切片 red/green 均在旁目录。
- 全量新增证据的 `git diff --check` 报告10份原始 Cargo 成功日志的 EOF 空白行；这些 raw 字节 / SHA 原样保留。runtime diff 与 Markdown / JSON 单独检查，无源代码空白错误；不把 whole-patch check 冒称为通过。

## 静态人工包与哈希语义

可见 fixture 已编译并静态复制，**未执行**：

- 目录 `E:/RIIR/TrafficMonitor-rs-notes/manual-actions-794318a-20261023`。
- `process_actions_manual.exe`：3,256,320 bytes；SHA256 `3525e8a8cf00aceb924dae22ec5f81fcea52b864e3039e4aae62d0f618ac3d3f`。
- `process_actions_manual.pdb`：56,668,160 bytes；SHA256 `c2bfaad515161dc7442252c10c4f5bfe7acbb668f001cec3116de7d5d22c23c8`。
- EXE 内实际 BuildID：`0.1.0-794318a98165-1792816231746`。最终文档 HEAD 不冒称该编译来源。
- [artifacts.json](38-process-actions/artifacts.json)记录 15 个源码/构建 blob、29 份原始证据和两份静态 EXE/PDB。raw `sha256` 是原始字节，`lf_normalized_sha256` 单列 Git 文本规范化；不把 CRLF 的原始 SHA 与 Git LF blob 冒称相同。

具体可见阶段、用户配合与仅 own fixture 的清理范围见 [MANUAL.md](38-process-actions/MANUAL.md)（静态包内同一说明）；根可先合源码供39接 UI，不必等待人工才交代码。所有未执行的可见步骤保持未验，不关闭38。
