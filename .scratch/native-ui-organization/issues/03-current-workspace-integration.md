# 将整理后的界面接入当前工作目录

Status: ready-for-human

用户在 E:/RIIR/TrafficMonitor-rs 再次要求整理混乱的界面。当前 codex/rust-rewrite
停留于6852963；此前界面整理及字体/刷新修复位于独立的codex/organize-original-ui，
尚未进入此目录。

## 实施

- 从当前基线建立codex/organize-ui，接入此前七个界面相关改动：f99fa5b、ad62adf、
  67557e0、3ecd9f3、4fe350a、569f868、40661b6。
- 设置分为主窗口、任务栏窗口、常规、进程监控四页；菜单按功能分组，状态、
  调试和导入功能集中到相应入口；保持原有命令、编辑草稿和保存边界。
- 同时接入统一字体、DPI、文字缓冲和背景修复，避免整理布局后重新出现模糊或闪烁。
- 保留当前采集与归属逻辑，未接入另一分支上的ETW及图标缓存改动。
- 原生回归核验完整窗口、菜单、分页、DPI与设置行为，并从当前目录构建可交付包。

此前两个票据中的运行结果是原分支的历史记录；本票据记录当前目录的新验证结果。

## 验证结果

- 当前目录的7个原生目标27项通过；18窗口检查及分页、菜单、字体、背景、草稿保存通过。
- 子代理检查本轮生成的四页私有桌面截图，未发现截断、重叠、越界或底部按钮遮挡。
- 完整串行104目标得到553通过、2失败、7忽略。两项失败夹具依赖旧固定字号：DPI夹具
  改为独立查询系统消息字体；状态夹具采用服务与采集说明，在640DIP窄窗实际触发换行。
  两个目标分别重新通过；合并验证555项通过、0项未解决失败、7忽略，生产代码未为适配
  测试而回改。
- 严格生产Clippy及变更夹具all/pedantic通过，保留已有未使用测试helper的Rust警告。
- 编译采用incremental=1/jobs=2，复用E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target。

日志与截图：E:/RIIR/TrafficMonitor-rs-notes/ui-workspace-integration-20261130/。

## 交付

源码b5de72095ec8ed314d07d758fd090d27d995f481；正式ZIP位于
E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-b5de720-20261130-ui/。
包的12文件经清洁解压校验，未启动用户桌面的产品程序。
