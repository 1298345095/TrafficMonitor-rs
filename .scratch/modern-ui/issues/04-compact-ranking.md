# Top 5 紧凑排行布局

Status: ready-for-human
Progress: resolved

用户反馈 Top 5 的每项卡片过大，截图一次只能看到三项，界面没有优先展示完整排行。

## 修改

- 上传、下载继续并排展示，各用一张列表面板，取消每项三行大卡片和大内边距。
- 每项以序号、图标、进程名/PID 及右对齐速率组成紧凑行；保留图标缓存和速率单位行为，长名称在自身列内省略。
- 默认排行窗口由 940×760 DIP 缩为 880×600 DIP，最小 720×600 DIP；其他窗口尺寸沿用既有设置。
- 夹具从三个进程补为五个，UIA 逐项检查两个方向的名称、PID 和速率全部在滚动区可视范围内。

## 验证

- 修改布局前运行同一可视范围断言失败：第五项 `ranking-0-900001-name` 的矩形为零，不能在当前可视区显示。日志：`E:/RIIR/TrafficMonitor-rs-notes/top5-compact-before-20261201.log`。
- 修改后英文最小窗口和中文默认窗口定向 UIA 均通过，覆盖每组五项完整可见、窗口去重/重开/退出，以及原有设置保存读回。
- bin 单元测试 8 项、排行领域测试 7 项通过；生产 bin Clippy 通过，沿用原有四项样式豁免。
- 图片子代理复核英文窄窗和中文默认窗口均通过：每组五项一次看全，名称、PID、速率无重叠，底部按钮完整。截图目录：`E:/RIIR/TrafficMonitor-rs-notes/top5-compact-captures-20261201/`。

## 交付

- 源码提交：`c1e129b5a77e3e72b3a3206f8bb99ddb2b105f6f`。
- [精简 ZIP](E:/RIIR/TrafficMonitor-rs-notes/top5-compact-package-20261201/TrafficMonitor-rs-0.1.0-c1e129b5a77e-1796126852569-windows-x64.zip)，继续使用系统 Windows App Runtime 2，不打入 DLL/MUI，调试符号在包外归档。
- SHA256：`BC0107AFD5613EE035F7D2BB3BE41AE4C23863E7D6439E2A7D73DC7BA6B186C8`。
- 发布构建、符号匹配及清洁解压的四个文件校验通过；打包收据为同目录 `receipt.json` 和 `extraction-verification.json`。本轮原生 UI 验证使用同源码的独立数据/私有桌面夹具，没有启动用户数据根下的正式产品。
- 日志：notes 目录中的 `top5-compact-en-20261201.log`、`top5-compact-zh-20261201.log`、`top5-compact-regression-20261201.log`、`top5-compact-clippy-20261201.log`、`top5-compact-package-20261201.log`。
