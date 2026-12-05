# 使用 tempfile 收敛同步文件替换

Status: ready-for-agent
Progress: resolved
Implementation: complete
Acceptance: passed
Updated: 2026-12-05

- [x] 接入 tempfile，保留显式 sync_all 和 io::Error。
- [x] 合并同步设置/历史保存的重复临时文件管理。
- [x] 简化重复测试临时目录，保持失败、回滚及重试覆盖。
- [x] 更新分发许可并完成相关测试、Clippy 与格式检查。

17 处同步保存复用 persistence::replace_synced，覆盖显示、悬浮窗、皮肤、托盘、语言、登录、进程详情/刷新/排行、快捷动作、归属地设置、导入回执与主机/进程历史。三个重复的测试目录夹具及刷新失败用例改用 TempDir。

适配器通过 Builder::make_in 和标准库 create_new 创建同目录临时文件，在底层 File 上写入及同步，避免 tempfile 默认路径错误包装隐藏 raw_os_error。替换继续返回原始 I/O 错误；配置格式、验证、路径提示、历史备份/损坏文件保留、dirty 重试、导入回滚及按序保存保持原边界。固定所有权记录、数据库下载与服务更新事务保留。

新增回归验证首次创建、覆盖、目标文件被锁时旧内容保留、原始 OS 错误码、临时文件清理、无关文件保留、解除阻塞后重试及父目录缺失。既有失败注入改用文件共享锁或目标目录冲突；原来的未完成临时文件仍验证不会被误删。

验证：cargo test --workspace --locked --offline（串行执行测试）705 passed / 0 failed / 8 existing ignored；全工作区/全目标/全特性 Clippy（-D warnings）、fmt 与差异检查通过。Cargo.lock 仅增加 desktop 对已有 tempfile 3.27.0 的直接依赖，未升级其他版本；分发许可与历史持久化 ADR 已更新。

日志：`E:/RIIR/TrafficMonitor-rs-notes/tempfile-20261205/` 的 `tests.log`、`focused-tests.log` 和 `clippy.log`。默认错误包装的首次失败记录保留在 `first-pass-tests.log`；适配后的最终全量结果见 `tests.log`。
