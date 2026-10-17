# DPI observer startup: narrow Spec review

Reviewed immutable `a9c5bd4d9857dd7883b40195092c11cfdf8f280b` against base `5b92d58669c74d7f52cf71a6576c4073d0a8cb61`. The four-file +216/-6 delta changes the smoke observer, private regression and documentation/evidence only; no production or EXE change. No builds, scripts, native/UI/input, SCM or scaling actions were performed by this reviewer.

**Actionable Spec findings: none. No weakened acceptance gate, unsupported factual claim or scope creep identified.**

Ticket03:32 requires “捕获并记录附着、环境变化、重建、恢复结果和失败原因”; ticket11:20 retains actual minimum/DPI verification. The fix replaces controller-only discovery plus a fixed sleep with the actual original-process direct `STATIC` child1002 predicate (`smoke-taskbar.ps1:196–227,317–339`). PID/parent/class are checked before reading; process/child identity is checked again afterwards. Only absence is polled. Wrong ownership, exit, failed/timed-out valid read and DataRoot mismatch still hard-fail. Discovery and readiness share the original ten-second deadline; native timeout is capped at two seconds and the calculated remaining budget, with deadline failure checked after return. Taskbar view lookup follows diagnostic readiness; later geometry/recovery/menu/exit gates are retained.

Trace sidecars preserve actual controller/child HWNDs/PIDs, readiness phases and failed-read errors even before the main report exists. The private regression extracts and executes the actual observer binding/function against real cross-process private controls. Existing raw final results show delayed readiness737ms, wrong-owner rejection30ms and valid hung-target rejection433ms with native1460/381ms requested read budget. These are private source-boundary results, not another live attempt.

Independently read the original GBK stderr and cleanup record. The live failure records only `WM_GETTEXT failed`, not the queried child HWND/native error; missing live child1002 and occlusion therefore remain unproved. Documentation correctly limits the private child0/error1400 reproduction and ready/covered-ready success to an established failure mode. It preserves no READY/scale/pixel acceptance, interrupted details exit1/manual-unverified, no remaining owned PIDs/children and the unavailable exact prelaunch geometry comparison.

The actual120→144 predicate, independent stores and deferred visible acceptance remain unchanged. Re-review grants no rerun authorization; any further live attempt awaits user coordination while they use the computer.
