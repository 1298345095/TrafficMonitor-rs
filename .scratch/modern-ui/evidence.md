# Reactor 设置界面验证

源码从 b6f9f96 开始，固定 windows-reactor/windows-reactor-setup 0.101.0；Windows App Runtime 2.6.4，Rust MSRV 1.95。现有 windows 0.62.2 保留，未升级其 Win32 元数据。Cargo profile 没有新增 incremental 配置或环境覆盖。

## 自动验证

- 4 项草稿测试覆盖校验、顺序、设备消失后的保留、GPU 会话及任务栏目标；1 项独立原生 WinUI 夹具实际运行。
- 原生 WinUI 测试使用不会切换到前台的私有桌面、内存快照及独立临时设置目录。UIA 实测六页导航，四个长页滚动百分比超过 99%；展开排序并移动首项，切到常规页将刷新间隔改成 750ms，再点击真正的应用按钮。收到的领域候选顺序和间隔正确，SettingsStore 保存读回一致，确认后按钮复位。关闭请求由控制器决定隐藏；重开复用相同窗口，退出结束 STA 线程。
- 中文及英文原生测试均通过。图片子代理检查六页、四张底部图及窄窗：无重叠、可见内容截断或底部按钮遮挡；窄窗导航自动收起。英文新增文本进入已有词典；开关状态显式使用当前应用语言。
- desktop_exit、display_settings、gpu_settings_controls、disk_settings_controls、taskbar_appearance_window、localization、gpu_monitor 七个回归目标通过；其中 4 项新增草稿测试也由 desktop_exit 编译执行。WinUI 原生夹具在普通回归中标为忽略，另行以 --include-ignored 显式运行并通过；涉及关闭恢复和语言的目标在最终变更后重新通过。
- cargo fmt --check 通过。生产 Clippy -D warnings 通过，命令仅排除因 MSRV 从 1.85 提升而新启用的四类既有风格检查：collapsible_if、chunks_exact_to_as_chunks、manual_is_multiple_of、manual_midpoint；没有写入 lint 配置或修改不相关生产代码。
- 正式包复制 setup helper 对应的 119 个运行时入口；全部入口已在开发暂存目录核对存在。正式 ZIP 的构建身份、逐文件哈希和清洁解压结果另记于交付收据。

## 路径与界限

外部日志：E:/RIIR/TrafficMonitor-rs-notes/reactor-*.log。
图片：E:/RIIR/TrafficMonitor-rs-notes/reactor-ui-20261130/。
编译缓存：E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target。

此次没有启动用户数据根下的产品、安装服务、触发 UAC 或修改系统网络/TUN。服务、任务栏外观、进程详情等独立功能窗口仍保留 Win32，不能把本阶段称为全部界面迁移完成。用户桌面的视觉观察及未安装全局运行时的其他机器验收尚未执行。

## 固定交付包

源码提交：7ae83f7919b24497402125342e73896502dddcd7。
构建：0.1.0-7ae83f7919b2-1796112957108。
ZIP：E:/RIIR/TrafficMonitor-rs-notes/reactor-package-7ae83f7-20261201/TrafficMonitor-rs-0.1.0-7ae83f7919b2-1796112957108-windows-x64.zip。
SHA256：B153BFCDB7E43D60949C9D0FA28D5E46E066EB929DF2950880B86C791EA257E5。

- 锁定依赖、静态 MSVC CRT 的正式 release 构建成功，匹配 EXE/PDB 归档、构建身份及 219 文件的清洁解压/哈希验证通过。
- 仅把正式服务 EXE 复制到独立目录后启动无参数命令，得到预期的参数错误及退出码 1；没有 WinUI DLL 也能进入 Rust 主函数，未请求任何 SCM 操作。
- 从该 ZIP 的清洁解压目录复制原样运行时，在独立目录运行现有 WinUI 原生夹具：实际排序、跨页编辑、保存读回、关闭重开及线程退出通过。读取进程模块路径确认已加载的 16 个私有运行时模块（含 Microsoft.ui.xaml.dll）全部来自该包，未借用全局框架包。
- 收据与独立检查保存在同一外部目录的 receipt.json、extraction-verification.json、standalone-service-check.json、packaged-runtime-fixture.json。
- 最终中文图片位于 reactor-ui-20261130/captures-delivery/。图片子代理确认展开排序中的四项及禁用边界按钮完整，空说明产生的回退文字已移除；新增 UIA 检查覆盖该问题。

## 默认精简包（用户后续要求）

源码 b5b3647ea48b0aafc04a48d561ee16046331f1b1 将默认构建改为 framework-dependent；仅 self-contained feature 启用 setup helper。默认 5 项 WinUI 测试通过，可选自包含原生夹具也通过。PDB 继续保留在原有匹配符号归档，应用 ZIP 不携带符号文件。

正式精简包：E:/RIIR/TrafficMonitor-rs-notes/slim-package-20261201/TrafficMonitor-rs-0.1.0-b5b3647ea48b-1796113794346-windows-x64.zip。
SHA256：99FD155C0CCB624277D2A8DD6F6CE5C6F56B3E8A6902B71821723281E559CD5A。
体积从 65.89 MiB 降为 4.91 MiB（减少 92.5%），清洁解压恰为主程序 EXE、服务 EXE、README.md、PACKAGE.json 四文件。

包内逐文件哈希、包外两份符号归档的清单/PDB/EXE 哈希及匹配关系已核对。正式桌面 EXE 的清单不含私有运行时标记；从只有测试 EXE 的独立目录实际运行 WinUI 夹具，排序、跨页编辑、保存读回、关闭重开通过。进程模块路径确认使用 C:/Program Files/WindowsApps/Microsoft.WindowsAppRuntime.2_2.7.0.0_x64__8wekyb3d8bbwe/Microsoft.UI.Xaml.dll，未从编译缓存借用私有 DLL。正式服务 EXE 的无参数启动也到达预期参数检查。

收据及检查详情：同目录 receipt.json、extraction-verification.json、slim-verification.json。此验证不安装运行时或服务、不启动用户数据根下的产品、不更改系统网络。
