# 第一批canonical合流与50/51/53原六AC闭票审计

2026-10-25。专属合并者从clean canonical `0bab05d6d85eadee8bcd150b4e676927bf881775` ff-only合入根已受测、源未变的 `bb45deafdac142f4415adca8da2c187e943c097d`。本次只复核Git身份、原报告/日志和原六AC，合入后只补Markdown；没有重复build/test、native、当前输入桌面、系统主题/DPI、SCM/服务/网络或清理操作。

最终范围：50/51/53/55功能、43后端、10 deferred-mapping helper、51 direct-desktop fixture/example模块接线及现行AGENTS/规格56文档。52/54/56实现不在该源码中。仅50/51/53正式resolved，总数34/56，原48主线31/48；Status与Blocked by不改。父24/26/16、05/24/30/31/16、26/16分别已resolved，未使用先行编码例外替代本次闭票条件。

## 唯一成功根组合门禁和独立重汇

根在cleanbb45、独占 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target` 执行；[result](E:/RIIR/TrafficMonitor-rs-notes/first-batch-root-bb45dea-result.json)记录2026-10-25 09:51:29.7610010→09:55:37.1776006 UTC，前后HEAD均bb45、afterStatus为空、sourceUnchanged=true。

| 检查 | 命令 | 退出及原log SHA256 |
| --- | --- | --- |
| 格式 | `cargo fmt --all -- --check` |0；空log，`E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| 严格全目标 | `cargo clippy --locked --offline --all-targets -- -D warnings` |0；188B，`F369C1E0D986B592285F96C1114472120C6E5C4FAC6710CC9D47A00AD8CC3745` |
| 全目标串行测试 | `cargo test --locked --offline --all-targets -- --test-threads=1` |0；70,739B，`0F37F8480413B1591C42114B60D599E1A473BD37CB2C7054CB717344B19CEC1D` |

合并者独立读取[原测试log](E:/RIIR/TrafficMonitor-rs-notes/first-batch-root-bb45dea-tests.log)：case-sensitive `Running`与result按FIFO关联，另用独立announced FIFO核对每目标。得到 **99 harness /453 passed /0 failed /7 ignored /460 announced**，measured/filtered均0；未配对队列为空、每目标总数均一致。99行目标/EXE/起止行/状态/计数与[根summary](E:/RIIR/TrafficMonitor-rs-notes/first-batch-root-bb45dea-summary.json)逐项一致。未额外叠加子进程重复或作者历史定向计数；7个既有ignored未当作通过。

本次相关outer目标：desktop_exit9、floating_import7、floating_window4、host_settings_import21、host_shortcuts9、host_shortcuts_native1、localization_window1、process_shared_theme2、taskbar_display19、theme_skins4，均0失败；tun_fixture example4亦通过，其中自有loopback协议case不等于实际TUN验证。

## 源码/合流身份与独立双审链

bb45的1118个非Markdown Git树行摘要为 `4390826925113AA09EE4A293E08E0C0898E87479F64C2B87F581BB213DA3741E`，由合并者独立核准。算法：`git ls-tree -r`原顺序，忽略大小写排除`.md`路径，UTF-8行以LF连接并保留末尾LF。后续闭票收据只改Markdown，必须保持该摘要；JSON证据本来就在该身份中，不冒称与早期功能源码的整个非MD树相同。

完整父/冲突/排他blob/1290项English语义并集身份见[首批组合审计](20261025-first-batch-composition.md)。该审计及所有先前收据未改写。原五个手工冲突均保留双侧独立契约；51 MoreInfo保留进程名字/速率、today与共享外观，50 alpha/bounds/recover、53全settings回滚和55 Rc/fallback均保持。两轮模块修正只加desktop_exit两行及三个example六行；删除这些新增声明即可恢复之前相应文件，50正文ready/capture/assertions未被替换。

独立审查链均按其固定提交/窄范围接受，不把早期报告冒称覆盖后续delta：

