# 允许选择 CPU 时间或 PDH

Status: ready-for-agent
Progress: automated-verification-complete

实现依据：[功能说明](../spec.md)。

## 验收

- [x] CPU 时间与原版 PDH Utility 两种方式接入同一基础快照。
- [x] 常规设置、草稿、持久化、启动及旧回退入口接线。
- [x] 原生 PDH 预热、重复应用、故障回退、重建和暂停基线测试通过。
- [x] 新旧设置文件与其他设置编辑的兼容性测试通过。
- [x] 格式、Clippy 和相关监控/设置回归通过。
- [ ] 干净源码构建并校验新版 ZIP。

## Comments

- 默认 CPU 时间，保留既有用户采样行为；PDH 不可用时按原版回退到 CPU 时间。
- 使用不可见私有桌面的 UI Automation 选中 PDH，实际应用、保存、读回并验证重开及退出；没有操作真实任务栏、网络、服务或用户数据。
- 证据位于 `E:/RIIR/TrafficMonitor-rs-notes/cpu-method-{native,regressions,ui,winui,base,clippy}-20261201.log`。Clippy 使用与本轮修改前相同的四项既有排除项。
