# 简化错误处理

使用 thiserror 替换配置、历史、INI、导入与数据库更新错误的手写 Display/Error 实现，保留原类型、字段、提示文字、I/O kind 和 Windows 错误码恢复路径。共享采样错误同样使用派生实现标准错误接口。

WinUI 命令编排使用 anyhow 聚合底层错误，通过 ? 传递，在原有 UI 回复边界统一转成字符串。字符串形式的应用错误仍通过显式适配进入 anyhow；原生 API 保持 windows-result。配置格式、IPC 和恢复/保存顺序保持现有契约。