| 范围 | 独立报告与结论 |
| --- | --- |
|50原实现/发现关闭 |原[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket50-spec-review.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket50-standards-review.md)的恢复P2/诊断码P3由[Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket50-spec-closure.md)/[Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket50-standards-closure.md)关闭；631/916及真实merge交汇有明确身份。 |
|50正文fixture |[Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket50-spec-gate-fix-closure.md)、[final addendum](E:/RIIR/TrafficMonitor-rs-notes/ticket50-spec-gate-fix-final-addendum.md)、[Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket50-standards-gate-fix-closure.md)均PASS；780d interim原件及b48 manifest保留。 |
|50语言清理/归因 |原[Spec language review](E:/RIIR/TrafficMonitor-rs-notes/ticket50-spec-language-cleanup-closure.md)的证据归因P2由[qualification closure](E:/RIIR/TrafficMonitor-rs-notes/ticket50-spec-language-cleanup-qualification-closure.md)关闭；[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket50-standards-language-cleanup-closure.md)PASS。probe15完全撤回，不作为reversal或baseline；实际RED13、compiled GREEN14及独立fresh19/20/22仍支持最窄生命周期修正。 |
|51实现及聚合清理 |原[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket51-spec-review.md)PASS；原[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket51-standards-review.md)P3由[Spec cleanup](E:/RIIR/TrafficMonitor-rs-notes/ticket51-spec-closure.md)/[Standards cleanup](E:/RIIR/TrafficMonitor-rs-notes/ticket51-standards-closure.md)关闭。最终db79保留已审功能行为。 |
|51 fixture/example接线 |两行修正[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket51-spec-desktop-fixture-closure.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket51-standards-desktop-fixture-closure.md)及六行修正[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket51-spec-examples-closure.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket51-standards-examples-closure.md)均PASS；selected compile不能冒称当时全gate。 |
|53实现及locale |原[Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket53-spec-review.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket53-standards-review.md)，locale P3的[Spec closure](E:/RIIR/TrafficMonitor-rs-notes/ticket53-spec-closure.md)/[Standards closure](E:/RIIR/TrafficMonitor-rs-notes/ticket53-standards-closure.md)均核准。原929933/新9D6F manifests及原日志保留；CRLF checkout与Git LF的身份区别见前收据。 |
|联合及完整交汇 |50/53/55 joint[Spec](E:/RIIR/TrafficMonitor-rs-notes/50-53-55-joint-spec-review.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/50-53-55-joint-standards-review.md)及first-batch[Spec](E:/RIIR/TrafficMonitor-rs-notes/20261025-first-batch-spec-review.md)/[Standards](E:/RIIR/TrafficMonitor-rs-notes/20261025-first-batch-standards-review.md)均PASS0，后续接线由上行窄双审补齐，再由bb45完整门禁验证。 |

本次再次核对17个已有固定hash的历史报告均未变，全部新窄closure/joint/integration文件存在并读其范围。具体raw/manifest/source blob逐项核对记录沿用原各阶段收据；本次没有覆盖旧report/raw或改动可变cache。

##50原六AC逐项

| AC | 原条件的对应证据与裁定 |
| --- | --- |
|1 |共享普通权限菜单四档/allow-outside及live-state checks；真实controller WM_COMMAND与store readback。无需服务安装，支持。 |
|2 |255/204/153/102 BMP live alpha，PNG保留per-pixel源并用全局blend；私有真实BMP/PNG更新、边界开/关WM_MOVING、旧置顶/锁定/穿透/全屏恢复与任务栏共存。恢复P2已经owner recover关闭，支持。 |
|3 |独立version1 optional fields区分None与明确默认；保存重开、负坐标/适用位置、DPI bookkeeping不改明确选择、不写皮肤。store/native证据及根回归支持。 |
|4 |已确认retained snapshot exact transparency/alow_out_of_border，逐项native Some优先含100%/false；源删除、重导入、无效值保留和receipt失败撤回/重试，支持。 |
|5 |真实save blocker/MessageBox具体路径与Windows码、旧durable40%、修复后80%保存；无效50%和坏HWND apply不改逻辑。正文ready保留原内容断言，联合skin失败保留全settings/alpha/几何，恢复可访问，支持。 |
|6 |原41 targeted、两份冻结manifest、private HWND144DPI、所有失败/未测范围与独立双审及现bb45 gate完整；原要求接受适当fixture/代表渲染，不新增DWM/全显示器门槛，支持。 |

范围限定：PNG是实际原生ULW成功+源alpha/契约参考，不是当前输入桌面DWM复合；实际OS DPI过渡和第二显示器未测。原6AC正文不改，只据上述证据勾选。

##51原六AC逐项

