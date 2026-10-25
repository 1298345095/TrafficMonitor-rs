# 55：进程详情与排行共享主题候选

初始作者源码：`a01cb46284c52f839ebb7233b3cefaedd1daa26a`，分支 `codex/ticket55-process-theme`；初始 clean/base `6ce43205d02db884c7d912e4fc357fccf2dd25c4`。审查修复源码见下节 `2ca83097d96f22c86944c7512b9d292a24d537b4`。本文是实现和针对性验证记录，**不是独立 Spec / Standards 审查或正式闭票**。55 原六 AC、Blocked by 11/44/20、20/19/10 正式依赖和 31/55 均保持；用户已取消暂停，继续既定实施与收束。

## 实现与来源

唯一偏好仍为 `process-ranking-settings.json` 的 `color_mode`，保留旧文件名、枚举编码和导入 receipt baseline。选项明确写为“进程主题（详情与排行）”，三个选择保持跟随系统 / 深色 / 浅色；没有新增详情独立颜色设置或跨窗口主题框架。

选项保存成功后同步通知拥有两窗的 desktop，直接消费已保存的同一偏好，不等下一次采样或排行刷新。desktop 对两个窗口保留 `Rc` owner 快照，释放容器 `RefCell` guard 后再调用可同步重入的 native API；排行选项键盘导航也在原短路顺序中使用已克隆的 owner，避免 `IsDialogMessage` 派发应用命令时借用冲突。导入 worker 返回已加载的排行偏好后复用同一应用路径；不重新读取旧来源。

详情新建时读取共享偏好，关闭隐藏 / 再显示继续使用当前模式，真正销毁重建从保存值恢复。强制模式在读取系统前直接短路；System 延续既有 `AppsUseLightTheme` 只读查询，并处理自有窗口的 `WM_SETTINGCHANGE` / `WM_THEMECHANGED`。此路径只改颜色与重绘，不修改模型、排序、展开、范围、监控标签、采集 lease 或历史累计。

正常路径两窗预先拥有浅 / 深 GDI brush，销毁 HWND 后才释放；切换不重建字体或布局。详情为两个 owner-data ListView 设置公开背景 / 文本色，状态、只读连接与操作信息、范围选择及原生 checkbox 处理原生 control-color 消息。只有自有 checkbox 使用公开 `SetWindowTheme(L"", L"")`，使原生颜色消息可用；按钮、标题栏、列表选择与 header 继续使用可读的 Windows 原生绘制，不声称本票强制接管 DWM 非客户区。没有未公开 ordinal 或暗色 API 名称。

保存失败不替换内存偏好或原文件；每窗应用各自返回结果，全部尝试后才汇总。设置已写入但一窗不可用时明确报告“设置已保存；部分进程窗口主题应用失败”，仍可操作或重开；导入摘要追加实际运行时失败。独立 Spec 审查发现初始版本把新增主题 brush 失败沿窗口创建错误返回，可能导致整个 desktop 退出；下节修复使新增主题资源 / 初始化应用失败保留可操作的原生颜色界面，并继续报告请求主题未应用。原有非主题窗口创建错误契约不变。

