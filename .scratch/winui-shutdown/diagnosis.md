# WinUI 关闭断点与 GPU 验证（2026-12-04）

## 结论

已捕获终止进程的 `0x80000003`，位置为 Windows App Runtime 2.7.0.0 的
`dwmcorei!CD3DDevice::~CD3DDevice+0x3ea`。底层设备最后一次 `Release` 返回 4，
该路径先调用 `DebugBreak`，随后进入 `E_UNEXPECTED` 失败路径。

MacType 注入是本机已验证的触发条件：同一二进制改用 MacType 现有排除名单中的
`node.exe` 文件名后，模块清单没有 MacType，连续 20 次保留窗口关闭场景通过。
用户批准后，仅在 `C:/Program Files/MacType/MacType.ini` 的 `[UnloadDll]` 下加入
`TrafficMonitor-rs.exe`。随后正式文件名的同一场景通过，模块清单确认未加载 MacType。
不需要重启 Windows，完全退出并重新启动 TrafficMonitor 即可生效。

MacType 当前上游 `HookRenderTarget` 对 `GetFactory`、`GetDevice` 返回的引用未配对
`Release`，与这次设备引用未清零的栈一致。此源码观察支持上述机制，但没有把安装的
MacType DLL 反编译到该函数逐条比对。安装版本：加载器 1.2025.609.1、核心 1.2025.409.1。

上游源码：
https://github.com/snowie2000/mactype/blob/05052e88c7ce134f93b66db95132284a1ed10de7/directwrite.cpp#L409-L435

之前的 `RPC_E_WRONG_THREAD` 日志也存在于通过的运行中，不能作为本次终止异常的根因。
去掉 UI Automation 后仍在第 3 次复现相同栈，因此也不是测试线程的 UIA 引用释放顺序。

## 证据与复现

所有冻结二进制、探针源码、日志和转储保存在：
`E:/RIIR/TrafficMonitor-rs-notes/winui-shutdown-20261204/`。

- `veh-batch/results.json`：原场景第 6 次触发断点。
- `veh-batch/breakpoint-6.dmp`、`fatal-dwm-symbols.log`：有真实 OS 异常上下文和匹配的公开符号。
- `no-uia/results.json`、`breakpoint-3.dmp`、`fatal-stack.log`：无 UIA 仍触发同一析构断点。
- `mactype-excluded/results.json`：同一二进制排除 MacType，20/20 通过。
- `mactype-excluded/modules.log`：排除版本未加载 MacType，仍使用系统安装的 Runtime 2.7。
- `product-name/result.json`、`modules.log`：批准的配置实际生效，正式文件名通过。
- `mactype-excluded/MacType.ini.original`：原配置备份；`MacType.ini.proposed` 为已应用版本。

最小复现仍可通过未排除的冻结测试副本运行：

```sh
E:/RIIR/TrafficMonitor-rs-notes/winui-shutdown-20261204/no-uia/winui-test.exe \
  app::modern_ui::native_tests::shutdown_retained_feature_windows \
  --exact --ignored --nocapture --test-threads=1
```

异常是偶发的，需要重复运行。探针只记录断点并返回继续异常搜索，不吞掉异常。
所有临时探针已移出项目源码，保留在上述调试目录。正式产品不增加异常拦截或延时退出。
若直接运行 Cargo 生成的哈希文件名原生验收程序，它不会匹配产品文件名的排除项；
手动验收应使用单独冻结目录中的产品文件名，并检查进程模块。

## GPU 修复

提交：`857baad Preserve antialiased skin edges and tolerate GPU rounding`。

- 皮肤输入 mask 的布局裁剪范围增加一物理像素边缘余量，保留 alpha 为 1 的真实可见像素，
  仍保留字形周围与内部的透明空隙。
- 悬浮窗设备重建差异为单个像素各颜色通道相差 1；任务栏差异为两个颜色通道相差 1。
  两处设备重建比较允许每通道一级量化差异，仍比较所有像素以检测旧数字残留。
- 改变 atlas 偏移的坐标换算没有消除差异，实验已撤回。
- `cargo test --workspace --locked --offline`：685 通过，8 个显式原生测试忽略，无失败。
- 工作区 fmt、全目标 Clippy（`-D warnings`）通过。

## 原生验收结果

MacType 排除后的完整 WinUI 编辑、保存、隐藏、重开与统一关闭场景通过，耗时
227.50 秒，退出码为 0，未记录到断点。覆盖 17 个功能窗口的打开、去重、关闭与重开，
以及设置/hover/功能窗口的统一销毁。日志见 `mactype-excluded/full.log` 与
`full-result.json`。
