# Collection recovery and scoped acceptance

Ticket 14 keeps recovery inside the existing desktop and collector service. It adds no installed process and no production crash, suspend, or hang command.

## Health and recovery contract

- The service writes a 16-byte private ETW heartbeat once per sampling interval. The provider is enabled into the same owned system logger as network events. Only a consumer callback with the current session, originating process, and a fresh increasing emission timestamp proves progress. Successful `EventWrite`, snapshot sequence increments, SCM Running, and network packet absence cannot prove it.
- `consumer_heartbeat_age_ms` reports the age of the latest received emission; `consumer_thread_id` identifies the native `network-etw-consumer` worker. No heartbeat for 10 seconds makes the capture failed and clears interval rows. The service retries capture after 1/2/4/8/16/32/60 seconds, capped at 60 seconds; only 60 seconds of stable capture resets that budget. Each attempt creates a new sampler/session.
- The desktop owns an asynchronous pipe connection. Missing replies clear process rates after a two-second response deadline. Repeated available snapshots stop being accepted after five seconds without progress. Reconnects use the same capped delay policy, reject consumed sequences and recently retired sessions, and never invoke elevation. An installed stopped service can be started through the existing ordinary-user service ACL. Missing service remains unavailable.
- An independent service watchdog is armed during active collection and native cleanup, and disarmed in healthy idle and after normal cleanup. Thirty seconds without service-loop progress writes `service_loop_stalled` to a separate correlated watchdog log and aborts only its own process. SCM failure actions wait 2/10/60 seconds, repeating the final 60-second delay. An abort has no application dump guarantee; the watchdog record and unfinished run remain the evidence.
- The protected machine directory stores `collector-session.json` with owner PID, creation FILETIME, and session ID. A later service lifetime queries only the fixed application logger name. It stops an orphan only when the previous recorded process lifetime is dead and the queried GUID exactly matches the recorded session-derived GUID. Missing, corrupt, inaccessible, live-owner, or mismatched evidence fails closed. Other loggers are not enumerated or stopped.

Microsoft documents [buffer callbacks](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nc-evntrace-pevent_trace_buffer_callbackw) after delivery of each event buffer, not as an idle timer. [EnableTraceEx2](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-enabletraceex2) configures provider routing; [EventWriteTransfer](https://learn.microsoft.com/en-us/windows/win32/api/evntprov/nf-evntprov-eventwritetransfer) documents that success can also mean no session recorded the event. The actual private-provider delivery into the target system logger therefore requires the live check below.

## Prepared tooling

`examples/observe_recovery.rs` uses the production desktop controller, requests a collection lease, writes bounded JSONL views/events and actual SCM observations, then releases the lease. It never installs or configures a service and injects no faults. Build it from the same frozen source as the candidate:

```powershell
$ErrorActionPreference = 'Stop'
$env:CARGO_BUILD_JOBS = '2'
$env:CARGO_TARGET_DIR = 'E:/notes/build-ticket14'
$env:PATH = 'D:/Windows Kits/10/bin/10.0.26100.0/x64;' + $env:PATH
cargo build --release --example observe_recovery
```

During the coordinated batch, run the built observer as an ordinary user with a new output path and a duration of 1–300 seconds. Its build ID, PID, UTC start, monotonic elapsed times, receipt ages, and native consumer TIDs correlate with service records.

`tools/inject-collection-fault.ps1` is separate elevated acceptance tooling. It has no arbitrary executable/service target. It requires the frozen installed service SHA-256, exact SCM PID, and creation FILETIME. It pins the process handle, verifies fixed Program Files image path and own-process SCM identity, hashes an open file stream held against replacement, verifies the durable session owner, and rechecks identity before mutation. Suspend mode also pins the consumer thread and verifies `GetProcessIdOfThread(handle)` matches the pinned service. It adds one suspend count only when the count was zero, waits at most 90 seconds, and in `finally` removes its increment if the original process remains alive. It never suspends the whole process. The optional `ExitProcess` mode terminates only that same verified service lifetime. Output is create-new JSON; no evidence file is overwritten.

The helper uses [SuspendThread](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-suspendthread) only for this external debugger-style fault, [GetProcessIdOfThread](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocessidofthread) to bind the pinned thread to the service, and [GetProcessTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes) for process lifetime. The script itself does not launch UAC, install anything, or execute during the ordinary product run.

## Coordinated live batch — pending

Do not invoke these steps as part of ordinary tests. The service was removed after ticket 09/21 acceptance. Root coordinates a new reviewed combined candidate, the installation consent, and final cleanup.

1. Freeze the integrated 10/11/12/14/15 source, EXE/PDB pairs, build identity, ZIP/tool hashes, and original user-data hashes. Confirm the collector is initially absent. Install the exact candidate through its existing consent flow, then start an ordinary desktop and the ordinary observer. Save service PID, creation FILETIME, installed EXE hash, machine owner record, desktop and service run IDs.
2. Before fault injection, observe at least 20 seconds of fresh heartbeat ages below 10, changing native snapshots, and the consumer TID. Stop intentional traffic fixtures during this interval. Continued receipt ages prove the private provider actually traverses the target logger; producer success or background traffic alone does not. Confirm ordinary base counters change, menu interaction works, and process display states are coherent.
3. Invoke the elevated helper with `SuspendConsumer`, those exact identity values, a fresh JSON output path, and 60 seconds of observation. Suspend only the TID obtained from the current healthy snapshot. Expect `capture_stalled` around the ten-second receipt deadline. If native cancellation/join cannot finish, expect `service_loop_stalled` after the independent 30-second cleanup deadline, SCM delayed restart, desktop unavailability and a new healthy session. Require the watchdog log correlated to the previous service run; a changed SCM PID alone does not prove the watchdog path. If the old process stays alive, the helper resumes its original thread and reports failure rather than leaving the experiment suspended.
4. Re-read the new healthy PID, creation time, TID, hash and owner record. In a separate `ExitProcess` step, target only this new verified lifetime. Require old process exit, SCM delayed restart and recovery with a distinct session and sampler baseline. The unchanged fixed logger name plus new session-derived GUID and new owner record must show the old orphan was reclaimed; inspect the retained old/new logs and owner records. The helper records observations; acceptance also requires actual fresh heartbeat delivery after recovery.
5. Correlate observer/controller events, service and watchdog logs, helper UTC/elapsed times, GUI base counters and responsiveness. Check unavailable rates clear, no consumed sequence is replayed, and new session counters do not become negative or repeat prior intervals. Release all observer/desktop leases, verify zero requests and idle capture, exit cleanly, uninstall through the existing consent flow, and verify no remaining product/helper process and unchanged original files.

Transport-only failure with SCM still Running is already tested through the production controller against a private real Windows pipe that is removed and recreated. That test also covers replay rejection and terminal shutdown. It does not claim an installed service's existing pipe handle was forcibly closed. A separate live handle-close technique would require review; no privileged product disconnect command was added to make that claim convenient.

## Verification status

The private real-pipe/controller tests, native callback payload/progress tests, retry policy, ownership lifetime checks, and helper syntax/declaration compilation are executable without changing SCM or starting an ETW session. Synthetic callbacks are explicitly distinct from actual ETW delivery. Live service termination, consumer suspension, watchdog/SCM restart, actual orphan reclaim and GUI continuity remain pending the coordinated batch; ticket 14 must remain in progress until those records are reviewed.
