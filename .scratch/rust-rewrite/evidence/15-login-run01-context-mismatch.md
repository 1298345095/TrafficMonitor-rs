# 15：真实登录 run01 未通过、上下文差异与清理

2026-10-26（Singapore），用户授权的首次实际注销 / 登录已执行，**未通过登录自启验收**。绑定静态 RC source `5a18145` / runtime `68c287b`、BuildID `0.1.0-5a1814595a7b-1792980825292` 未变，无产品代码或构建变化；03 resolved 与21静态包身份不变。完整经过见[结果摘要](E:/RIIR/TrafficMonitor-rs-notes/ticket15-login-run01-result-20261026.md)。旧外部目录名中的20261025原样保留。

## 实际结果与证据边界

- 用户确认真实注销 / 登录后没有看到 Rust、没有 UAC；08在查询上下文未找到当前 Rust 进程或新 desktop log。注销前普通启动的 PID31584 自动恢复已保存采集，有一个 native Available 请求，但不是 Run 启动；实际注销留下 `session_ending/stop_requested`，机器日志于04:06:40.115Z释放全部请求、Idle / active_requests=0，保存前缀中无后续请求。签出期间历史停写仅有无writer推论，直接历史观察发生在退出后 / 返回后的边界，不冒称签出期间采样或 numeric native STOP0。
- 恢复前根在 HKCU64 /32及显式同SID HKU均读回完整128 UTF-16 units Run命令，但这不证明 Explorer 注册视图收到或执行了它。登录后未替补手动启动，也未在不存在自动启动 lifetime 时制造 owned-main kill；原计划断连验收未执行。
- 正常菜单 Exit、原始supervisor handle exit0、`user_exit/normal_exit`与 released /Idle0，以及cached两历史相隔3秒的稳定观察提供有限支持。首次 FastCtx child 丢失 / inert-child lifetime对照仍不排除产品crash；06新取Process的null ExitCode及05把隐藏HWND误判销毁的observer限制保留，详见结果摘要，未改写旧raw。

## 已观察到的上下文差异

保存的15记录独立 Explorer21220直生child29972、同SID / session2：实际普通 LocalAppData应用根不存在，显式Codex cache内仍有旧日志及恢复后的偏好。16使用一个随机、**非启动** HKCU nonce叶：caller可读而经验证Explorer child看不到，随后仅该叶被删除。文件与HKCU可见性差异因此有直接反馈；此前NO_PACKAGE或11当前key-name不能证明视图相同，12非Explorer child /未归一化UTC负证据已排除，13有限既有事件查询也不证明Windows从未执行。

旧Run在恢复前没有Explorer-origin读数，故私有上下文准备是首要解释，**不是历史确切根因证明**；不归因于legacy自启，不建立产品缺陷或免责结论。已保存源码诊断确认logging先于taskbar attachment；legacy占位导致的attach错误会记录并捕获、继续启动，不能单独解释该查询范围无新日志。详见[限定诊断](E:/RIIR/TrafficMonitor-rs-notes/diagnose15-login-missing-20261026.md)。

## 清理与后续状态

09在零writer后恢复本应用原本不存在的Run和精确91字节raw偏好（SHA256 `273097DC6820E8180272E5BA695409E3708838146BCA4C720FBD7DD88E2EEB64`）；10为第二次实际UAC卸载，原handle exit0、SCM Missing /fixed image已删除，机器诊断保留。17再次记录0 monitors /0 service /fixed image不存在 /own Run不存在 /偏好hash匹配，cached两历史两个相隔3秒边界稳定。没有历史回滚或删除。

用户自行禁用legacy自启并关闭legacy；查询范围内legacy配置 /settings hash相同，但**两份legacy history hash均不同**。保留这些变化，不声称全部未变或回滚用户选择。当前live interaction已结束；Explorer上下文修正packet仍是外部**准备草稿**，不记录ready、验收通过或新的用户许可；没有新的UAC /注销登录授权。

15保持 **in-progress /原六AC全部未勾**，Status /Blocked by不变，**36/56（主线32/48）**不变；10 /19 /20 /22 /23等缺口保持。独立[Spec审计](E:/RIIR/TrafficMonitor-rs-notes/ticket15-run01-spec-audit-20261026.md)与[Standards审计](E:/RIIR/TrafficMonitor-rs-notes/ticket15-run01-standards-audit-20261026.md)均PASS0，仅接受失败摘要及清理证据，不接受15或产品代码。

合并者从clean `d14bc9e`只读保存材料并核对[62项inventory](E:/RIIR/TrafficMonitor-rs-notes/ticket15-rc-live-5a18145-20261025-run01/17-artifact-inventory.json)：全部size /SHA匹配。关键SHA256：

| 保存文件 | SHA256 |
| --- | --- |
| inventory | `6F932CDBCEBC476204C256D42CBB64A6D9C9A6BA08BF2A52F747C5313D1299B4` |
| 结果摘要 | `9E1CF26650BCEF31F9F05AF7E965F5F7DFF96D15F78336F96DFA0D4089121524` |
| 限定诊断 | `A39B009231604B55D4169032C42DA1EC45F90FD37CAF9BEE5F87A4A3B480BB7C` |
| Spec审计 | `2EEFB597D0E6FE9DC698BA618E24EE47BDB804F8DF0B7C44749272DFCD6CA183` |
| Standards审计 | `713F0E42199B6F3BA5E8833CDE9A59897A46A36DB67A371B75F69C1E1F181D78` |

本次仅三处MD、保存hash及Git diff核对；没有重复live query /operator /build /test /native /GUI /SCM /Run /网络或产品动作。
