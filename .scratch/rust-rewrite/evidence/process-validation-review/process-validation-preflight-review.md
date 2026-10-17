# Process validation preflight review

Read-only preflight; no runtime actions executed. Root source at review start: clean `33f7997d17b5494f4b2f3a2678eab547ccd300ba`. Final merger identity and actual package receipts remain pending.

Pinned SHA-256:

- Original build prepare script, archived as `package-process-33f7997d/prepare-original-build-script.ps1`: `80B0F1F41071B1177D083716A632FDD30F0BBD4AA64947935C6A26DE16ABE7F8`
- Final external prepare/resume-check script: `D98B2435D9966535D66D22323EF329E89338C1C6802F457B2C7D6A15EE8DA348`
- `tools/inject-collection-fault.ps1`: `D210D586F4D4AFA1F75C01F2AC5771EF52BE463CDE84D7434043967B24CE72F1`
- `docs/collection-recovery.md`: `2BC5EEB06F75CA3FAC74D2520803CDFDA6D977423E8150E1674AEECB09FD2239`
- `docs/testing/process-network.md`: `52ECA834DF8908134FBD8EE4B5782F9562FAA1B504CF849039D3F3BA2C3F3288`
- Final reviewed runtime plan: `5FF514C1A80D8BF852E77ECB4EF98712A99441A71C27BBF622BD299578041E94` (supersedes initial/intermediate plans, including `39BD2BAE...021A7`).

**Static preparation: no concrete blocker found.** Preparation checks exact clean commit, delegates static-CRT product packaging, builds separate helpers, checks x64 imports/CodeView-PDB pairing, distinguishes each executable's actual manifest, records hashes/provenance, and verifies fresh ZIP extraction. Its fault-script check extracts and compiles one literal declaration block; it does not invoke fault methods. Product packaging/extraction scripts also do not launch binaries. Package-agent receipt review must identify the final combined source and actual artifacts; this source inspection is not that receipt verification.

The fault helper pins SCM PID/creation lifetime, fixed image/hash, durable owner and named consumer thread before mutation. Its timer/finally retain handles until the single added suspension count is restored or the original process has exited. Process exit targets the verified lifetime. Create-new evidence output and exact-identity refresh between fault experiments match the runtime plan. No additional execution/cleanup defect identified.

**Final runtime plan: no remaining concrete blocker identified.** It requires the frozen 09/21 baseline, actual old 2/2/2 actions, canceled Update preserving PID/hash/actions, approved candidate Update, and actual 2/10/60 actions before capture/fault checks. I independently rehashed the cited baseline ZIP as `7FA4EB86B403A67A3A8BAD0F683E259B25B5A334289D4F7507F8CA1F529F6B84`. All six Windows consent interactions are explicit: baseline Install, denied Update, approved Update, independently elevated SuspendConsumer, independently elevated ExitProcess after first-fault/recovery review and fresh identity pinning, and Uninstall. There is no retained administrator shell, new wrapper, or IPC. This reflects root's chosen sequence; no additional permission gate is introduced by this review.

The initial disabled-maintenance-reopen claim was also corrected: exit while the saved collection choice remains enabled; measure post-exit zero requests/Idle/no growth; expect and record brief autoresume on maintenance reopen; use the supported “释放采集请求” action, which saves disabled, then verify Idle before Uninstall. This preserves the exit-while-leased proof and avoids unsupported configuration edits or a false continuous-Idle claim.

Actual GUI positive-rate evidence is required independently from fixture-only transport reports, with at most ten sequential fixtures over 60 seconds and an explicit unverified outcome if positive pixels are not observed. Exact target lifetime/hash/owner/TID is refreshed for the second fault. Frozen `33f7997d`'s stale TCP-only service-panel wording is correctly recorded as a UI-copy limitation, not a capture capability or acceptance result. The initial helper-import check failed because its OS allowlist omitted the observer's `combase.dll`; the original failure/build script are preserved. The final resume script accepts that independently verified Microsoft-signed System32 DLL and resumes static checks without rebuilding or editing source. Final artifact receipts now pass independent verification in `process-validation-artifact-review.md`.

Four protocol/family captures, actual idle heartbeat delivery, GUI continuity, scoped faults, correlated watchdog/SCM/orphan evidence, final lease release/Idle/uninstall/preservation all remain fresh runtime work. Prior 09/21 completion is historical only. TUN/DPI/Run/logoff/Explorer work stays outside this batch; do not close those acceptance items from static packaging or loopback results.
