# 拆分三个 package 并迁移测试和打包

Status: resolved
Type: task

实施上级 spec 和 ADR 0011。验证日志保存在
E:/RIIR/TrafficMonitor-rs-notes/workspace-split-20261202/。

## Answer

从 5bc0909 创建 codex/workspace-desktop-collector，ee1b460 实现
desktop → core ← collector 三 package；c05cffe 修正迁移后的观察脚本路径。
原依赖隔离分支保留，未合并 main 或推送远端。

独立 collector 和 workspace 全目标编译通过。core/collector 测试 118 项、
desktop 库及选定回归 108 项、本地化描述 3 项，共 229 项通过；
交接协调器另重验 4 项。core/collector Clippy 在沿用既有三项兼容抑制下通过，
不代表全仓严格 Clippy 零告警。构建来源 fixture 验证 ref、example、桌面资源
变化会更新共享 Build ID，无变化时保持稳定。9 个迁移后的 PowerShell 测试均解析
通过，7 个观察脚本的 workspace 路径已核对；没有执行真实桌面观察或产品启动。

正式 ZIP 冻结自 c05cffea5d5a206ed680a32f9d4ecdccf6d25ee9，
Build ID 为 0.1.0-c05cffea5d5a-1796219161320。两个产品分别构建，
从各自 Cargo 消息确认同一 core 身份来源。EXE/PDB GUID+age 校验通过，
符号外置；ZIP 解压后 52 个文件的清单及哈希通过，13 个构建身份检查通过。

使用 rustc 1.100.1、既有 release profile 和动态 CRT：桌面 EXE 12,648,448 B，
服务 EXE 1,616,384 B，ZIP 5,858,241 B。服务比同工具链的 5bc0909 基线
1,869,824 B 减少 253,440 B（13.554%）；比单包 feature 隔离实现
7e6338f 的 1,567,232 B 增加 49,152 B。workspace 拆分的额外收益是依赖方向
由 package 固定，不以继续缩小体积为目标。

服务导入表保留 VCRUNTIME140.dll；PDB 模块与 section contribution 核对没有
ring、ureq、rustls、rust-i18n 或 windows-reactor 对象，section contribution
无重叠。windows-numerics 仍是 windows 的传递依赖。

产物与证据：

- `E:/RIIR/TrafficMonitor-rs-notes/workspace-split-20261202/package-c05cffe/receipt.json`
- `E:/RIIR/TrafficMonitor-rs-notes/workspace-split-20261202/verification-summary.json`
- `E:/RIIR/TrafficMonitor-rs-notes/workspace-split-20261202/frozen-package-identity-tests/results.json`
- `E:/RIIR/TrafficMonitor-rs-notes/workspace-split-20261202/service-pdb-attribution.json`

ZIP SHA256：864090AE431E9E2A545DBCABC00C35562039A2D34F8E27289ABDB1CAE66DB063。
本收尾记录不改变冻结包对应的产品代码。
