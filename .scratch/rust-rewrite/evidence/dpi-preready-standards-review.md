# Complete pre-READY memory gate — Standards/FFI review

Base: `3a7e6c125ccf5a6684818788a6248e141ba4bcda`.

Reviewed candidate: `23609f7daa6f882d712192f554a0e7129065a46c` (single commit, `Bound complete taskbar preflight on numeric readiness`).

Comparison: `git diff 3a7e6c125ccf5a6684818788a6248e141ba4bcda...23609f7daa6f882d712192f554a0e7129065a46c`.

**PASS — zero actionable documented-standard/FFI violations or Fowler-baseline findings.**

`scripts/smoke-taskbar.ps1` passes the original startup deadline into numeric and geometry readiness. Every text read validates process liveness, PID, direct parent and class, then uses at most two seconds or the smaller remaining budget; identity/liveness/deadline is checked again afterward. Geometry retains its one-second limit and also rejects an exhausted startup budget. Native read failures and stable numeric disagreement propagate immediately.

The actual D1→V1→V2→D2 bracket distinguishes changed text from stable initial nonnumeric states. Neither is accepted; both clear the consecutive sample list. Three exact numeric matches retain 1100 ms spacing, and insufficient remaining budget fails rather than extending the deadline. This is explicitly observable bracket stability, not an atomic producer snapshot. Extracted DataRoot and reservation predicates preserve their original conditions, with negative mutations covering sibling-prefix roots, missing/duplicate diagnostics and clipped/gapped/changed reservation edges.

The private regression extracts the actual candidate functions and native declarations. Added synthetic window callbacks retain delegates and write only within the supplied WM_GETTEXT buffer capacity; existing worker/desktop/window/process cleanup scopes remain intact. No new product resource owner or retained FFI pointer is introduced, consistent with ADR 0005's native lifecycle responsibility.

Independently checked retained nine-case summary SHA256 `AE87FFE7E8681AA73F0F89CD1F54A2C9CBFBF2FA8E8868B30E331179D1574256`: both ready cases contain three samples with intervals above1100ms; seven adverse cases fail. Tests/native calls were not rerun.

Documentation preserves both failed live attempts: second child1002 readiness passed before initial-memory rejection; first live child identity remains unrecorded. Neither proves actual scaling or pixel acceptance. No builds, production/EXE changes, launches, native/UI/input, SCM or scaling actions performed.
