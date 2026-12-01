# 用 rust-i18n 和稳定 ID 替换自写翻译层

Status: ready-for-human

## 实现

- 固定 rust-i18n 4.2.4（MIT）；运行时依赖包含许可宽松的 MIT/Apache-2.0 及 Zlib 组件，对应声明随现有包内 README 分发。当前 Rust/Windows 构建与测试通过，未开启外部语言文件加载。
- `locales/zh-CN.json` 和 `locales/en-US.json` 各 1,641 条消息，由 crate 编译内嵌。原来的 `src/localization/english.json`、运行时资源解析和自写 `{N}` 展开器已删除。旧词典的 1,631 条原始消息在两种语言中均逐字保留，仅把参数改成 crate 的 `%{argN}` 语法；额外提供错误兜底和本轮盘点的诊断标签/模板。
- 调用端使用固定 `ui.*` ID，不从译文在构建时重新生成键。初次分配时缩短少量 ID 以保留代码可读性，独立区分“构建”标签和带版本参数的“构建：…”模板，避免不同消息共用 ID。
- `Catalog` 从 rust-i18n 后端建立不可变启动语言视图，缓存文字以维持原生窗口回调所需的借用生命周期；参数替换交给 crate。显式 locale 防止测试/会话互相影响；初始化同步 crate 的当前 locale，保存偏好不改变当前进程语言。
- `language-settings.json`、原版语言别名、未知语言选择及导入记录格式保持兼容。旧收据的中文状态仅通过 `legacy_status` 解释；路径、进程名、皮肤标签及提供者错误原文不参与模板解释。
- 构建检查资源版本、ID、非空文字和参数集合；集成检查源代码引用及真实 crate 后端的全部消息。新增词典说明位于 `locales/README.md`。

## 验证

日志和回执均在 `E:/RIIR/TrafficMonitor-rs-notes/`。

- `rust-i18n-all-tests-20261201.log`：全量首轮 570 项通过，两个顶层测试失败、8 项默认忽略。失败分别为并行原生测试干扰进程级 USER 计数，以及旧皮肤测试仍按中文模板调用新 ID API。
- 托盘资源计数在独立进程中复现为通过（`rust-i18n-tray-isolated-20261201.log`）；使用已有隐藏子进程夹具隔离测量，保留原泄漏断言。皮肤测试改用与生产相同的 ID，并继续断言用户路径及花括号原文。
- `rust-i18n-final-regression-20261201.log`：desktop_exit、theme_skins、localization 和 total_today_display 共 47 项通过，包含上述两项复验。`rust-i18n-resource-final-20261201.log` 随最终资源 ID 再次通过本地化 12 项和皮肤 4 项；已执行的 572 项回归最终全部通过。
- `rust-i18n-baseline-equivalence-20261201.json`：对照迁移前 `d27cf5351eba6588ea9b464167eb6204aa2d368d` 的全部原始词典，在中英文各 1,631 条消息上没有译文差异。构建标签/版本模板的分离另有定向断言。
- `rust-i18n-ui-en-20261201.log`：英文 720 DIP 的 18 个 WinUI 功能窗口自动化通过，126.96 秒；`rust-i18n-ui-zh-20261201.log`：中文同范围通过，130.45 秒。覆盖命名窗口去重/关闭重开/统一退出、皮肤草稿与保存、历史图形日历、Top 5 五项可见及设置确认读回。检查 ID 不泄漏，应用拥有的 XAML 文案不漏译；系统标题栏和滚动条仍按 Windows 的界面语言，不把它们算作应用缺译。
- `rust-i18n-clippy-20261201.log`、格式和差异空白检查通过。Clippy 只沿用此前四项样式豁免，没有新增 lint 豁免或 Cargo profile/增量环境配置。
- 任务栏占位观察脚本支持旧词典和新资源两种冻结源码版本；迁移前提交及本轮 `8dfad5a` 新格式的中英文源码回放均通过，含 12 个无效证据拒绝用例。新回放见 `rust-i18n-observer-replay-20261201.log`。

验证仅使用临时数据与私有桌面，没有修改用户数据、真实 Explorer、服务安装或系统网络。

## 交付

- 代码提交：`8dfad5a0c250a59e967cb87eef4a9b634be462dc`，发布构建使用干净的已提交源码。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/rust-i18n-package-20261201/TrafficMonitor-rs-0.1.0-8dfad5a0c250-1796140014897-windows-x64.zip`，5.33 MiB。仍为两个 EXE、README 和 PACKAGE.json；语言资源内嵌，未附加 DLL/MUI。
- SHA256：`966D0C5D61818234FBA62E25B76BCE01D2C620A8A60C1743A437BA24A10F167C`。
- `rust-i18n-package-20261201/receipt.json` 与 `extraction-verification.json` 确认四文件解压及内容哈希、源码身份和包外调试符号归档。该打包检查不启动真实桌面产品；界面运行证据为上述私有桌面自动化。
