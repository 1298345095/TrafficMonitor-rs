# 16 — 原版宿主配置导入验证

2026-10-17，在独立 worktree `resume16-import`、分支 `codex/resume16-import` 实施。起点为集成分支 `2c14f86`，先后合入 `codex/rust-rewrite` 的 `01ca895`、`8788432` 和 `d59b28a`；没有修改真实原版数据或真实用户的新设置目录。

## 可见流程与数据契约

- 桌面/任务栏菜单“导入原版配置…”打开原生窗口（命令 41100；预览 41101；控件 2200–2202）。默认 `%APPDATA%/TrafficMonitor/config.ini` 仅为候选；用户可输入便携版或备份文件的完整路径。
- 先读取选中的快照，展示规范化的实际来源、编码、现有值、导入后的值及待生效项目，再由原生确认框提交。取消不提交设置。历史流量继续使用 18 的独立入口。
- UTF-8 BOM 按 UTF-8 读取；无 BOM 按原版的 Windows ACP 规则读取，记录实际代码页。节/键大小写敏感；选择第一个匹配节后，遵循固定 Lite `IniHelper::_GetString` 的“先查整节 `newline+key+ASCII-space`，找不到才查 `newline+key+'='`”规则。因此 `key=500` 后接 `key = 2000` 采用 2000，不是笼统的首键优先；缩进/仅制表符分隔的键不匹配这两种格式。原始字节、所有解析值及重复/失败/未生效状态均保留。
- 独立文件 `host-settings-import.json`（版本 1）保存最后选中的原始字节、来源、编码、各项状态以及各设置组的值记录。应用不监视、不持续读取原版目录。重启后界面可查看上次导入记录。
- 首次确认后映射已出现的可用值；未出现的键不改变新版设置。再次导入默认保留与上次记录不同的新版设置组；勾选覆盖后才会替换这些组内的映射值。每个组的当前值记录也覆盖尚无映射值的组，以便后续新增映射时分辨用户的新修改。
- 当前显示映射：监控项掩码与 Lite 顺序、250–3000 毫秒采样间隔、自动/固定字节单位、自动比特单位、内存百分比。位 ID 与排序序号分别映射，GPU 为 bit 4/ordinal 4、CPU 频率为 bit 11/ordinal 7；只有当前 `MonitorItem::ALL` 中已实现的项才会应用。
- 当前提醒映射：流量与内存提醒开关、阈值和流量单位。启动检查更新开关也映射；旧项目的更新源不充当 Rust 项目的发布源。设置保存后，现有原生显示、提醒和更新控件立即读取；启动检查开关下次启动生效。
- 未有精确等价的内存已用/可用格式、固定比特单位、旧网卡描述、主悬浮窗/皮肤/字体/颜色等值保持“未生效”及原值，供各后续功能实施时采用。不存在静默丢弃。
- 保存采用先保留快照、再逐组保存并写入结果的顺序；各文件原子替换。部分保存失败会逐项报告，不宣称跨多个设置文件的事务原子性。文件错误包括来源、目标及操作系统原因；保留真实 Windows 错误码供日志使用。

## 初次候选验证（8788432）

公共测试边界为 `HostSettingsImport::read`、`HostSettingsStore::{preview,commit,retained}`、现有设置存储重读，以及原生来源/确认/结果控件。TDD 的失败和通过记录位于 `E:/RIIR/TrafficMonitor-rs-notes/resume16-*.log`。

- `tests/host_settings_import.rs`：当时 10 个行为测试覆盖原版代表性配置、来源字节不变、显示顺序与单位、重启重读、未知设置保留、重复导入与新版修改保护/明确覆盖、提醒/更新偏好、无 BOM ACP 文本、重复节/键、失败值、不可解析/缺失文件、目标不能写入和部分未生效项目。混合空格格式的查找优先级由下面独立复核补充纠正。
- `tests/host_settings_window.rs`：在私有不可见 desktop 的子进程中使用真正的 Win32 控件，验证缺失来源、输入实际来源、取消确认、确认提交、结果展示、显示控件重读、提醒引擎立即生效与更新开关重读。没有切换用户输入 desktop，没有接触真实任务栏。
- `cargo clippy --all-targets -- -D warnings` 通过。
- `cargo fmt --all --check` 及 `cargo test --all-targets -- --test-threads=1` 通过；101 个测试通过、1 个既有 crash probe 忽略。最终记录为 `E:/RIIR/TrafficMonitor-rs-notes/resume16-all-tests-final.log`。构建输出位于 `E:/RIIR/TrafficMonitor-rs-notes/build-resume16`，后续命令使用 `CARGO_BUILD_JOBS=2`。
- 全量回归曾发现测试清理阶段将 GUI 线程切回旧 desktop 时返回 `ERROR_BUSY`；导入断言均已通过。测试修正为由独立子进程持有 private desktop 至退出，让 Windows 回收其 GUI helper 与 desktop 资源。修正后全量回归通过；没有借此改变产品行为。

本票没有把原版配置导入真实用户存储，也没有修改已安装原版程序或 Roaming 数据。24 的主悬浮窗等新功能在合入时继续映射已保留的值；这些功能的运行验证由各自票据记录。

## 集成接续

- 已合入 27；其 bit 11/ordinal 7 导入、持久化重读及原生设置控件由下面补充用例验证。24/28 尚未合入此候选，不声称验证其未合入功能。
- 24 的实施者负责把已保留的 `[config]` 主悬浮窗偏好作为具体设置组接入预览、提交、状态及首次 pending 值生效；后续本地修改必须受同样保护。
- 28 为显示设置增加持久化 GPU 选择后，构造导入候选时须沿用当前的 GPU 选择，不能因 `DisplaySettings::new` 而复位。原版固定 Lite 没有等价的 GPU 选择键。

