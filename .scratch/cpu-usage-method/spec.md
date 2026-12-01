# CPU 使用率采样方式

用户要求像原版 TrafficMonitor 一样，允许选择 CPU 时间或 PDH。

- 在设置的“常规 → 采样与设备”提供“CPU 使用率采样方式”，选项为“CPU 时间”和“PDH”。
- CPU 时间沿用 `GetSystemTimes` 的相邻计数差值；既有文件缺少新字段时保持 CPU 时间。
- PDH 使用与原版 Windows 10/11 相同的 `\Processor Information(_Total)\% Processor Utility`，最大显示 100%。
- PDH 由基础采样线程独占；预热显示“采样中”，失败时回退到持续采样的 CPU 时间，下次重新建立 PDH 基线。
- 应用并保存后生效，并在下次启动读回。撤销、只打开设置、切换页面均不保存。
- 使用统一基础快照，主窗口、任务栏与其他 CPU 使用率展示共享结果。CPU 频率采样方式不受此选项影响。
- 保持现有导入和旧 Win32 回退设置的兼容性，其他设置的保存不重置 CPU 方式。

实现沿用已固定的 `windows` 0.62.2 `Win32_System_Performance` 绑定与现有 PDH 查询所有权模式。无需引入新依赖：需要的是明确的 Windows 计数器选择与故障回退策略，已有绑定直接提供所需接口。

参考：原版 `TrafficMonitor/PdhHardwareQuery/CPUUsage.cpp`；Microsoft `PdhCollectQueryData`、`PdhGetFormattedCounterValue`、`PdhAddEnglishCounterW` 文档。
