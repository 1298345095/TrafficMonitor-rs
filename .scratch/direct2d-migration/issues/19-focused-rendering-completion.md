# 清点 focused crates 迁移后的剩余绘制路径

Status: resolved
Type: task

## 范围与发现

用户要求继续 GDI → D3D11 / DXGI / DirectComposition、`IDCompositionSurface`、Direct2D DeviceContext 与 DirectWrite 的迁移，并利用 focused crates。

从当前 `818d293` 清点发现，保留的普通/BMP/PNG 悬浮窗、任务栏监控与排行入口已经共用 GPU Surface 和 `windows-canvas::DrawingSession`；旧 Win32 功能表单已由 `f9c1960` 删除，原来尚待迁移的原生控件不再存在。WinUI 表单与卡片交给 Reactor/WinUI 渲染。

生产代码中的 GDI 绑定只用于窗口区域、坐标、显示器和 WM_PAINT 验证，没有 GDI 文字/图像绘制、HDC 位图提交或 GPU 读回。测试的窗口采样与原生夹具保留。`windows-canvas::GpuDevice` 固定 feature level 11.0，`windows-text` 原生失败时 panic，因此继续保留现有原生设备创建和 fallible DirectWrite 薄适配。

## 实现

- 皮肤解码完成后立即释放 WIC 工厂；仅供离屏预览使用的 WIC/Direct2D 工厂改在创建预览帧时创建。实时路径只保留冻结 BGRA、Canvas GPU 纹理、DirectWrite 与输入覆盖缓存。
- 移除隐藏控制器窗口残留的 GDI 类背景刷。
- 更新迁移清单，区分已删除的旧原生表单、保留的 GPU 显示与必要窗口管理 API。

## 验证

- `cargo fmt --all -- --check` 与 `git diff --check` 通过。
- `CARGO_INCREMENTAL=1 CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs/target cargo test --workspace --lib --tests --locked -- --test-threads=1`：74 组、656 项通过，8 项沿用原 ignored 标记，0 失败。包括硬件/WARP 的 Canvas/原生 GPU 背景像素对照、DPI/透明度/PNG 输入覆盖、设备恢复、WIC 离屏预览与私有桌面的悬浮窗/任务栏宿主回归。
- 同一 target 的 `cargo clippy --workspace --all-targets --locked -- -D warnings` 通过，覆盖产品、测试与示例的编译检查。
- 日志：`E:/RIIR/TrafficMonitor-rs-notes/windows-focused-crates/rendering-completion-1796258464547/`。未重新打包，也未进行真实 Explorer 的人工显示验收。

## Answer

保留实时显示的迁移已经完成；这轮清除了迁移后多余的资源与背景刷，并纠正旧表单仍待迁移的历史清单。必要的 Win32 输入/窗口管理、WIC 解码/软件预览，以及原生设备/DirectWrite 薄适配继续保留，没有新增依赖或改变硬件支持范围。
