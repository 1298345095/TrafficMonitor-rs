# 46 统一界面语言：已集成并完成原六AC

最终状态：专属merger从clean87dd51bb合入 `a2f086e2`，逐核受测142的187输入对象 / 冻结receipt及门禁、两轴closure和原六AC后正式resolved，28 / 48。见[合流复核](46-merger-review.md)。以下作者等待集成 / 当时未完成状态按历史保留，不覆盖原失败或把private验证改称当前系统实测。

从 clean integration `168cd5d9283ec70589ab582adf0613789a8b6536` 在独立 `codex/ticket46-localization` 开工；claim-only `27aeb13a1072bd019af3e2989b3ea21e22b81fb5`。11 / 24 均 resolved，按正常前沿实施。统一选择明确为下次启动生效；不自动重启、注销或更改系统语言。作者验收现已完成，runtime为1420c4a，最终280/0/7、原两轴closure均0；46保留in-progress直到唯一merger正式集成。下文保留分阶段记录及当时未完成状态，最终结论见末节。

## 资源依据和真实覆盖

原Host基准 `930f17533d6098989ebad62f210aa97d75ef174b` 有18份语言INI / 17个唯一tag（两份es-ES），只嵌入中简 / 中繁 / 英三语，默认资源为英文。PNM基准 `45e192bad3ee275c5986f3a3194b2a8230a226a8` 仅随附English95条，中文由原文key回退；95个直接TR字面key解码后与该英文表匹配。文件名映射中的Indonesian等不代表实际已提供译文。

当前Rust seed为 `src/localization/english.json`：将Host英文433个非general键按同section/key对应简中原文，再覆盖PNM95条，得到504个不同原文词条。相同中文可能在原Host对应全称/缩写不同key（如Upload/UP）；Rust基础指标显式采用完整Upload/Download/Memory。该seed不等于当前Rust所有窗口已英文化，后续逐窗口补齐新增Rust文案英文并列实际覆盖；不将18种语言标为全部提供。

## 公共接缝逐行为 red → green

所有日志在 `E:/RIIR/TrafficMonitor-rs-notes/`，没有外部翻译API或翻译依赖。

| 行为 | 首个red | green / 结果 |
| --- | --- | --- |
| 保存英文后当前session仍中文，重新启动才应用英文 | `ticket46-public-red1.log`：缺localization模块 | `ticket46-public-green1.log` |
| 未提供语言 / 缺词条仍有非空中文及明确回退原因 | `ticket46-public-red2.log`：缺Catalog接口 | `ticket46-public-green2.log` |
| Host指标与PNM类别 / 协议 / 语言词条保留英文能力 | `ticket46-public-red3.log`：程序类别仍中文 | `ticket46-public-green3.log`；原资源同中文缩写覆盖冲突已显式纠正 |
| 坏JSON拒绝，坏占位符回退中文，参数数据原样保留 | `ticket46-public-red4.log` | `ticket46-public-green4.log` |
| Host tag/显示名/译者原别名、未知有效tag、空/0System及坏tag | `ticket46-public-red5.log` | `ticket46-public-green5.log` |
| 用户确认Host导入保存统一语言，下一次启动生效且原bytes不变 | `ticket46-public-red6.log`：仍system | `ticket46-public-green6-fixed.log`；首次接线误放preview作用域的编译失败保留在green6原日志 |
| 原生新选择优先，仅显式Replace覆盖，并保护其后新版修改 | `ticket46-public-red7.log`：覆盖了原生中文 | `ticket46-public-green7.log` |
| 旧retained快照源文件移除后一次promote，已有native选择不覆盖 | `ticket46-public-red8.log` | `ticket46-public-green8.log` |

阶段窄回归 `ticket46-import-regression.log`：8项localization + 21项既有Host导入通过；fmt已运行。尚未执行全套最终门禁或原生English窗口验证。纯会话实例测试不改变进程全局locale，不污染其它测试。

