# Narrow service-upgrade policy review

Reviewed immutable delta `e52034e8a97f82b4610f3839b478660b1ea58086..4e78e0b144f0b0d96e3210a29b1f9595b5cf6c1e` through `git show`/`git diff`, against tickets 14 and 21 and ADRs 0006–0007.

**No actionable findings in this delta.**

- `src/service/installation.rs:514`: Update now invokes the same recovery-policy routine as Install, after opening the fixed service with administrative access, checking its registered command, rejecting transitional state, securing the fixed program directory, and rejecting reparse ancestors. The call precedes staging, service stop, and binary replacement. Configuration failure returns immediately, so it cannot be reported as a successful binary update.
- `src/service/installation.rs:616`: the three `SC_ACTION_RESTART` entries contain 2,000/10,000/60,000 ms delays. Both the array and correctly typed descriptor remain live throughout synchronous `ChangeServiceConfig2W`; the owned service handle also remains live. `win` preserves the native error before logging. The same result is returned after the best-effort maintenance record.
- `src/service/installation.rs:251`: policy records use the maintenance log/marker and retain `raw_os_error`. A successful record explicitly states that the policy survives binary rollback; failed configuration is described as unconfirmed. Existing binary rollback/Running-versus-Stopped restoration remains unchanged.
- Retaining bounded actions on the previous binary is a documented, compatible configuration migration. It satisfies ticket 14's prohibition on sustained rapid restarts without weakening ticket 21's binary rollback or explicit-consent boundaries. Normal recovery gains no new elevation path.

Qualification: `verify_registration` checks the fixed binary command, not `lpServiceStartName`; this review does not claim account verification. That behavior predates this delta.

Actual SCM before/after querying and an upgrade from the frozen previous distribution remain pending, as the new documentation states. Supplied green tests/Clippy/fmt were not rerun; file-transaction tests do not prove persisted SCM actions. No SCM, elevation, runtime, source, or Git mutations were performed. Earlier foundation Standards and 03 occupancy reports are unchanged.
