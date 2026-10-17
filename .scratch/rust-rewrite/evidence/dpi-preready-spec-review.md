# Complete DPI pre-READY gate: narrow Spec review

Reviewed immutable `23609f7daa6f882d712192f554a0e7129065a46c` against root `3a7e6c125ccf5a6684818788a6248e141ba4bcda`. Four files, +225/-37: observer PowerShell, actual-function private regression and documentation/evidence. No production/binary change. No builds, scripts, native/UI/input or scaling actions were executed by this reviewer.

**Actionable findings: none. No weakened gate, unsupported live claim or scope creep identified.**

Spec:37 requires distinct sampling/unavailable states; ticket03:29 rejects persistent clipping as acceptance and :32 requires recorded failure causes. The observer now classifies stable nonnumeric text as `await_numeric`, and changed D1→V1→V2→D2 brackets as `read_race` (`smoke-taskbar.ps1:237–268`). Neither passes: both reset consecutive samples and eventually fail under the existing original ten-second startup deadline. Stable numeric disagreement still throws immediately. Acceptance requires three exact numeric matches separated by1100ms; no larger fixed sleep or relaxed mismatch tolerance was introduced (`270–297`). The document correctly calls bracket equality observable stability, not an atomic producer snapshot.

Process exit, invalid PID/parent/class, replaced label and native read failure remain hard errors. Reads use the smaller two-second/remaining budget with post-read deadline checks. Stable geometry retains its one-second cap and now honors the shorter remaining startup deadline. Independent-root and reservation predicates are extracted unchanged, with explicit negative mutations; taskbar visibility/style, environment and later recovery/menu/exit checks remain.

Inspected actual-source test extraction and nine-case native fixture. Independently read final summary/hash `AE87FFE7E8681AA73F0F89CD1F54A2C9CBFBF2FA8E8868B30E331179D1574256`: delayed/ready cases yield exactly three samples with gaps≥1100ms; pending/unavailable/race/mismatch/wrong-owner/hung/exited cases fail. The unavailable case's12ms timeout is accurately a budget failure, not proof of a hung real worker.

The retained second actual report says taskbar “内存 不可用” versus desktop “内存：采样中…”, correcting the prior both-sampling statement. Neither attempt reached READY, changed scaling or captured pixels; private synthetic controls do not establish actual DPI/StartAllBack usability. User willingness is renewed, so current pending status is observer correction plus coordinated execution, not user deferral. Tickets remain in progress; no rerun authorization or actual DPI pass follows from this review.