第9轮 `ticket46-public-red9.log` → `ticket46-public-green9.log`：共享指标label/value/width_hints开始使用启动只读catalog。English/CN分别在独立child进程初始化，设置pending为相反语言仍不改变当前内容，English显示Upload/Download Sampling与Memory Unavailable。没有启动MonitorWorker、当前桌面或真实CPU采样。全局只允许启动时一次初始化，不提供运行期setter。

语言入口已接入主程序启动，先处理已有retained授权再load / resolve / once-init，缺损设置使用中文且日志保留失败；不调用任何设置系统语言的API。System选择只读GetUserDefaultUILanguage + LCIDToLocaleName，Context7返回微软GetUserDefaultUILanguage文档，转换签名在本地windows0.62.2绑定核对。

`ticket46-native-red1.log` → `ticket46-native-green1-fixed.log`：实际语言设置窗口在新建不可见desktop的English child上检查英文caption / 保存按钮 / 控件client范围，保存中文而本进程仍英文，第二个fresh child从同一独立store启动为中文。首次compile修正GetThreadDesktop的Result解包记录保留。`ticket46-native-red2.log`明确观测主显示设置仍多处中文，继而`ticket46-native-green2.log`验证实际production SettingsControls每个自有初始控件均无未翻内置中文，未运行采集worker。

一次未提交的机械format调用改写产生偏移错误，被`ticket46-ui-check-second.log`的编译检查捕获，未执行该代码。仅在本工作树恢复这轮19个自有未提交文件，保留已green的语言窗口 / 主设置 / 启动手工接线；`ticket46-ui-check-recovered.log`通过。此后按完整调用小批语义编辑，不使用该批量format改写；不列为产品运行事故，也不追加无关广回归。

## 后续界面接线与边界

38将提供Action label/outcome/native选择和结束确认文本，机器operation/result不翻；39提供结构化Region/GeoResult和纯GeoLanguage formatter。46等二者审查合root后吸收实际字符串，不互合未审查功能提交。所有Win32文字调用先取owned文本、释放RefCell；不为重启生效加入跨窗口即时刷新。

计划继续主界面 / 任务栏与统一语言入口tracer，继而覆盖其它已实现自有窗口、动态状态、内置默认label、37/38/39显示。用户 / 皮肤明示文字、路径、进程名、publisher、原始provider/Win32消息和机器标识保持原数据。20旧PNM导入仍pending，不引入第二语言设置或偷偷读取其文件。

### Builtin UI and preserved label checkpoint

- Connected startup-language catalog to owned desktop menu (unchanged command IDs/order), base monitor text, process action/signature presentations, notifications/update results, help/network/alert controls, process-details buttons and both column sets. Geolocation presentation selects the immutable active startup language; native identifiers and provider data remain raw.
- Small semantic-call batches passed offline `cargo check` (`ticket46-model-check1..2.log`, `ticket46-ui-check3..8.log` under the external notes directory); source transformations are no longer used for formatter calls.
- Extended isolated English/CN child-content fixture: absent INI builtin label becomes Upload in English, explicit INI Chinese label and explicit Chinese overrides stay unchanged. Red `ticket46-label-red.log` observed Chinese default under English; green `ticket46-label-green-fixed.log` passed. First green fixture wrote UTF-8 without its legacy-reader BOM (`ticket46-label-green.log`), corrected only the fixture encoding. No current UI, monitor worker, service write, or native action was run.
- This is an implementation checkpoint, not final ticket closure; remaining history/import/ranking/controller and long-text coverage will be verified before final gate.

## Final implementation coverage candidate

The runtime now absorbs reviewed root `a1d1548d50e867cd1da1aa3f24a39600682d10f5`, including 38 actions and 39 offline geolocation. The immutable startup catalog supplies simplified Chinese and English. The shipped English resource currently has 1,029 distinct source entries (all translated values contain no Han characters); this count includes retained baseline vocabulary and is not a claim of 18 translated languages. The other baseline language tags are unsupported and explicitly fall back to Chinese; requested tags/legacy aliases remain saved. System is the deployment default and reads the user UI language once, without changing Windows settings.

