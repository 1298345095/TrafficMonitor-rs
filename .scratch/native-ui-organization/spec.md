# 按原版整理界面与菜单

Updated: 2026-12-04
Progress: resolved

原版参照的菜单分组、选项分类、字体与刷新整理已接入主线，见 [集成票据](issues/03-current-workspace-integration.md)。原 Win32 设置与功能表单随后由 Reactor/WinUI 替代，按 [ADR 0012](../../docs/adr/0012-retire-win32-forms.md) 退休；不再继续修改旧表单布局。

当前界面保留日常监控、窗口显示、选项和退出入口；窗口细项、进程功能、导入与诊断归入对应入口，保留命令、状态与恢复行为。六页主设置及功能窗口使用分组布局，切页不丢弃草稿，显式应用才保存。

当前实现与验证见 [WinUI 规格](../modern-ui/spec.md) 及 [功能窗口证据](../modern-ui/feature-windows-evidence.md)。本轮界面整理已经结束；服务、网络、休眠和日常稳定性仍由 [主线集成验收](../rust-rewrite/issues/22-first-preview-acceptance.md) 跟踪。
