# Reactor 设置界面验证

源码从 b6f9f96 开始，固定 windows-reactor/windows-reactor-setup 0.101.0；Windows App Runtime 2.6.4，Rust MSRV 1.95。现有 windows 0.62.2 保留，未升级其 Win32 元数据。Cargo profile 没有新增 incremental 配置或环境覆盖。

## 自动验证

- 4 项草稿测试覆盖校验、顺序、设备消失后的保留、GPU 会话及任务栏目标；1 项独立原生 WinUI 夹具实际运行。
- 原生 WinUI 测试使用不会切换到前台的私有桌面、内存快照及独立临时设置目录。UIA 实测六页导航，四个长页滚动百分比超过 99%；展开排序并移动首项，切到常规页将刷新间隔改成 750ms，再点击真正的应用按钮。收到的领域候选顺序和间隔正确，SettingsStore 保存读回一致，确认后按钮复位。关闭请求由控制器决定隐藏；重开复用相同窗口，退出结束 STA 线程。
- 中文及英文原生测试均通过。图片子代理检查六页、四张底部图及窄窗：无重叠、可见内容截断或底部按钮遮挡；窄窗导航自动收起。英文新增文本进入已有词典；开关状态显式使用当前应用语言。
- 现有 desktop_exit、display_settings、gpu_settings_controls、disk_settings_controls、taskbar_appearance_window、localization、gpu_monitor 七个目标累计 45 项通过，1 项原有夹具忽略；涉及关闭恢复和语言的目标在最终变更后重新通过。
- cargo fmt --check 通过。生产 Clippy -D warnings 通过，命令仅排除因 MSRV 从 1.85 提升而新启用的四类既有风格检查：collapsible_if、chunks_exact_to_as_chunks、manual_is_multiple_of、manual_midpoint；没有写入 lint 配置或修改不相关生产代码。
- 正式包复制 setup helper 对应的 119 个运行时入口；全部入口已在开发暂存目录核对存在。正式 ZIP 的构建身份、逐文件哈希和清洁解压结果另记于交付收据。

## 路径与界限

外部日志：E:/RIIR/TrafficMonitor-rs-notes/reactor-*.log。
图片：E:/RIIR/TrafficMonitor-rs-notes/reactor-ui-20261130/。
编译缓存：E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target。

此次没有启动用户数据根下的产品、安装服务、触发 UAC 或修改系统网络/TUN。服务、任务栏外观、进程详情等独立功能窗口仍保留 Win32，不能把本阶段称为全部界面迁移完成。用户桌面的视觉观察及未安装全局运行时的其他机器验收尚未执行。
