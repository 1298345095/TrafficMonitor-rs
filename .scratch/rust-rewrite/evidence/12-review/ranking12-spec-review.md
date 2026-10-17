# Ticket 12 Spec review — ddcd59961410822efa8b5129fa51475471e53ffb

Reviewed `git diff 439af8a8777c18717c8641f1af08b855ae127da7...ddcd59961410822efa8b5129fa51475471e53ffb` against ticket 12, the rewrite specification, and the pinned ProcessNetMonitor/host behavior. Commit list: `ranking12-review-commits.txt` beside this report.

**No new actionable Spec findings: 0 missing/incorrect requirements and 0 scope-creep findings established.**

- Ticket 12:21 requires “按照基准的近期活跃排序语义处理空闲进程，当前零速率与采样中断区分显示.” `src/process_ranking.rs:119-193` implements the pinned alpha 0.3, idle decay 0.7, fallback 0.5 and 30-round retention while retaining actual current zero rates. The shared worker observes accepted intervals before publication (`src/process_monitor/controller.rs:173-217`); UI reads cannot advance or skip ranking history. Unknown births remain current-interval observations, and unavailable states hide rates.
- Ticket 12:19–22 requires selectable taskbar upload/download, complete numbers/units, corresponding Top 5 clicks, matching icons, stable width, and Close. Native drawing measures numeric fields separately from elided names; row hit testing posts its direction. The retained fixed-size Top 5 uses the same ranking and an asynchronous icon cache keyed by snapshot identity, with creation-time verification and generic fallback.
- Ticket 12:23 requires “基本选择与排行相关设置能保存；后续导入可映射这些设置.” Native item order and name preferences persist. Exact `SpdUp01`/`SpdDn01` mapping agrees with pinned `GetItemId`; comma-separated storage agrees with the pinned host. Unknown IDs/ordinals remain pending. Retained-receipt promotion checks the display baseline, preserves newer native choices, and rolls back native state if receipt persistence fails. No general DLL compatibility path was added.

The evidence explicitly limits actual taskbar UI checks to the disabled/unavailable path, with positive rates, long/same names and icons covered by separate controlled fixtures. It does not claim final-build live positive ETW/Top 5 acceptance. Deferred manual checks remain outside source-defect findings. The inherited Automatic-selection fence issue is excluded from new findings; the previously reviewed ticket-11 retention correction remains valid.

Read-only immutable-source review; no tests, builds, UI, service, ETW, registry, system-network or DPI actions were executed.