| Existing surface | Actual translation seam / retained boundary |
| --- | --- |
| Main window and taskbar/tray menu | `desktop.rs` startup, metric sampling/selection text, command labels, save/import/diagnostic feedback; command IDs and operation/result tokens unchanged |
| Taskbar and default floating monitor | Shared `DisplaySettings` labels/content/width hints use the startup catalog; custom content stays data |
| Language and display settings | One modeless language selector, explicit next-start status, initial main display controls and validation; no current-session locale mutation |
| Login / service | Login registration descriptions, service panel buttons/table context and controller human status; actual Win32 error payloads and machine service states remain raw |
| Skin settings and legacy skin text | Builtin controls/title and missing-label defaults translated; INI/XML specified values, font family names and explicit native overrides preserved without string-equality guessing |
| Process details / connections | Title, enable/stop/detail/geo buttons, both native table header sets, row/connection context, lifetime/exited state and action feedback |
| Offline signatures and process actions | Human classification/permission/outcome/confirmation text; publisher/process/path/provider message and operation/result keys remain verbatim |
| Offline geography | UI uses immutable active locale to choose the reviewed `GeoLanguage` formatter for both result column and full selected endpoint pane; structured database facts stay raw. Stable diagnostic log text remains unchanged |
| Ranking / transparent area / native tooltip | Owned captions, labels, empty and sampling states, options and validation; process names and icons stay raw |
| Network details / public IP | Builtin interface field labels, selection, state, totals, query feedback and source context; adapter names/descriptions/addresses and provider location data stay raw |
| History | View/group/unit/week choices, headers, paging, ranges, summaries, unknown states and validation; date/traffic data retain original meaning |
| Original configuration/history import | Preview/confirmation/report context uses active language. Canonical stored status prefixes remain unchanged for native-choice-first/reimport rules; section/key/value and original aliases stay raw. Ticket20 remains pending |
| Alerts / help / version | Alert options/messages and update states; embedded English help/project documents alongside Chinese. Source/provider data and version/build IDs remain raw |

Catalog fallback remains an explicit `FallbackReason` for unavailable language, missing/empty entry, bad JSON or invalid placeholder set. Chinese source text is returned rather than blank text; arguments are inserted verbatim. Retained status presentation uses lookup without treating braces inside original errors as templates. The supported English core flows are translated; fallback remains a recovery contract, not an assertion that every original diagnostic payload has an English translation.

### Integrated verification before the final all-target gate

- Small complete-call batches `ticket46-ui-check9..22.log` / `ticket46-import-check19.log` / `ticket46-model-check14.log` passed. No product/observer framework or translation dependency was added.
- `ticket46-integrated-language-fixed.log`: all 9 public locale/store/import/fallback/data-preservation tests plus actual native locale-window test passed. English/CN use separate child processes and independent user data; the parent test process never initializes a shared English global.
- The native child creates its own invisible desktop and never switches the input desktop. Actual production main settings and process-details controls contain translated builtin captions, both native column sets are English, and GDI text extent + control padding fits each process-details button. The long action hint is present in the readonly multiline control. Saving Chinese leaves current English unchanged; a fresh child restores Chinese.
- Native fixture preparation logs are retained: `ticket46-native-details1.log` first omitted the production `show` lifecycle (refresh correctly remained inactive); `ticket46-native-details1-fixed.log` initially mixed thread-virtualized client coordinates and physical font extents. Only the fixture was corrected to use its own per-monitor DPI context. `ticket46-native-details1-dpifixed.log` passed, then integrated verification passed. No product DPI behavior or current desktop scale was changed.
- Strict all-target Clippy passed in `ticket46-clippy6.log`; earlier logs retain ordinary clone/borrow/import/raw-pointer lint corrections. Full all-target tests and independent review are still pending at this candidate checkpoint.

