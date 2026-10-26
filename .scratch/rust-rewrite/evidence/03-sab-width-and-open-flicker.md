# 03：SAB 实际通知区宽度证据与未解决的文字闪烁

2026-10-25，专属合并者仅核对保存材料并记证。03 保持 **in-progress、六项 AC 全部未勾选**；当前 **35/56 resolved（原主线31/48）** 不变，原 AC、依赖和产品源码不变。

用户自行注销/登录后已确认主屏横向 classic StartAllBack 3.9.27、150%（DPI144）。根在用户明确同意的一次180秒时段内执行冻结包，创建12个最小化 fixture 窗口并请求3个临时图标；用户报告找到隐藏的 tooltip1 并拖出、再拖回。该报告不提供自动化输入或动作时间戳。原始材料在 [run01](E:/RIIR/TrafficMonitor-rs-notes/sab03-width-9a5c967-20261025-run01/coordinator.json)，冻结 runtime 为 `9a5c967ddbb7af3224408f8493c536c9f65acbef` / BuildID `0.1.0-9a5c967ddbb7-1792971497225`，不以文档 HEAD 冒称新构建。

保存的 scoped 结果为 observer exit0、ObserverResult / RuntimeChecksResult 均 passed、preservation true。同一 root65818 / Explorer14812 / birth134374486462679193 / DPI144 下，七次可比通知区宽度为 **367/367/403/367/403/367/367px**。独立审计接受的稳定403px capture 保留于 [promoted-taskbar.json](E:/RIIR/TrafficMonitor-rs-notes/sab03-width-9a5c967-20261025-run01/promoted-taskbar.json)，其 PNG SHA256 为 `70D7EF06F0AFEDAB3F06B4AD1707D9F8413A41FC11A8B8EDAD3192B097F369F3`；占用帧四项文字可读，监控与通知区分离。Open / 菜单检查在移除 fixtures 后执行，不声称占用期间完成点击。

主程序18560 exit0，日志记录正常 Exit / `detach Ok(Restored)`，child removed、fixture disposal 已 joined；即时 phase2 仍有 Shell 按钮字形，最终帧已无 fixture 按钮。before / after preservation JSON 相同，十五路径及两个 Run 名称未变。根的事后只读 [environment.json](E:/RIIR/TrafficMonitor-rs-notes/sab03-after-session-20261025-01/environment.json) 保存同 host/root/parent、buttons.right2193、notify367、MonitorProcesses 空及查询 DPI 上下文恢复；不把它写成新一轮运行或恢复验收。本次脚本未新增 Explorer / DPI / 服务 / Run / 系统变更。

随后用户报告“从之前开始，任务栏上的Rust版就一直不断刷新闪烁”，并澄清“主要是文字闪烁”。这是具体未解决的时间维度显示问题；静态截图和成功几何检查不能证明无闪烁，不据此猜测原因或归因到某次测试。先前 [独立审计](E:/RIIR/TrafficMonitor-rs-notes/sab03-actual-width-independent-audit-20261025.md) 的累计六AC闭票建议产生于该报告之前；[闪烁补充限定](E:/RIIR/TrafficMonitor-rs-notes/sab03-actual-width-independent-audit-addendum-flicker-20261025.md) 已明确其现在不足以正式关闭03。宽度与清理的受支持结论继续有效，原 PASS / raw / hashes 原样保留。当前先隔离诊断和修复该实际预览缺陷，不新增物理验收门槛。

冻结 packet manifest SHA256 `65B9E2989A912317D5B2E8B861476E78B054EDCF626EAC3272334FD6D6FEA988`；准备包独立 [Spec](E:/RIIR/TrafficMonitor-rs-notes/sab03-width-spec-review-20261025.md) / [Standards](E:/RIIR/TrafficMonitor-rs-notes/sab03-width-standards-review-20261025.md) 均 PASS，仅批准准备范围。合并者独立复核 [20份原始材料清单](E:/RIIR/TrafficMonitor-rs-notes/sab03-actual-width-independent-artifact-hashes-20261025.json) 的 size/SHA256 全匹配；该清单 SHA256 `3B430C600FBAACDE4E2065102958D1FD93876AB850AC1BBC483F2F189D544DD8`。旧审计 SHA256 `83C9003AD481BFE4C3A369AE0C2B4464018659306CCE612E6E024A5426B92311`、补充限定 `07CF8D15A863B329A40C6FED7530EE8B76E8BCDB689337467A8FCF90FB3C35BC`、事后环境 JSON `01E07EF276B6B34BA33D3F0CA463C43FBC2B211EBA047B4D6F87104E96C32545` 均已核对。

本次仅 MD 记证 / Git / 保存文件 hash 检查，无 test / build / native / 当前进程查询。原生 Windows11 满栏继续 deferred、未完成，不批准 Explorer DLL；用户返回后先前 away 免询时段授权已结束。SAB 首个预览路线不改变最终原生目标或其他票条件。
