# Collection recovery reacceptance preparation

Preparation only. The previous six-consent batch is exhausted and the service was removed. Nothing here authorizes a new install, service control, ETW session, fault, UAC prompt or desktop run. The source-33 timing failure and missing orphan proof remain unchanged. Freeze the combined source only after ticket 10 diagnostics and these changes are reviewed; do not reuse the source-33 or 38098d6 tool hashes for new binaries.

## Minimal coordinated lanes

| Lane | Actions after fresh coordination | Required evidence |
| --- | --- | --- |
| Normal activation | Install the final candidate. Release the observer and disable GUI collection; verify zero requests/Idle. Use the existing consented Stop action, verify clean Stopped/0 and no unsolicited restart. Reenable GUI collection through its ordinary preference, then launch the ordinary observer. | Exact candidate identity, clean SCM exit status, ordinary `service_start` success without elevation, then two active requests with the GUI and observer PIDs. A never-started/1077 status is tested privately; do not claim it was observed live unless retained. |
| Stall / first failure | Keep both clients requested. Record at least 20 seconds of received idle heartbeats. Suspend only the pinned named consumer through the reviewed external helper. | Old PID/birth/hash/TID, capture-stalled and independent-watchdog logs, old process exit, first configured 2-second recovery delay, no client `service_start` during failed-stop wait, both leases reconnect and receive fresh heartbeats/baselines. |
| Exit / second failure | After recovery, keep GUI plus an ordinary observer active and validate the new exact lifetime. Terminate only that lifetime through the external helper. | Raw failed SCM exit status, second configured 10-second delay, zero ordinary client Start calls, direct orphan operation evidence below, distinct session and no replay/negative rates. |
| Third failure if actual 60-second timing is in scope | A third separately approved exact-lifetime exit can observe the final configured 60-second delay. Use a 90-second helper observation and an observer with sufficient remaining lifetime. | The same identity/timing/no-client-Start conditions. If omitted, label 60 seconds configuration-verified and live timing unverified. Do not silently count the two earlier failures as live proof of the third delay. |
| Transport disconnection | Rerun the ordinary private-real-pipe controller regression at the final source. It removes/rebinds the private server and exercises the production worker/transport. | Cleared unavailable rates, bounded reconnection, no consumed interval replay and terminal shutdown. This is a real Windows pipe/component result, not an installed-service handle-break result. Any requested live installed-pipe handle break needs a separate reviewed technique; remote handle closing or a product fault command is not authorized here. |
| Release / cleanup | Stop both ordinary clients, verify zero requests/Idle, close normally, and uninstall through the newly coordinated consent flow. | No owned product/helper processes, SCM 1060, installed image removed, retained diagnostics, original data and Run-value comparison. |

Install, explicit Stop for the clean-activation lane, scoped privileged fault helpers, and Uninstall need new user/admin coordination. The coordinator must state the exact consent sequence; this plan does not assume one existing prompt covers another action. Ordinary client startup, UI continuity observation and private pipe regressions need no elevation. Read-only native logger queries use the fault helper's approved elevated context; no additional logger mutation is exposed.

Do not run the optional fatal-Err probe before these lanes: it would consume a failure count and change the expected schedule. The corrected completion branch already has real-file red/green tests and independent current-boot eligibility review. A future fixed-name first-instance pipe blocker could force actual startup `PipeServer::bind` failure while the service is stopped, then be released before SCM recovery, but that remains an optional separately reviewed probe and adds no acceptance gate to this batch.

## Identities and timing

Capture the final EXE/PDB/build identities, product/tool manifests and fresh install hash. Query actual failure actions and reset period before faults: 2/10/60 seconds, last action repeated, reset 86400 seconds. Also retain the non-crash flag; current-boot fatal runtime recovery does not depend on enabling that flag. Use a fresh service registration or explicitly account for earlier failures, since normal Stop/Start does not establish a new failure count.

Before each fault, require exactly the intended GUI and observer collection leases and retain their PIDs. Refresh the observer between lanes if its bounded lifetime would expire; both clients must remain requested throughout each fault and recovery window. A changed SCM PID or a helper's `stage=completed` alone is not acceptance.

The schema-2 fault helper preserves the existing exact PID/creation FILETIME/frozen image/consumer checks. Its observations now include:

- Fault UTC and monotonic elapsed time; actual sample begin/end brackets and maximum observed poll gap/duration. The requested 25 ms poll is not claimed as achieved resolution.
- Raw SCM state, PID, Win32 exit and service-specific exit codes.
- Pinned old-process liveness on both sides of owner-file/native logger queries, both owner reads, fixed-name QUERY return status and actual GUID.
- Pinned old-process exit FILETIME and verified fixed-image replacement creation FILETIME, with their raw difference. Compare this with stopwatch brackets and logs; neither a late Running observation nor an arbitrary fixed tolerance proves the process was not created too early. Retain any clock discrepancy rather than forcing a pass.

Use the actual configured action ordinal and measured resolution when evaluating delay. Correlate `service_recovery_pending` and replacement events from **both** clients; no automatic `service_start` may bypass a failed-stop interval. Successful new capture must have native received heartbeats and a fresh counting baseline. Base metrics, menu responsiveness and unavailable process rates require ordinary GUI observation throughout.

The helper reports observations, not an automatic full timing verdict. Its injection methods and targets are unchanged. Pure-data tests compile its native declarations and exercise GUID/witness predicates without invoking P/Invoke, a timer or any fault.

## Direct orphan and operation proof

The old watch used slow CIM observations and missed the dead-owner window. A new GUID or replacement PID still does not prove an orphan existed or that the application reclaimed it.

The helper marks a direct orphan witness only when its pinned old process is dead before and after the sample, both owner reads still match the exact old PID/birth/session, and successful native QUERY returns that old session's expected GUID. Missing/changed owners, live/unknown lifetimes, query errors, zero or foreign GUIDs do not qualify. Keep these raw observations even if no witness is found.

The service now records its actual one-shot boundary in the existing run log:

1. `orphan_query` contains old PID/birth/session, verified dead lifetime, expected and queried GUIDs and raw query status.
2. Only the existing allowed dead-owner/exact-GUID path records `orphan_reclaim attempt` before native STOP, then `stopped` or `failed` with the raw STOP status. Readable flush ordering is tested at that private boundary.
3. Require the correlated old identity and `query_status=0`, exact matching GUIDs and `stop_status=0` to claim application reclamation. `absent` means no old logger was found and cannot be counted as reclamation. Refusal/failure is not a successful operation. A new session and fresh heartbeat complete recovery evidence after the operation.

These service records provide direct operation evidence even if the external observer misses the short window; correlate them with the helper's pinned old lifetime. Failed-start cleanup has separate `failed_start_cleanup` query/attempt/native-result records and must not be mistaken for reclamation of a previous dead service. Logging is best effort and changes no ownership or control decision. If the needed record is absent or the sink failed, preserve the evidence gap instead of inferring success.

No real SCM, ETW, UAC, fault or GUI action was performed while preparing this plan or the harness changes.
