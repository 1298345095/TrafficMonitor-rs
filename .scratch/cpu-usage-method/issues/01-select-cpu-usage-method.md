# 允许选择 CPU 时间或 PDH

Status: ready-for-human
Progress: packaged

实现依据：[功能说明](../spec.md)。

## 验收

- [x] CPU 时间与原版 PDH Utility 两种方式接入同一基础快照。
- [x] 常规设置、草稿、持久化、启动及旧回退入口接线。
- [x] 原生 PDH 预热、重复应用、故障回退、重建和暂停基线测试通过。
- [x] 新旧设置文件与其他设置编辑的兼容性测试通过。
- [x] 格式、Clippy 和相关监控/设置回归通过。
- [x] 干净源码构建并校验新版 ZIP。

## Comments

- 默认 CPU 时间，保留既有用户采样行为；PDH 不可用时按原版回退到 CPU 时间。
- 使用不可见私有桌面的 UI Automation 选中 PDH，实际应用、保存、读回并验证重开及退出；没有操作真实任务栏、网络、服务或用户数据。
- 证据位于 `E:/RIIR/TrafficMonitor-rs-notes/cpu-method-{native,regressions,ui,winui,base,clippy}-20261201.log`。Clippy 使用与本轮修改前相同的四项既有排除项。
- 自动化合计 88 项通过；另有 1 项既有 CPU 频率原生夹具保持显式忽略。WinUI 生命周期夹具已单独显式运行并通过，其中包含本次 PDH 下拉选择与保存读回。

## 交付

- 产品源码提交：`dc55bf6b97edc1380466ae016e3b10101410d082`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/cpu-method-package-20261201/TrafficMonitor-rs-0.1.0-dc55bf6b97ed-1796143625099-windows-x64.zip`。
- SHA256：`D1690436C9E72534EA638B9B34A40B7BFA1F954DF3249E20724FA030099D14DC`。
- `receipt.json` 和 `extraction-verification.json` 保存在同一目录。精简包 4 个文件，干净解压及逐文件哈希校验通过；校验未启动产品程序。
- 使用已安装的 x64 Windows App Runtime 2（最低 2.6.4），未打包 DLL/MUI；本功能不需要安装或启动可选采集服务。
