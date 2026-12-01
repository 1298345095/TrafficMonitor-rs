# 恢复原版任务栏的透明背景行为

Status: ready-for-human

## 原因和修改

原版 `CTaskBarDlg::ApplyWindowTransparentColor` 的 GDI 路径使用颜色键；`TaskBarSettingData::SetTaskabrTransparent` 将背景色和透明色关联。新版已有分层子窗口和颜色键调用，但默认背景为 `0xffffff`，透明色为 `0xff00ff`，导致绘制的白底无法被扣除。

新建颜色默认让背景与透明色相同。`Colors` 提供透明开关和保留状态的背景编辑；原生存储仍使用原有颜色对。实色模式关闭颜色键，避免文字恰好与旧透明色相同而被扣除。WinUI 将低层“透明色”选择器替换为“透明背景”开关；其他颜色、预设和主题选择保持原语义。

## 自动验证

- `taskbar-transparency-red-20261201.log`：修改前生产窗口夹具失败，实际颜色键 16711935，绘制背景 16777215。
- `taskbar-transparency-regression-20261201.log`：7 个目标共 86 项通过；加上中英文两项原生 WinUI 自动化，共 88 项通过。覆盖外观/导入/旧编辑器、任务栏宿主恢复、合计项及本地化。
- 生产窗口测试分别在经典和 Windows 11 模拟宿主上读取真实 `GetLayeredWindowAttributes`，检查默认颜色键、255 前景 alpha、透明/实色更新及销毁后重建。
- 共享 GDI 绘制测试检查默认、深色和浅色预设确实绘制颜色键背景，并保留不同于颜色键的前景文字；这是内存绘制证据，不作为真实桌面合成截图。
- `taskbar-transparency-ui-zh-20261201.log`、`taskbar-transparency-ui-en-20261201.log`：720 DIP 原生 WinUI 自动化开关关闭/打开、命令提交、保存读回及窗口关闭重开通过，分别 21.73 和 21.65 秒。
- 生产 bin Clippy、格式及差异空白检查通过；沿用现有四项 Clippy 样式豁免。没有新增依赖或 Cargo profile/增量环境设置。

所有日志在 `E:/RIIR/TrafficMonitor-rs-notes/`。使用私有桌面与独立临时数据；没有启动用户数据目录下的产品、改变 Explorer 或系统网络。尚未把真实 Explorer 的桌面合成视觉效果列为通过。