## Formal review corrections and fixture feedback

The original formal reviews remain frozen at `E:/RIIR/TrafficMonitor-rs-notes/ticket46-spec-review.md` (one P2) and `ticket46-standards-review.md` (P2 layout, P3 build inputs), both comparing cec8788...932ab484. Root owns the two official reviewers; no duplicate review is used for closure.

- Spec P2: the actual missing/relative-path `perform` early-return path was red under English in `ticket46-native-path-reason-red.log`. Exactly three application-owned native path explanations now enter the catalog (1,032 English entries total). `ticket46-native-path-reason-green.log` passes. Raw OS/provider messages, paths and operation/result tokens are still inserted verbatim; no Shell action was invoked.
- Standards P2: `ticket46-history-date-row-red.log` measured the actual private native From/START rectangles overlapping by 14 pixels. The complete date row now reserves the label space and gaps; `ticket46-history-date-row-green.log` verifies all six adjacent controls are disjoint under English.
- Standards P3: `build.rs` now watches both embedded English documents just like the Chinese documents, preserving the existing BuildID regeneration convention.
- Additional confirmed pending-choice defect: `ticket46-reopen-pending-red.log` actually committed a Host Replace import to fr-CA after the language window existed, then observed stale selected index1 instead of3. The window now reloads pending preferences on explicit reopen, includes the saved unsupported tag and updates its info without changing active locale. All choices borrow scopes end before Win32 messages; saving an owned cloned choice does not borrow the vector across persistence or native calls. `ticket46-reopen-pending-green.log` passes, including restoring Chinese through the same actual controls and verifying it in a fresh process.

First full-gate log `ticket46-final-tests.log` exposed the existing private desktop driver assuming a fixed Chinese confirmation caption while deployment now correctly defaults to System. Fixture-only commit `3da44dcb51148b28cbf87b4d57355537bc877a1c` saves zh-CN in that driver's independent UserData; `ticket46-desktop-fixture-language.log` passed. The product System default was not changed and the caption assertion was not weakened.

The next full gate `ticket46-final-tests-fixed.log` completed 45 outer harnesses (211 passed / 1 failed / 4 ignored) before the existing process-details DPI fixture's final desktop migration returned ERROR_BUSY. All production DPI/context/geometry/recreation assertions before teardown passed. It was not treated as a passing gate or an application crash. Diagnostic notes `E:/RIIR/TrafficMonitor-rs-notes/ticket46-dpi-fixture-cleanup-diagnosis.md` record the narrow red-capable loop, minimization, residual own-thread COM/input message-window evidence and Microsoft API constraints. The fixture now owns its private GUI on a dedicated thread until normal thread exit; the unchanged caller joins it and asserts CloseDesktop success. It does not destroy OS helper windows, swallow errors, sleep or retry teardown. Original chain comparison: 5/10 failures before, 10/10 passed after (`ticket46-dpi-thread-green-frequency.json`). All temporary probe code/stage switches were removed.

After these narrow corrections, strict all-target Clippy passed (`ticket46-closure-clippy1.log`). The final source freeze, official narrow review closure and successful complete all-target gate remain required before resolving46; no current-input GUI/scale/capture or performance experiment was added.

## Final author gate and closure recommendation

