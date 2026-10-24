# 20：独立审查后三项窄修候选

固定源码：`9fbbc94df4b3c03dce1e2c04d2e52b093f594f92`，相对初候选 `8b0c5980646ca6d9728f3204be5561fdaa42f85a`。本文只记录作者修复与必要验证；独立双轴 closure 和唯一 broad gate 由根代理安排，**不宣称审查已关闭，不闭 20/19/10，不修改原六 AC/Blocked by 或 31/48**。初候选、原日志、`ticket20-source-final-manifest.json`、原独立报告均保留，没有覆盖。

## 对应正式 findings

- Spec P2：`E:/RIIR/TrafficMonitor-rs-notes/ticket20-spec-review.md`，SHA256 `2896FFF3097F88F6A4BEDC324FEAE3341BFA8FE202989970A2415A9E535AAADC`。详情 HWND 自有 `SetTimer` 按导入的 `refresh_ms` 调度，创建时建立、应用已加载设置时替换、销毁前 `KillTimer`。移除依赖 desktop 250ms timer 的 skip gate；显式 `refresh` 立即执行，基础与 collector cadence 不变。私有桌面 fixture 从真实 HWND 的 WM_TIMER 读取投递，覆盖 100/200/700ms 及运行中替换；排除原生子控件自己的 timer，测试并非只断言配置常量。
- Standards 判断性 P2：`E:/RIIR/TrafficMonitor-rs-notes/ticket20-standards-review.md`，SHA256 `67A3AE168B535088B5CFF2C22E481CB292DA95F45B5C85683B7A8178B0C5EB3C`。新增具体的 desktop-user `ProcessImportWorker`：源读取、历史解析、设置预览、已确认设置的持久化与 native 值读取均在后台。UI 只读原生控件、确认 owned frozen preview、应用已加载的 native preferences；没有从 WM_COMMAND/轮询路径重读源或执行 settings sync_all。历史仍经原有串行 admission/Shutdown 队列，慢预览不进入该队列。
- Spec localization P2：`E:/RIIR/TrafficMonitor-rs-notes/ticket20-spec-localization-addendum.md`，SHA256 `EE7D532AE5F1E5A7F151BA1388C54BF86210375989346DA151E7DFB64AC76EB9`。新窗口标题/控件/确认/状态模板和导入摘要复用统一 catalog/text/format，补实际 English 条目；路径、legacy 字段、数值与原始错误作为原样参数。fresh English/Chinese 子进程在私有桌面检查真实按钮和确认模板，继续使用既有 next-start/fallback 约定。

## 关闭、晚到结果与退出边界

导入 worker 不保存 HWND，也不向 HWND post reply。未确认预览关闭时丢弃 receiver/worker，晚到 owned 结果释放且不写设置。确认后仅关闭导入窗口时，仍运行的桌面继续轮询 owned 写入结果；不激活窗口，settings 结果返回后才移交 history。等待 history durable reply 期间不接受第二次预览，避免旧结果混入新预览。整应用进入 ending 后停止应用晚到导入结果；worker Drop 只取消尚未开始的任务并断开回复，**不 join 慢 I/O，不保证 Rust 进程结束后后台 thread 还能完成写入**。已开始的确认写入在进程尚存时可以完成，只有实际返回持久化成功才报告完成，没有返回的写入不提供完成保证。现有已接收 history interval 的 shutdown/drain 保持独立。

受控 private worker backend 分别阻塞 prepare/read 与 confirmed/write，验证公开 poll 和关闭可返回、取消预览不写、确认后使用冻结源，丢弃晚到回复不访问 UI。额外在预览阻塞期间向真实 history handle 接收一个 interval 并关闭/finish，重读获得 1/2 bytes，证明已接收历史排空不等待 import read。

## Red/green 与最终必要验证

全部仍用外部 E target、jobs2/incremental0、locked/offline、默认 dev/test debug；未运行 full suite。

- `ticket20-review-spec-red.log`：旧候选无法产生详情自有 WM_TIMER，真实 red。
- `ticket20-review-spec-green.log`、`ticket20-review-ui-green2.log` 保留 fixture 早期失败：PeekMessage 的 HWND filter 也包含 child HWND timer；随后明确只统计目标 HWND，并在替换后对齐真实新 timer。`ticket20-review-ui-green4.log` 覆盖修后 timer/导入/异步 native 12 pass。
- `ticket20-review-standards-red.log` → `ticket20-review-standards-green.log`；最终 `ticket20-review-worker-final.log` 为固定源码 worker 两测试 2/0/0，包含阻塞预览期间 history drain。
- `ticket20-review-locale-red.log` 保留真实 English 窗口按钮仍为中文的断言；修后 fresh English/Chinese 原生控件与确认模板包含于 final native import harness。
- `ticket20-review-ui-green3.log` 保留一次并行 fixture 临时路径消失；导入 fixture 的唯一目录名增加进程内原子计数，避免仅以 Windows wall time 命名，未据此宣称已证明该次失败的唯一根因。
- 固定 `9fbbc94` 首次 `ticket20-review-targeted-final.log`：catalog 9 pass，现有 `localization_window` 在清理后 `SetThreadDesktop(original)` 报 `0x800700AA ERROR_BUSY`，后续 harness 因首失败未执行。`ticket20-review-locale-cleanup-diagnostic.log`：仅错误分支增加自有线程 HWND/class 枚举的临时 probe，未复现，因此没有取得错误分支剩余窗口证据；probe 已完全还原，未吞错误/跳过清理/改产品代码。
- 按根代理授权，仅一次原样 `9fbbc94` 必要补齐：`ticket20-review-targeted-retry.log` **8 harness / 31 pass / 0 fail / 0 ignored**（catalog9、native locale1、connections1、DPI1、详情 timer1、history7、import10、native import1）。**补齐通过不代表已找到或修复 ERROR_BUSY 根因**；未再循环求绿，根的唯一全 gate 将独立覆盖此边界。
- `ticket20-review-denied-final.log`：注入首次服务授权 1223 拒绝，1/0/0。
- `ticket20-review-clippy-final.log`：strict all-target Clippy 0；`ticket20-review-fmt-final.log`：fmt check 0。最终 source tree clean，无后续代码修改。

最终新清单：`E:/RIIR/TrafficMonitor-rs-notes/ticket20-review-final-manifest.json`，记录固定源码非 Markdown Git 对象摘要、三份正式报告和所有原始新日志 SHA256、测试执行文件的当次构建缓存指纹及上述未归因失败边界。构建缓存路径可被后续编译复用，日志/源码 SHA 与 manifest 才是本次证据指针，不把缓存文件路径当作不可变归档。

全部数据仍为自有 temp fixture，native 仅私有非输入桌面；未读/写真实用户历史、变更真实注册项或管理实际服务/UAC，也未运行公网下载、输入桌面/鼠标/系统 DPI/Explorer、实际 ETW/crash/CPU load 探针。
