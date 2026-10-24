# Ticket 40 official-source probe — independent Standards review

**PASS — 0 actionable Standards, Fowler or ownership findings.**

Fixed engine: `c15ce9f0d8d39ca93601d2a16dfbdcd028805da9`.
Declared path-dependency head: `114d164cdd0e5312e696e767cb06808c53c7941f`.
Frozen EXE SHA-256: `FF8CBAE1C54992F6368F9C706EC4CA4E445449FAD5DEF45EEB55B2CD56ECE31B`.

Independently verified receipt hashes for the EXE, Rust source, runner and Cargo.lock. The clean path dependency's src/tests/examples/Cargo/build/manifest objects match c15 at both the declared head and current HEAD. Every locked engine package, version, checksum and dependency list matches c15; only the standalone probe's root-package record is additional. No dependency upgrade was introduced.

The default CLI branch returns before directory creation or worker construction. Opt-in requires a fresh absolute root; the runner constructs it under external notes and does not use AppData or old databases. One explicit request_update, no tick, and one fixed official raw-GitHub source per family constrain source attempts without implicit mirror fallback. The reused engine retains explicit Direct, ordinary TLS validation, 128MiB validation limits and its configured connect/global budgets. The probe's waiting loop has a 660-second shutdown/error boundary and does not join slow worker I/O. Failed/partial results remain visible and return failure; post-install lookups are offline.

The PowerShell runner has Stop semantics, sound variable/path quoting, a prelaunch EXE hash check and explicit UTF-8 JSON receipt output. Its synchronous native invocation waits for its own child and captures that invocation's exit code; no process-name/PID cleanup, system operation or unrelated-window handling is present. Output is bounded by two family reports, one attempt each, capped files and two local region lookups. Source/attempt data remain data.

This is a machine-specific opt-in probe, so no release framework or additional certificate-chain ceremony is needed. PASS does not authorize its execution or establish source reachability. Only passive source/file/hash/Git checks were performed—no reviewed script/EXE, tests, HTTP/network, native/UI/Shell/service operation. Spec results were not read.