固定 PNM 仓库 `45e192bad3ee275c5986f3a3194b2a8230a226a8` 的 clean HEAD 已核：`plugin/src/detail_window.cpp` 的 `IsDarkMode` 103–120、`RecreateThemeColors` / `SetColorMode` 480–504，以及 `plugin/src/plugin_main.cpp` 1935–1942 证实统一静态 0/1/2 模式、强制优先和保存语义；Rust 只保留用户可见功能。Context7 的 Win32 专项查询无匹配，按只读 fallback 查阅微软 [control-color](https://learn.microsoft.com/en-us/windows/win32/dlgbox/dlgbox-programming-considerations)、[checkbox 颜色](https://learn.microsoft.com/en-us/windows/win32/controls/wm-ctlcolorbtn)和 [SetWindowTheme](https://learn.microsoft.com/en-us/windows/win32/api/uxtheme/nf-uxtheme-setwindowtheme)。

## 作者验证与保留失败

使用 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket20-target` 的可变构建缓存；`CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`、locked/offline、默认 dev/test debug。所有新 raw 在 `E:/RIIR/TrafficMonitor-rs-notes/ticket55-process-theme/`，最终清单为 `manifest.json`；缓存 EXE 路径不是冻结交付包。

- `slice1-red.log` 记录保存深色后新详情仍白底的真实原生断言失败；`slice1-green.log` 通过。
- `slice2-red.log` 记录公开即时排行应用入口尚不存在的编译 red；`slice2-green.log` 通过两窗 / Options 基本同步。`slice2-green2.log` 保留 Rc 改造后原函数指针需改闭包的编译错误；`slice2-green3.log` 覆盖三模式、关闭重开和失败报告后通过。
- `shared-native-final.log` 增加 0/1/2 导入、明确新版选择保护、非法值保留和原来源字节不变后通过。`targeted-final.log` 保留测试 fixture 将 Win32 wrapper 当成 bit-or 类型的编译失败；没有调整产品行为迎合测试。
- `targeted-final2.log` 为 7 harness / **17 passed / 0 failed / 0 ignored**：新 shared theme 1、详情 2、详情 DPI 1、详情刷新 1、连接窗 1、排行窗 1、进程导入 10。固定 clean 源码相同范围的最终结果见 `targeted-clean-source.log` 和 manifest。
- 新 child fixture 在私有非输入桌面同时拥有两个真实 HWND，通过 Options 原生命令验证返回前详情 `LVM_GETBKCOLOR` / `LVM_GETTEXTCOLOR` 与排行实际 `GetPixel` 已改变；原生状态 / 只读连接信息 HDC 文本背景颜色一致。含长名称同名组、展开成员、排序、原生选择、历史范围往返、隐藏 / 显示、真正重建、字体 GDI 资源读回；采集与持久化历史由原目标回归保持，未新增收集路径。
- 新失败 fixture 独占自有 `.tmp` 名称使保存失败，验证原文件与内存模式不变；随后销毁自有详情 list 使单窗应用失败，验证保存确已成功但反馈为部分失败。未销毁非自有 HWND。
- `clippy-first` 至 `clippy-fourth` 保留 lint 失败：unsafe registry 查询从 serde enum 方法移到受限的安全调用 helper、COLORREF / ID 改为已检查转换、字符串 append 和 fixture 位域常量修正。`clippy-final.log` 全目标 strict Clippy 通过；`fmt-clean-source.log` fmt check 通过。

System 仅验证当前只读实际 app-theme 值和向自有窗口发送的原生主题通知；**未改变实际系统主题，未取得实际 OS 深浅过渡或当前输入桌面 DWM 外观的证据**。既有 DPI harness 证明自有 HWND 的 PMv2 / 字体 / 边界 / 保存重建契约，不能当作新的真实系统 DPI 过渡。本轮无输入桌面、鼠标、Explorer、系统主题 / DPI、用户实际设置 / 历史、服务 / UAC、网络下载或真实 ETW 操作；不重做 11/44 原验收矩阵，不运行 broad suite，最终集成 gate 与独立双审由根代理安排。

## 2026-10-25：Spec P2 修复候选

源码 `2ca83097d96f22c86944c7512b9d292a24d537b4` 在原分支追加，不改 canonical 或其他分支。保留原 [Spec 报告](E:/RIIR/TrafficMonitor-rs-notes/ticket55-spec-review.md)、[Standards 报告](E:/RIIR/TrafficMonitor-rs-notes/ticket55-standards-review.md)、原 `manifest.json` 及所有旧 raw；本次新清单为 `E:/RIIR/TrafficMonitor-rs-notes/ticket55-process-theme/review-fix-manifest.json`。

新增主题 brush pair 改为可缺省资源；任一分配失败即释放局部已分配资源，借用 Windows `GetSysColorBrush(COLOR_WINDOW)` 与 `COLOR_WINDOW` / `COLOR_WINDOWTEXT` 配对提供可读 fallback，不拥有或删除系统 brush。自有 checkbox 的公开主题关联设置失败也保留窗口并选择 fallback；详情初始主题应用失败不再逃出 constructor。原 font、HWND、timer 等非主题创建错误仍按既有契约返回，没有重建通用窗口工厂或主题框架。

请求模式继续保留在同一设置和详情 requested-mode 状态中；fallback 不把 Dark / Light 改写为 System，也不报告请求主题已应用。详情状态栏与排行绘制区持续显示主题未应用及实际错误。两窗公开应用入口继续返回失败，使原 Options / 导入分发能够报告实际部分失败；常规刷新、隐藏 / 显示不会清掉初始化失败提示。

`review-resource-red.log` 保留原真实 constructor 断言失败（注入仅作用于新增主题 brush 的私有 `cfg(test)`、线程局部、默认关闭 seam，非环境变量生产开关）。`review-resource-green1.log` 的两测试通过；扩展 fixture 在自有 child / 非输入桌面创建两个真实 HWND，验证详情 LVM 背景与文字、排行 GetPixel、checkbox HDC 文字 / 背景均为实际系统色；通过真实 Options 原生命令保存 Light，同时收到部分应用失败，随后通知、关闭 / 显示和刷新仍保留可读 fallback / 诊断。它覆盖资源 / view constructor 边界及 Options 行为；父窗口主题分发是 fixture 仿真，**不构成 production desktop dispatcher 或完整 startup message loop 实测**。checkbox API 失败的非致命分支有源码处理，未单独强制注入。

固定 clean 源码运行 `review-targeted-clean-source.log`：7 harness / **18 passed / 0 failed / 0 ignored**（shared theme 2、详情 2、详情 DPI 1、详情刷新 1、连接窗 1、排行窗 1、进程导入 10）；strict all-target Clippy 与 fmt 结果见新 manifest。只使用 `build-ticket20-target`，jobs=2 / incremental=0 / locked / offline；没有 broad suite。旧 System 实际变化证据缺口仍保持，AC6 不完整，正式 55 / 20 / 19 / 10 不闭票；独立双审与组合 gate 交根代理。
