# 任务栏绘制迁移

Status: ready-for-agent
Type: task
Blocked by: 03

使用 issue 05 的 `IDCompositionSurface` 迁移文字、背景、状态图表及排行区域，不能用 DC target 作为实时后端。保留任务栏 HWND、布局、预设和主题语义，将保存的透明背景设置映射为 GPU Alpha；验证抗锯齿边缘，避免文字笔画被透明键吃掉。覆盖监控项排列、悬停与右键、DPI、Explorer 重启恢复。完成后清点可删除的 GDI/GDI+ 依赖与旧代码。
