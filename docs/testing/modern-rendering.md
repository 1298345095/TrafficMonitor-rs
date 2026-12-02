# 现代渲染验证

## 自动化

使用 Windows、Rust 1.95，启用增量编译，并串行使用既有固定 target 目录。分支的 Windows validation workflow 运行原有全部检查，同时增加现代显示回归。

```powershell
cargo +1.95.0 check --all-targets --locked
cargo +1.95.0 test --locked --lib -- --test-threads=1
cargo +1.95.0 test --locked --no-fail-fast --test taskbar_appearance_native --test taskbar_display --test floating_window --test xml_skins --test skin_personalization --test total_today_skins -- --test-threads=1
```

`graphics/tests.rs` 使用真实 WARP/Direct2D 像素读回，覆盖预乘 alpha、source-over、透明背景灰度文字、96/144/192 DPI 边界、WIC 图片 DPI 与源像素裁剪、绘制失败后的后续帧、设备替换后字体复用，以及 device-removal event 的一次消费。测试人工置位已注册的内核事件来验证通知处理；真实驱动重置仍属于桌面验收。

任务栏回归检查最近成功提交的 snapshot：pending 更新不提前替换文字和命中区域；相同内容不重复提交；同步 WM_PAINT 重入只标记待处理；图表重绘不增加观测。`render_submitted_frame` 重放已提交数据到独立离屏目标，验证内容与布局。实际桌面合成输出另按下表检查。

浮窗回归验证首个完整帧的提交序号、内容变化与稳定几何、整体 alpha、BMP mask、PNG 原始 alpha、样式切换、锁定和恢复入口。PNG/穿透的 layered 呈现与普通 Composition 呈现分别检查。

WIC 图片回归生成带有效 alpha 掩码的 V5 BMP，通过真实 WARP/Direct2D 的 Frame 图片入口，检查 opaque 策略下源 alpha 为 0、128、255 的像素均保留原始 RGB 和不透明输出。同一设备上交替使用源 alpha 与 opaque 入口，检查两种缓存策略相互独立。既有 NativeSkin BMP 用例覆盖生产加载、mask 与文字布局，PNG 用例验证源 alpha 保留。

浮窗和主题的原生测试由专用 GUI 线程拥有私有桌面、HWND 和图形资源。测试完成后先销毁应用窗口、退出 GUI 线程，再由调用线程验证自身桌面未改变，并检查 `CloseDesktop` 成功。这与既有进程详情 DPI fixture 一致；[Windows 回归日志](https://github.com/1298345095/TrafficMonitor-rs/actions/runs/46795671415)记录了 COM apartment 已结束后仍保留的 `SystemUserAdapterWindowClass`，该系统辅助窗口随线程退出释放。

## 真实 Windows 桌面验收

执行时记录 Windows 版本、显卡/驱动、缩放比例、任务栏宿主类型、采样间隔和使用的皮肤。此列表须在有可交互桌面的 Windows 环境完成。

| 场景 | 观察结果 |
| --- | --- |
| 100%、125%、150%、200% DPI；跨屏移动 | 文字清晰、没有二次缩放，窗口尺寸、baseline、数字与单位完整 |
| 浅色/深色/透明任务栏 | 透明背景与灰度字边正确；透明空白能 hover、右键和双击 |
| classic/native bridge、副屏、自动隐藏、纵向任务栏 | 原有占位、隐藏与恢复策略有效，任务栏按钮区无累计缩短 |
| Explorer 重启与任务栏重建 | 自有 child/target 恢复，浮窗和采样继续工作，图表历史保持 |
| 普通浮窗与 BMP mask | 首帧完整，遮挡/曝光后正常，mask 外点击落到下层窗口 |
| PNG 皮肤与透明孔洞 | 半透明边缘和源 alpha 保留，零 alpha 孔洞的输入行为一致 |
| 穿透模式覆盖另一个进程的窗口 | 下层应用真实收到点击；托盘恢复后浮窗重新可交互 |
| 显卡设备重置、远程会话切换、恢复显示 | 静态画面也能在原有 timer 周期内触发恢复，全部 surface 重绘 |
| 首帧、关闭浮窗、全局退出、反复创建 | 无空白首次显示、RefCell 重入 panic 或队列退出挂起 |
| 固定内容与变化内容分别驻留 | 记录 CPU/GPU、working set 与唤醒；固定内容无持续 draw；PNG兼容路径单独统计 |

合成输出可用实际桌面截图或 Windows Graphics Capture 取证。窗口 HDC 的 GetDC/BitBlt 不承担 Composition 屏幕输出证明。
