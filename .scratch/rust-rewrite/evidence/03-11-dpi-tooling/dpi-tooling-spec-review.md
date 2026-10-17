# Tickets 03/11 manual DPI tooling: independent Spec review

Reviewed immutable `bbad779ef3b4d80da8548f3c609b77e3a51fd03c` against exact base `c17c803f1801dd3476d6becd46ad74757d751a68`; one commit, `Prepare bounded manual DPI acceptance tools`. The five-file delta contains documentation, optional example modules and smoke-script options only. No production/manifest change, builds, scripts, desktop/input, SCM or scaling actions were performed by this reviewer.

**Actionable findings: none. Missing approved tooling requirements, scope creep or overclaimed evidence: none identified.**

Ticket 03:29 requires content remain usable after display scaling, and ticket 11:20 requires “保存排序和窗口大小，恢复后列与内容仍可操作；对窗口最小尺寸和 DPI 变化作实际验证”. The optional 30–240-second details mode requires a fresh evidence directory and observes one same-process, same visible PMv2 HWND through stable actual120 DPI then144 DPI. No synthetic DPI message or creation-awareness override is introduced (`sequence.rs:3–74`, `manual.rs:312–389`). Physical-query/resize guards are dropped before production creation and pumping.

The native round trip checks 640×360 logical size, actual minimum/font, both scroll axes, independent saved preferences, destruction/recreation, restored physical size and native sort arrow (`manual.rs:183–305`). Raw observations retain child contexts/geometry and all column widths for later usability review; a native/store result is explicitly not pixel acceptance. Existing timed default example stages remain.

Optional smoke correlation pins the external details lifetime/image and initial HWND, records actual awareness/DPI/bounds, and uses owned `PrintWindow` captures. Explicit DataRoot is passed to the production-data-root probe and checked against its reported log path. Existing taskbar uniqueness, bounds/reservation, occupied-host, menu/open and normal-exit checks remain in the diff. The helper neither changes system DPI nor controls the details process lifetime.

Inspected pure transition tests and existing private preflight log/data. The latter records production PMv2 details/children at current144 DPI from an unaware caller, native save/recreate success, and explicitly `actual_120_to_144_observed=false`. Reported full gates (224 passes/3 deliberate ignored) and private preflight do not close actual scaling or notification-width acceptance. The documented future bounded sequence requires fresh artifact identity/coordination, raw-trace and pixel review, normal cleanup and restoration; tickets remain pending for real transition evidence.
