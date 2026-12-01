# 在悬浮窗与任务栏设置页直接控制 Top 5 悬停卡片

Status: ready-for-human
Progress: packaged

用户要求能关闭鼠标停在悬浮窗／任务栏窗口时自动弹出的 Top 5 界面。

- 在两个对应设置页各提供“鼠标悬停时显示 Top 5”开关。
- 复用现有 ProcessRankingSettings 的 floating_tooltip_enabled、taskbar_tooltip_enabled，与排行设置共享选择和磁盘格式，不增加第二份配置。
- 切换后立即保存并生效；关闭时收起已显示的悬停卡片。保存失败通过既有设置状态区显示错误，保留已生效设置。
- 手动打开的 Top 5 窗口和采集配置保持既有行为。

## Comments

- 界面使用现有紧凑右对齐开关和 rust-i18n 中英文资源；无新依赖。

## 验证

- 已通过隔离桌面的真实 WinUI 控件检查：两个页面分别关闭／重新开启开关，确认命令指向正确的目标，保存读回值独立，手动 Top 5 入口开关保留；原有排行设置窗口的打开、复用、关闭、重开和设置草稿保存仍通过。
- 该夹具使用临时目录和假控制器验证界面命令及保存回执；生产控制器复用相同配置存储，保存成功后更新当前偏好并立即收起悬停卡片。
- 排行交互、排序与国际化共 27 项兼容检查通过；产品 Clippy、格式和差异空白检查通过。测试构建仍有既有的 disable_process_lookups_for_test 未使用警告。
- 日志：`E:/RIIR/TrafficMonitor-rs-notes/top-five-hover-switches-{native,compat,clippy}-20261201.log`。
- 未操作真实桌面、用户设置、采集服务、网络或 TUN。

## 交付

- 源码：`e129d538d87a84f33f6891ad8682a90c8043ab2e`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/top-five-hover-switches-package-20261201/TrafficMonitor-rs-0.1.0-e129d538d87a-1796158846363-windows-x64.zip`，6,101,298 字节。
- SHA256：`4C7971603B41EEA91E8F9645F5DD3C066F2A5C5A82609C68F4E65421BCA45855`。
- 精简 framework-dependent 包的 52 个文件通过干净解压及逐文件哈希核验，核验未启动产品或服务。
