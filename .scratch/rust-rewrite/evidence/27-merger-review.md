# Ticket 27 independent review and integration

Pinned comparison: `git diff 01ca895847b0ef111ba714d1ff8dee6e03ba76c5...297ee2212c500b42c7866338bac65c426d8a2ea7`. Candidate commits are `93982db` (implementation), `4a62045` (integration merge), `754afdf` (verification evidence) and `297ee22` (five-item regression scope). Two independent GPT-6.1 Sol reviewers examined Standards and Spec separately; the merger also inspected the native sampler, worker, persistence, settings and taskbar diff against the pinned Lite source.

## Standards

**0 hard violations; 0 actionable heuristic smells.** Successful PDH query allocation enters an owning value before counter setup, so initialization errors and read failures release the query and its counters through `Drop`. Unsafe operations have safety comments and no soundness defect was found. Reopening publishes a new sampling baseline before a fresh reading; stale worker snapshots invalidate frequency. The three-column layout derives capacity from the monitor-item catalog and uses cumulative offsets. Task 03 ownership and task 21 maintenance-marker implementation are unchanged.

Testing limitation: the native availability and fault/recovery tests require a healthy single-group PDH host. Production deliberately reports unavailable on multiple processor groups or unavailable providers; these tests depend on the host environment.

## Spec

**0 additional implementation defects or scope creep.** Rust matches the pinned Lite counter and formatting flag: `\\Processor Information(_Total)\\% Processor Performance`, `PDH_FMT_DOUBLE`, divided by 100 and multiplied by the highest `PROCESSOR_POWER_INFORMATION.MaxMhz / 1000`. Unavailable, sampling and valid zero remain distinct. Existing settings preserve selection and order, and the five-item layout uses the established taskbar path.

Two documented acceptance gaps remain. Issue 27 line 21 requires applying imported relevant settings; ticket 16's imported `cpu-frequency` selection/order must still be integrated and verified. Line 24 requires idle evidence as well as controlled load and failure; the recorded no-added-load observations had substantial background CPU and cannot establish idle. **Progress remains in-progress**, with both checkboxes open.

The merger read the raw native failure/load/desktop reports and visually inspected the retained taskbar and settings images. They show the full `CPU频率 3.36 GHz` reading and frequency in the fifth native settings slot. These are earlier implementation observations; no actual desktop, CPU-load, DPI, Explorer or SCM action was launched by the merger or reviewers.

## Integration

Merge `9c6e5c87474b60b9dded5b1238639b8e8600e072` integrated the candidate into `87884325763e67112c12dc71397a05ead78a2a21` without conflicts. An explicit diff against the pre-merge head confirmed task 21's diagnostics, service installation/panel/binary and packaging tools are unchanged. The previously frozen task 21 package remains an older artifact and does not contain this merge.

Combined validation passed: format, locked/offline all-target check, all-target tests (**94 passed, 0 failed, 2 ignored**) and strict all-target Clippy (`-D warnings`) all exited 0. The ignored tests are the existing crash child entry (invoked through its parent) and the explicitly manual bounded-load observation. The suite rechecked the task 21 maintenance-marker regression, private native PDH failure/recovery and five-item taskbar fit/restoration. Raw logs: [format](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/27-merger/27-merger-fmt.log), [check](27-merger/27-merger-check.log), [tests](27-merger/27-merger-tests.log), [Clippy](27-merger/27-merger-clippy.log).

Commands use process-local `PATH` prefix `D:/Windows Kits/10/bin/10.0.26100.0/x64`, `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration` and `CARGO_BUILD_JOBS=2`: `cargo fmt --all -- --check`, `cargo check --locked --offline --all-targets`, `cargo test --locked --offline --all-targets`, and `cargo clippy --locked --offline --all-targets -- -D warnings`. FastCtx background startup and job listing were blocked by a malformed unrelated finished-job record; process inspection confirmed the command had not started, so checks used a direct `pwsh -NoProfile` session without modifying shared job records or global configuration.
