# 收敛启动编排与后台预览错误边界

Status: ready-for-agent
Progress: resolved
Implementation: complete
Acceptance: passed
Updated: 2026-12-05

- [x] 启动编排使用 anyhow，纯原生初始化保留 windows-result，错误码与失败退出反馈可恢复。
- [x] 皮肤预览与历史查询保留 io::Result，在显示文本/现有界面消息边界转换，保持错误提示与草稿语义。
- [x] 启动退出、历史查询、皮肤预览及相关配置回归与静态检查通过。

转换为 String 会丢失错误类型、kind、原始错误码及来源链的结构，只保留显示文本；本轮延后这种转换，不增加错误信息丢弃点。既有部分应用/保存提示保留原处理。

## 实现与验证

启动链六个 Box<dyn Error> 返回改为五个 anyhow::Result 和一个 windows-result 原生结果；采样间隔的既有字符串错误通过显式适配进入编排。原生错误及 I/O 错误仍可由应用入口提取类型和错误码。

皮肤预览将 I/O 错误直接经后台通道交给界面，合并三处转换到最终状态文字生成；历史查询合并两条路径的转换到现有界面消息构造处。没有新增依赖或修改消息的展示文本。

桌面二进制单元测试、history_browser、history_recovery、legacy_skins、settings_draft 合计 81 passed / 0 failed / 1 ignored；包含真实私有桌面的启动/退出与失败退出 I/O 类型提取、皮肤恢复、历史查询及草稿回归。全工作区/全目标/全特性 Clippy（-D warnings）、fmt 及差异检查通过。

日志：`E:/RIIR/TrafficMonitor-rs-notes/error-boundaries-20261205/targeted-tests.log`、`clippy.log`。