| AC | 原条件的对应证据与裁定 |
| --- | --- |
|1 |固定Host八项/七项分别映射，主窗额外Skin；原生控件条目与菜单Task Manager接线，支持。 |
|2 |保存后实际Win32双击消息/dispatcher一次触发、普通单击不触发，13次既有真实窗口复用；明确自有EXE普通用户一次marker，进程行/排行隔离；生产adapter静态接线/编译及root门禁，支持。 |
|3 |两独立store/程序路径、原生分别apply/cancel重开，加载/保存零启动；真实临时文件与native fixture支持。 |
|4 |主窗0–7/taskbar0–6精确legacy ordinal，任务栏6=不执行/7未知，主窗6=Skin；native同值重存仍保护，retained源删除后激活、未知保留/原件不变，支持。 |
|5 |缺失/伪EXE/非法动作/保存blocker错误，不回退别的目标；启动成功只报process_created，已有monitor/menu可继续，支持。 |
|6 |自有无害目标、已有窗口/控件/消息、保存导入取消失败及19项taskbar共存回归，50个原focused top-level+后续9 cleanup的各自scope及raw/双审/最终gate明确，支持。 |

范围限定：native RealWindows适配器与实际产品DesktopShortcutTargets区分；未物理双击、未实际打开系统Task Manager、未经完整生产adapter执行全部动作或公网IP查询。原AC允许既有窗口和自有无害目标验证，不把上述未执行内容写为已做或额外添加物理门槛。

##53原六AC逐项

| AC | 原条件的对应证据与裁定 |
| --- | --- |
|1 |原生auto checkbox、dark/light两目录及手动说明，复用INI/BMP/XML/PNG；真实控件/candidate及English caption，支持。 |
|2 |启用读取现ThemeState、effective selection立即载入；WM_SETTINGCHANGE/WM_THEMECHANGED非保存接线，合成false/true双向策略驱动真实BMP/PNG，关闭恢复手动；布局/覆盖及采集/历史归属保持，支持。 |
|3 |独立theme文件及manual skin文件，重开roundtrip，切主题不保存/不覆盖另一目录；large切换不重写theme preference，支持。 |
|4 |retained skins exact三key、既有路径规范化、源删除激活、native文件优先，非法traversal/未知名保留原因/原件不变，支持。 |
|5 |缺失BMP load、零宽PNG render rollback、真实save blocker反馈；先前skin和完整FloatingSettings恢复，联合60%/outside/negative position→失败→BMPalpha153→可访问recover实际通过，支持。 |
|6 |原10top-level(4theme+6legacy)、locale四项重复原theme scope、私有实际144DPI/合成主题值/真实renderer，完整raw/双审/joint/rootgate，且不重做26矩阵，支持。 |

范围限定：生产父窗口主题通知端到端及真实OS主题变化未执行，接线由源码/严格编译覆盖；实际范围如实记录。原AC要求记录真实执行范围，不增设实机OS切换、DWM或26全矩阵门槛。

## 保留失败与其余未完成事项

原0b测试失败log SHA `A4D6689575F1B19011B9BF52BAC4FF8B53A52DBDC653741D753A2DA9DBBDCECE`、原3c失败 `19B82A2DF43B70E915CA13BF720250E13C5D03B14C3E399D6A711A7A271C8B62`；d91/9fd fmt0、Clippy101、tests未运行，Clippy log分别 `8DEAD708D19471E4B142FDC9C66432658DCFC1837DF3BEC36BF6970321D017DB` / `0B18CCEA9537136ED86B291A3132E6716A8522496FACC6DB81E8F254484A1D0D`。本次独立hash均匹配；bb45成功另记，不将这些失败改称通过。

语言probe15原归因完全撤回；原24/25 SHA仍44F81B0F…126AF /CB90C56C…EB45D7，权威更正26/27 SHA `85E848FAF79DFAD24C8AB41423E426C0725CBCC132F355622B60CA3D8099635A` / `B96A5C6C1419E33B29BBF0462C77CF015917BE6E53DC0C3931C4F10D3A38F396`原样保持。不能借后来GREEN回填reversal或baseline证据。

55原P2已关闭但actual System-theme变化及正式20/19/10依赖未齐，仍in-progress；43七AC/42/41/10未齐；10真实TUN AC3未运行。52/54/56实现独立推进，56 tracing迁移与AGENTS成熟依赖选择规则保留。03/15/19/20/27/32/33/34/49及22首版/23七天/48最终验收继续按原各票条件，不因本次99目标通过自动完成，也不新增认领。

bb45是新的组合源码，与旧实际SAB/DPI/服务验证包身份不同。本门禁不证明当前源码新做过物理TUN/SCM/Explorer/theme/DPI验收；旧包证据不冒称本批新EXE。未归档/删除任何工作树、分支、cache或原始材料。
