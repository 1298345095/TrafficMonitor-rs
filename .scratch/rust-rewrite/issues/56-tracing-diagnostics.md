# 56: 迁移至 tracing 诊断管线

**What to build:** 按用户2026-10-25明确指示，将桌面、服务、watchdog及维护程序的日志迁移到tracing事件管线，评估并优先采用合适的成熟通用组件，保留既有诊断、轮转、运行/构建与崩溃关联契约。

**Blocked by:** [06：运行日志与调试入口](06-runtime-diagnostics.md)；[07：崩溃材料与构建关联](07-crash-artifacts.md)；[08：可选采集服务安装与启停](08-optional-collection-service.md)

**Status:** ready-for-agent

**阶段：** 用户明确授权的诊断实现迁移

**依据：** [已确认规格及2026-10-25补充](../spec.md#2026-10-25诊断实现迁移补充)、[项目依赖选择规则](../../../AGENTS.md#dependency-selection)。原06/07/08的历史实现与验收记录保持。

**Progress:** resolved

**执行状态：** 2026-10-25 tracing迁移双审PASS，固定6ec根fmt/strict all-target Clippy/serial tests均0，专属合并者按原六AC及父06/07/08已resolved完成闭票审计，Progress为resolved。原Status、Blocked by、历史06/07/08及本票实施/raw证据保留。

## 验收条件

- [x] 桌面、服务、watchdog及维护程序使用tracing事件管线；对格式化、过滤、writer及轮转评估成熟crate/现有依赖并记录实际适配结果。可保留薄的Event/RunLog兼容入口，通用基础设施与应用策略边界明确。
- [x] 保留必需的时间、级别、构建、运行编号、进程/线程、模块、操作、结果及适用Windows错误码等字段，沿用详细调试控制和关键错误不受其过滤的约定；关键操作/结果及供诊断消费的稳定语义不因迁移丢失或被静默改名。
- [x] 保留用户/机器级诊断目录及角色隔离，默认1MiB单文件、每角色跨运行最多8份日志，当前运行关联可定位且无关文件不被清理。采用合适的成熟按大小轮转后端；仍需自有应用策略时记录后端的实际缺口与最窄适配理由。
- [x] 正常/异常退出标记、构建及崩溃材料关联继续准确；写入/flush失败有真实反馈，明确并验证关键事件的丢失/阻塞/退出flush策略。确有崩溃上下文限制时可保留最小紧急I/O，说明其责任与不能依赖普通日志管线的原因，不据未写成功的目标路径声称成功。
- [x] 核对Rust1.85、Windows10/11x64兼容性、所选依赖及传递依赖的许可证与Cargo.lock；新增依赖对应实际所需能力，迁移不夹带无关应用行为、域兼容策略或权限变更。
- [x] 用真实隔离文件覆盖字段、写入/flush失败、debug过滤、大小轮转、跨运行保留、并发写入、角色隔离和退出/标记回归，并运行相关既有私有fixture；独立Spec/Standards双审及根组合门禁通过，记录真实执行范围，不把未执行的新SCM或当前输入桌面实测写为通过。

## Comments

2026-10-25：用户直接要求“迁移日志到tracing”，并要求其他通用基础设施优先评估合适的成熟crate、避免重复造轮子。此票是该具体已授权迁移的实现记录；通用依赖选择规则已写入项目AGENTS，领域兼容/Win32策略仍须由薄适配层保留。06/07/08原Answer、AC、构建与raw证据不改写；新的实现及验证须有独立身份。本次只有docs认领，没有runtime、构建、测试、服务或当前桌面操作；正式完成仍待本票六AC。

2026-10-25实施更新：独立 `codex/ticket56-tracing` 已完成真实 per-instance tracing/subscriber 管线，固定采用 MSRV 兼容的 flexi_logger 0.31.8 执行文件写入/显式大小轮转。保留 key=value 诊断消费及四角色语义；自有部分仅为 schema、严格预算、角色跨运行/进程内活跃路径目录和 marker。定向文件/并发/真实轮转失败、测试注入 write/flush、崩溃材料及不可见私有退出 fixture 已执行，详见[本次实施验证与明确边界](../evidence/56-tracing/verification.md)和[运行契约/组件缺口](../../../docs/diagnostics.md)。独立双审、最新根候选合并及根组合门禁仍待父任务完成；不提前标记 resolved，不更新原06/07/08历史结论。

## Answer

2026-10-25：canonical从cleanab9f30b ff-only合入受测 `6ec1a962f561b137ba47de4f815200ab0aa7afd9`。实际per-instance tracing Dispatch→动态subscriber→兼容schema Layer→flexi原始同步writer/checked rotation已核准；精确固定tracing0.1.44/subscriber0.3.23/flexi_logger0.31.8。原公共Event/RunLog、字段/debug/操作语义、运行/构建/退出/崩溃关联保持；当前文件有意改为_rCURRENT，实际path及新旧crash reader兼容明确。严格完整行预算、跨运行角色预算/进程内活跃目录是成熟后端实际缺口的最窄应用策略，未冒称跨进程租约；最小崩溃紧急I/O理由保留。

合并者独立FIFO重汇根原log为99目标、461 passed/0 failed/7 ignored、468 announced，逐行与根summary一致；fmt/strict/test均0，1156非MD对象摘要保持 `5F81A0F865540D6C773A98F16AAB6A32F66D5B5EFA3166AD9AF5101C14F67506`。原25定向/1ignored、已安装Rust1.85 locked lib+bins、许可证及两轴PASS支持原六AC，见[合流与闭票收据](../evidence/56-tracing/merger-acceptance-6ec1a96.md)。write/flush失败为真实隔离文件上的阶段注入，不是物理设备故障；没有新SCM/当前桌面/TUN/SAB或Win10/11双系统实测声明。本次仅FF及docs/身份/原日志核对，没有新build/test/native、清理或重写原始证据。
