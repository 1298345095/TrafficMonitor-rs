# 56 tracing — 新 canonical 合并验证

原始 tracing 实施提交：`ec3b0146334d5d5313156d2da71f565a33ad0946`。本轮精确合入父任务指定的 canonical `ab9f30bedcfa3e2db7b9b0279f6b3dede49d12ef`，生成已提交的双亲 merge `783dd63e482a29527e06a32661b8cee40708a3f7`。没有冲突、手工 hunk、冲突取舍或新 runtime 修改；firstbatch 的功能、已关闭 AC 及其原始证据原样保留。

针对 Cargo.toml、Cargo.lock、src/diagnostics.rs、src/diagnostics/pipeline.rs、src/crashes.rs、tests/diagnostics.rs、tests/crash_artifacts.rs 和 docs/diagnostics.md，`git diff ec3b014..783dd63` 为空。原 56 evidence 目录也完全等价；原 manifest 关于“提交前字节哈希”的描述保留，没有追认其为当时尚不存在的 commit。本轮 manifest 直接锚定实际已提交的 `783dd63`，并列出与原提交相等的源码 blob，后续本轮提交只添加验证材料。

文件名消费清点覆盖 src/tests/scripts/tools/examples：仅 crash_artifacts reader 有意同时接受旧 `service-<run>.log` 与新 `service-<run>_rCURRENT.log`；其余调用者使用 RunLog 实际路径、材料关联、目录枚举或既有 last-role-run marker。新 canonical 未引入必须手工适配的固定日志文件名。

本轮在同一个 `build-ticket41-target`、`CARGO_INCREMENTAL=0`、jobs=2 下重做 fmt、选定严格 Clippy、诊断公开文件/内部错误 receipt、真实 crash 材料、machine log、不可见私有 desktop 的两个 menu_exit，以及已安装 Rust 1.85.0 的 locked lib+bins 检查。另定向执行 service runtime 的 finish/flush fixture，只调用受控回调和隔离日志，不调用 SCM 或真正 abort。具体命令、结果和新日志哈希见 `manifest-783dd63.json`。

没有执行 broad full suite、真实 SCM/UAC/服务安装、当前输入桌面、SSH、网络/路由/TUN 或跨系统实机；没有安装工具链、另建 target、复制 EXE/PDB、改动其他工作树或覆盖历史证据。write/flush 物理故障与 test-only 注入的边界、进程内活跃路径目录限制仍按原 `verification.md` 如实保留。独立 Spec/Standards 双审和父任务最终组合门禁仍待完成，本票不提前 resolved。