- **Gated runtime/source:** `1420c4a4d6b1609655bccbe9f22db76abd983b8c`; Git tree `92649830ee26d465b81e12c09209b9dbdfb94120`. The single final gate on this corrected freeze passed `cargo test --locked --offline --all-targets`, strict `cargo clippy --locked --offline --all-targets -- -D warnings`, `cargo fmt --all -- --check` and `git diff --check`.
- **Actual total:** 77 outer harnesses, **280 passed / 0 failed / 7 ignored**. `ticket46-freeze142-gate-summary.json` records each outer Running section's final summary, excluding copied child-output duplication. Ignored entries remain the authorized local XDB samples, manual CPU-load observation, crash child probe, inert action child, two coordinated signature samples and private manual-tooling preflight; they were not force-enabled or represented as new visible/manual acceptance.
- **Formal Spec closure:** `E:/RIIR/TrafficMonitor-rs-notes/ticket46-spec-closure.md`, PASS0; the original P2 native path reason is closed. **Standards closure:** `ticket46-standards-closure.md`, PASS0; original P2 history overlap and P3 English build inputs are closed. Original reports at932 and all red/failure logs are preserved. Closure also checked pending preference reopen and the two narrowly corrected existing fixtures.
- **Post-gate docs only:** merged root `87dd51bbebe58af6909bbeda0fcd0eae66c2e683` at `3541efee2beaeafb5d92854472682f2f156c9726`. Its four changed paths are under `.scratch/`; `git diff --quiet 1420c4a..HEAD -- src tests examples build.rs Cargo.toml Cargo.lock app.manifest docs/help.txt docs/project.txt docs/help.en.txt docs/project.en.txt` confirms no gated runtime/test/build/resource input changed. No docs-only re-gate was run.
- **Delivery boundary:** 1,032 real English entries plus Chinese fallback, one immutable startup locale and one pending choice; actual invisible native controls, store/restart, source/import data and long text were verified. No C++ language DLL/ABI, translation service/dependency, current-input GUI/capture/system scale change or performance experiment was introduced. Old121 DPI bundles/raw/scripts and old failure materials remain frozen. Later40 UI will use the same text/format startup contract in its own ticket; it is not an unfulfilled46 dependency.
- **Recommendation:** all six original46 AC are checked. Keep Progress in-progress until the sole integration merger lands this author branch, then resolve46. Ticket20 and the separate38 visible Shell follow-up remain independent.

### Necessary evidence identities

All following files are in `E:/RIIR/TrafficMonitor-rs-notes/`; hashes are SHA-256. No existing evidence file was overwritten to change an outcome.

| Artifact | SHA-256 |
| --- | --- |
| `ticket46-freeze142-tests.log` | `1D6C349F962AAB5D873706EA45E2180B986EC096F291DA6A04E2E2E2EFD8FDE27A` |
| `ticket46-freeze142-clippy.log` | `B5A87838BF9A8D1CA577B8AC501F2CA38B9FC974B53C6BB8E37C9EEFC6F0733D` |
| `ticket46-freeze142-gate-summary.json` | `07751B0938ED1F85A77F2818FB3B2E454361C17B57CAA4A421939FC3A1FFA8E3` |
| Original caption-assumption failure `ticket46-final-tests.log` | `9ED264CED3386F563BE87822C711BF8007EB27EA14481303BD806DD621900049` |
| Original cleanup failure `ticket46-final-tests-fixed.log` | `B31060258A4F00C2432308C19B8A79F171F809E4D3C39E97C44308F656E696DE` |
| `ticket46-dpi-fixture-cleanup-diagnosis.md` | `9B18253548B827C15DDFD5196F0A31D656E98C5F13B3F1A2757FEF5C47582827` |
| Red-frequency `ticket46-dpi-cleanup-repro-frequency.json` | `F696D0040087E418ADD57AE8C657C0024C594162028E177E46E3F3CCEDB06CAA` |
| Corrected original chain `ticket46-dpi-thread-green-frequency.json` | `45B9FCCC1F9DB44493BD3BA95AC21F809ADDF478D1B417E47689DE8445BF9088` |
| `ticket46-spec-closure.md` | `7E683D881BA7AE2855E5CE14C1B6AF6201EFD1F5D16EF75C971A53C6F96FBA31` |
| `ticket46-standards-closure.md` | `05790585BDA5785AEB744047789DD5603715B28C13FC6E5E9F89B2FF43F2EBFF` |
