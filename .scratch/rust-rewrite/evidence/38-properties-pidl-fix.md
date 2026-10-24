# 38 Properties：真实 GUI 对照与最小目标绑定修正

2026-10-24最终：专属merger已按原六AC合入final0ab1334 / runtimefc49并正式resolve38，总29 /48；226个非scratch对象、12交付raw和17真实GUI原件对已核，见[合流闭票记录](38-properties-merger-review.md)。以下送审 / 尚不改Progress为当时历史；所有旧失败和order/cache边界不覆盖。

基线为集成 `9e658859adfa7cc097286035beaa9a583aae7888`（含46本地化）。本次生产修改只涉及 `src/process_actions/native.rs` 的文件操作边界；不合入407行 debug GUI host 或旧诊断分支。

## 真实可见对照

根在用户 fresh 授权下运行一次冻结 GUI `bcc3e841a647e71cd6d20b1e5214f7dd8a8c901e`：helper27608 / birth134372978423106279，A36924 / birth134372978430171975，B40336 / birth134372978430571125。用户明确看到真实详情主窗；A Locate 正确选中原 frozen EXE；同A baseline 实际 production perform(Properties) 复现原“桌面 / 此项目的属性未知”，用户正常关错框。根此后只放行一次 control；同A显式绝对 PIDL 正确显示 process_actions_manual.exe 属性，用户正常关闭全部测试窗口。

两次 Properties 均在同一 worker38120，分别13ms /8ms。目标 raw-backslash 路径、文件hash、properties verb、mask0x50C、null owner、SW_SHOWNORMAL、每次STA guard及无worker pump相同；只将目标表达从 lpFile 改为 SHParseDisplayName 得到的 owned lpIDList / lpFile=null。BOOL成功/Dispatched仅是 native handoff，实际正反结果来自两份用户见证；没有 native HRESULT / S_OK / hInstApp 数值证据。

本次是同session固定顺序的一次对照，Locate先于baseline，control后于失败baseline及用户关闭；未随机化/重复来独立排除缓存和顺序效应。不声称 lpFile 在所有Windows上不合法或已证明Shell内部普遍根因，不保证所有handler/崩溃情形。官方文档仍允许 lpFile 或 lpIDList：[SHELLEXECUTEINFOW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-shellexecuteinfow)。

## 生产修正与回归边界

Locate和Properties现在共用同一次 SHParseDisplayName 与既有PIDL RAII所有权；Properties交给同一个 ShellExecuteExW 时使用明确的绝对 lpIDList，lpFile保持null。PIDL在同步handoff期间保持有效，先释放PIDL再退出同线程STA。mask/线程/guard、普通权限、日志、本地化、路径preflight与结束进程逻辑保持原样，不加服务特权接口或新public API。

私有 native-call callback 位于真实 file_action 构造路径：回归仅替换最后 ShellExecuteExW 调用，不复制参数构造或调用任何verb。旧构造先RED：捕获的lpIDList为空，测试失败。修正后GREEN：实际传入PIDL只读还原的canonical路径和卷/文件ID均等于own test EXE，lpFile=null；null及空Desktop PIDL负控不能冒充该文件。此测试锁定目标绑定，不替代上述真实Properties见证。

验证范围为新增只读native边界1项及既有非UI process_actions5项，共6 passed /0 failed；没有重跑当前桌面GUI、Properties、service、CPU或native End试验。首轮all-target strict Clippy发现测试模块位于后续函数之前，已移至文件末尾；原失败日志保留。最终 `cargo fmt -- --check`、`cargo clippy --offline --all-targets -- -D warnings`、`cargo build --offline --bins` 均Exit0。未改Cargo/dependency；不把旧252/0/6冒称本次全suite重跑。

原始RED/GREEN与检查日志在外部notes：`fix38-properties-pidl-{red,green,actions,fmt,clippy,fmt-final,clippy-final,build}.log`；RED源码/patch也单独保存。RED命令为 `cargo test --offline --lib properties_handoff_binds_exact_filesystem_item_without_invoking_shell`；GREEN同命令及 `cargo test --offline --test process_actions`。均jobs2、独立external build target `build-fix38-properties-pidl`，没有执行真实verb或启动应用GUI。

## 原件及清理

外部归档 `E:/RIIR/TrafficMonitor-rs-notes/ticket38-properties-gui-bcc3e84-run01-analysis/{SUMMARY.md,inventory.json}` 保留17原件/副本对（14 raw加3 frozen source/receipt），SHA逐一相等；inventory SHA256 `7fbb8826c5f44d00c66a27edd1facd7ffd6c99384d76d66f707a1a1d38b133c5`。原raw两目录及旧失败/console/GUI包均保留。

A/B均stdin EOF正常Exit0，helper retained原handle Exit0；normal_finish deadline_incomplete=false，0 terminate操作。EXE hash6810533c1fd61fa27310001cadec3078d592c232f6ba2990b739d31aea27f316、target3525e8a8cf00aceb924dae22ec5f81fcea52b864e3039e4aae62d0f618ac3d3f前后不变。Locate日志中共用mask字段并非该Locate实际API参数，实际仍为SHParseDisplayName/SHOpenFolderAndSelectItems。

此前原manual Cancel/End未执行的记录保持；本次不预勾原六AC、不改Progress或resolved数量，闭票由根逐项审核。

## 独立复核及作者尾部（2026-10-24）

固定base9e658859、candidate `fc49b2301f2be5d77e7550b94c6a0b2492d1ae11` 的两正式独立轴均PASS /0发现；原报告逐字收录为 [Spec](38-process-actions/properties-spec-review.md) / [Standards](38-process-actions/properties-standards-review.md)，两轴未互读报告。原SHA分别 `961a5bfae52b6a8c9b2d2c15116091d23e6a4410e3477aacc3120dccd9c3154b` / `b0857db985b5f8106b8bfc3fec8430904cc7529dbfb43590bccf54138dd448a5`。原作者[delivery receipt](38-process-actions/properties-delivery.json) SHA `c944cc78d48b4f44f7c9b0ff03aa3487307fbec0ad8e08954e0d450bd3e478b2`，其中12份raw身份已重新只读核对相符；旧收据不改写。

Spec依原六AC确认：旧native own-child End/Cancel/birth/exit及private UI denial/history，加新真正GUI Locate/Properties和路径失败证据，足够推荐集成后闭票。上述“不预勾”是送审时状态；现作者已按原六项完成证据勾选，Progress仍留唯一merger正式落地。没有给原票增加“所有动作须在本次可见GUI重复”的门槛，也没有声称bcc做过End。尾部只改docs/evidence；runtime/src/tests/Cargo/build/examples等与fc49逐对象核对不变，不重跑gate或执行任何新原生/UI动作。
