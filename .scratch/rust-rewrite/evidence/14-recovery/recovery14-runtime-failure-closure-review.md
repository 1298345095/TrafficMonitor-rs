# Recovery 14 runtime-failure closure review

**PASS — the preserved P2 is resolved in the reviewed source. No new findings in this narrow delta.**

Candidate: `f574f226c7cf420e133a5bf25c49d476bdb08462`, direct child of `5b009d2b362fe5bbe3063d151a1e5134afaac23c`. Reviewed exact range `5b009d2b362fe5bbe3063d151a1e5134afaac23c..f574f226c7cf420e133a5bf25c49d476bdb08462` against the original P2, author closure note, and preserved focused red/green/library logs.

The real `run` completion path now calls private `finish`. On Err it attempts the existing correlated `service/run failed` record, retaining the raw OS error, then calls a production callback that unconditionally aborts its own process. This branch does not call the stopped-status callback. It therefore no longer converts fatal loop errors into reported non-crash stopped status: configured crash failure actions apply without waiting for a non-crash flag change or reboot. This matches Microsoft's [failure-action eligibility](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actionsw) and [flag boundary](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actions_flag).

`RunLog::record` writes and flushes before returning. The real-file regression reads the raw failure record and unfinished marker from inside the fatal callback, establishing ordering at the production completion seam. If logging is unavailable or fails, fatal exit still proceeds; the change does not promise an unavailable diagnostic or abort dump. No FFI lifetime, handle, or resource-ownership change is introduced.

On Ok, existing cleanup and `normal_exit` complete first, then `finish` reports `SERVICE_STOPPED` with zero and never takes fatal exit. Clean/never-started controller activation and the SCM-delay wait remain unchanged.

The preserved logs show the original failure, three passing focused regressions, and 25 passing library tests. They were reviewed, not rerun. They replace native status/termination callbacks and do not prove actual SCM delay, restart, or orphan recovery. The source-33 live failure remains failed historical evidence; fresh integrated live reacceptance remains pending.

Original `recovery14-scm-delay-standards-review.md` and its P2 are unchanged. No source/Git changes, builds, native actions, SCM, UAC, or runtime validation were performed by this reviewer.