## 独立复核修正（d59b28a；待独立复核）

独立复核发现两个真实缺陷，候选撤回完成状态，修复后等待同一复核方重新检查；本记录不表示已经获准合入。

1. **混合格式重复键。** 原先“首键优先”的描述和实现不准确。按固定原版 `IniHelper.cpp:374–414`，第一节中先搜索 `newline+key+ASCII-space`，没有节内匹配才搜索 `newline+key+'='`。新增字面配置的行为回归先得到 500（失败），修正后 `monitor_time_span=500` 加 `monitor_time_span = 2000` 得到 2000；并覆盖反序、全等号格式、制表符、缩进和重复节边界。原始字节及非采用行仍然保留。校正了本文和共享迁移研究笔记中的首键优先表述。
2. **日志结果受原文影响。** 原先按 `summary.contains("失败")` 判断日志等级/结果，会把成功来源 `失败来源.ini` 或值 `skin_selected=失败皮肤` 报为 WARN / partial_failure。新增实际桌面程序边界回归：在私有不可见 desktop 上由菜单打开原生窗口、输入来源、发出预览按钮消息并确认，随后读取实际运行日志。回归先观察到错误分类；现在 `SettingsImportResult.has_failures` 明确传递验证/保存失败状态，桌面在真正的应用失败时设置此标记，日志按此标记产生 INFO / completed 或 WARN / partial_failure，不扫描来源路径/值/报告内容。修正后的实际事件为 INFO / completed，设置保存成功且原始字节不变。
3. **27 的合入验证。** 新增两份字面配置，分别使用掩码 2048（仅 bit 11）和掩码 2051 / 顺序 `7,1,0`。重开用户数据/设置存储后分别得到 CPU 频率，以及 CPU 频率、下载、上传的顺序；私有原生导入窗口测试也检查相同顺序已进入真实设置控件。

修复验证材料位于 `E:/RIIR/TrafficMonitor-rs-notes/`：`resume16-review-spacing-red.log`、`resume16-review-log-red.log`、`resume16-review-import-native-green.log`、`resume16-review-fmt.log`、`resume16-review-clippy.log` 和 `resume16-review-all-tests.log`。后者在已合入 `d59b28a` 的分支通过全套 **108 个测试**，2 个既有忽略项分别为有意独立运行的 crash probe 与 27 的人工 CPU 负载观察。定向测试为 12 个导入行为、1 个原生控件用例及 4 个实际桌面/退出用例。使用 `CARGO_BUILD_JOBS=2`，仅在各命令进程中加入 SDK RC 工具路径 `D:/Windows Kits/10/bin/10.0.26100.0/x64`，没有全局环境修改。

## 09 合入后的组合验证（d702809；修正仍待独立复核）

按集成方要求，`d702809` 通过 `86ba37d` 合入独立分支；没有冲突，也没有改动 `79a1eb7` 的导入/日志修正。新增的进程监控、服务及 Cargo/lib 接入通过 `cargo check --all-targets`。随后只运行受影响的导入、原生控件、实际桌面/服务面板、进程采集模型与服务管道测试，共 **30 个通过、0 个失败**：`desktop_exit` 5、`host_settings_import` 12、`host_settings_window` 1、`process_monitor` 2、`service` 10。没有重新运行不变源码的整套回归。记录为 `E:/RIIR/TrafficMonitor-rs-notes/resume16-after09-check.log` 与 `resume16-after09-focused.log`；SDK/构建 jobs 仍仅为命令进程内设置。未安装/启动/修改实际 SCM 服务，未使用真实桌面或用户数据。

## 独立复核批准与集成

2026-10-17，独立 merger 对固定候选 `f5baead4113e1d5671b4176a00810f3da5af7e40` 复核。初次 Standards 轴没有实质发现，Spec 轴的混合空格重复键 P2 及额外日志分类缺陷均已由 `79a1eb7` 修正，窄范围重新检查通过：字面原始行的选择符合固定 Lite 的整节空格格式优先查找；实际导入日志按 `has_failures` 标记分类，来源路径和原始值不影响成功/失败判断。所有原始字节和未采用项仍保留。复核同时检查 27 的 `MonitorItem::ALL` / `cpu-frequency` key、bit 11 / ordinal 7，以及保存重开和真实原生控件的回归覆盖。24/28 尚未合入，不计入本票验证。

候选通过 `1bca08eadf2cd9bce456c5b2908322089494c0e5` 无冲突合入集成分支，保留已有 09/21/27 及其实际运行材料。集成上重新执行 `cargo fmt --all --check`、`cargo check --all-targets` 和导入相关的 **18 个测试**（`host_settings_import` 12、`host_settings_window` 1、`desktop_exit` 5），全部通过。日志为 `E:/RIIR/TrafficMonitor-rs-notes/16-merger-fmt.log`、`16-merger-check.log`、`16-merger-focused.log`；输出目录为 `E:/RIIR/TrafficMonitor-rs-notes/build-integration`，jobs 2 和 SDK RC PATH 均为命令进程内设置。合并没有引入源文件冲突或新行为修正，因此沿用上面的 108 个全套通过记录和 09 合并后 30 个受影响测试记录，没有重复整套回归。测试只使用独立数据目录和私有不可见 desktop，没有实际 SCM/用户桌面/DPI 操作。票据 16 验收完成。
