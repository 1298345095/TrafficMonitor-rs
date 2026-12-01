# 无皮肤悬浮窗迁移

Status: resolved
Type: task

## 目标

将普通悬浮窗的 GDI 文字测量、背景及文字绘制替换为 DirectWrite 和 Direct2D，保持原生窗口行为。

## 实现

- `src/floating/direct2d.rs` 拥有文字工厂、格式和 DC target；绘制资源随窗口线程存活。
- `src/floating/native.rs` 将无皮肤测量和绘制交给 renderer；旧字体只用于尚未迁移的皮肤。
- 继续使用 Buffered Paint 提交完整帧；绘制失败通过 tracing 报告，并放弃失败的缓冲帧。

## 验证

- 新增的 3 个真实 Direct2D 位图测试通过：96 / 144 / 192 DPI 的多行、多列、中文标签与文字边界；读数由长变短清除旧字；切换 DC 与重建 target；故意触发错误绘制状态后丢弃 target 和画刷，下一帧恢复。
- `cargo test --test floating_window --test display_projection --test display_settings --test floating_import --test legacy_skins --test theme_skins ... -- --test-threads=1`：29 项通过。真实 HWND 验证使用私有非输入桌面，没有启动产品主进程或操作用户设置。
- `cargo clippy --lib ... -- -D warnings`：沿用之前的 4 项兼容抑制，再临时抑制上游 `doc_markdown` / `needless_pass_by_value` 后通过。未修改仓库 lint 配置。
- 完整 `--lib --bin TrafficMonitor-rs` 严格 Clippy 未通过：上游 ETW 的 2 项警告，以及桌面组合层、原生进程详情窗口的 20 项警告仍在。涉及文档、值传参、冗余字段、函数长度、return、分号、指针转换、类型转换和条件表达式；均位于本次未修改的文件。不能把全项目 Clippy 记为通过。
- `cargo check --all-targets --locked`：通过。未修改的进程详情 fixture 仍有 `disable_process_lookups_for_test` 未使用警告。
- 私有桌面测试新增在皮肤切回普通外观的同步 `WM_WINDOWPOSCHANGED` 中强制重绘，验证布局在重入前已有效。

## 后续

这是提交 `3ce42d7` 的历史回执。该阶段使用 Direct2D DC 互操作；后续用户确认改用完整 GPU 架构，普通悬浮窗的实时后端由 issue 05 替换，正式绘制目标为 `IDCompositionSurface`。皮肤和任务栏继续由 issue 02–04 跟踪。
