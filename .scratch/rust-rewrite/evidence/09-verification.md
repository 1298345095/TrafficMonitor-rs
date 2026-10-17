# 09 verification — TCP service path

## State

Implementation is on isolated branch `codex/resume09-tcp`, originally based on integration `2c14f862ab30db48e365750b2ea74eabc347d528`. Real SCM/LocalSystem TCP acceptance has **not** been run by this implementer. No installation, elevation, ETW session, shared kernel logger mutation, actual taskbar slot or user desktop launch was performed. Ticket 09 stays in progress pending coordinated candidate-package acceptance.

## Implemented boundary

- Service-owned independent ETW TCP collection, TDH payload PID/size decoding, bounded measured-interval snapshots and explicit availability/error/loss state.
- Connection-owned request/release lifetime, latest-snapshot IPC, native service-panel display using a worker and UI channels. Service capture failure becomes data unavailable, without exiting the desktop.
- Repeatable ordinary-permission acceptance helper with separate paced local TCP endpoint processes and explicit stop/disconnect checks; see [procedure and accounting](../../../docs/testing/process-tcp.md).

## Executed evidence

- TDD sampler red: unresolved `process_monitor` public seam, then green against literal 12,288 upload / 4,096 download bytes over two seconds, yielding 6,144 / 2,048 B/s; a later empty interval contains no stale rows. Raw log: external notes `resume09-test.log`.
- TDD pipe red: missing public snapshot operations, then green through actual Windows named pipes, UTF-8 process identity, session/sequence/time/byte fields and release-to-Idle. Existing identity, malformed-frame, independent-lease and early-disconnect tests remain covered. Logs: `resume09-pipe-red.log`, `resume09-pipe-green.log`.
- Native decoder red: missing decode boundary, then green through the actual Windows TDH API using the documented TCP v2 fixture. Payload PID 42 wins over header PID 999; Send/Recv direction and literal 12,288 bytes match; Connect/Disconnect/Retransmit/Copy are excluded. Logs: `resume09-decode-red.log`, `resume09-decode-green.log`. These are synthetic events, not real ETW capture.
- Real-pipe panel worker regression passes: snapshot reaches the update channel; refresh preserves a lease; a server which deliberately stops polling does not prevent prompt Quit and subsequent disconnect release. Log: `resume09-focused.log`.

The external log root is `E:/RIIR/TrafficMonitor-rs-notes/`; build artifacts use `build-resume09` there. `cargo test --offline --all-targets` passed **91 tests**, with one existing deliberate crash test ignored (`resume09-all-tests.log`). After the final FFI buffer-lifetime change, fmt, strict all-target Clippy and the focused process/pipe/panel suite passed (`resume09-freeze-clippy.log`, `resume09-freeze-focused.log`). Commands use `CARGO_BUILD_JOBS=2` after the shared host reported process pressure. Candidate package identifiers and real acceptance will be appended by the coordinated runtime pass; no runtime acceptance checkbox is inferred from offline checks.

## Independent review correction: identities after lost lifecycle events

The two-axis independent review found a P2 correctness issue in the initial candidate: an event/buffer loss marked an interval Interrupted but left cached PID identities intact. If the lost records included ProcessStop and ProcessStart for a reused PID, later Available data could retain the old process name/creation time indefinitely.

The collector now clears every cached PID identity under the same event-state mutex whenever either queried loss counter changes, including when another failure also makes the snapshot unavailable. The affected interval stays Interrupted and subsequent events resolve the current Windows process identity again. The native snapshot assembly accepts already-queried status/loss values through a private boundary so this can be tested without starting ETW.

The regression sends documented native TCP records through the real TDH decoder, mocking only the Windows process-identity lookup. It publishes old PID 42 / `old.exe` / creation 100, omits lifecycle records across simulated loss, then supplies PID 42 / `new.exe` / creation 200. Before the fix the later Available snapshot incorrectly contained `old.exe` (raw assertion failure in `resume09-pid-loss-red.log`). After the fix both event-loss and real-time-buffer-loss variants publish `new.exe` with the literal 4,096 download-byte delta and Available state (`resume09-pid-loss-green.log`). Strict all-target Clippy also passed (`resume09-pid-loss-clippy.log`). Assertions use published snapshot identity/bytes/state, not cache contents. No native ETW session, SCM change or UAC was involved.

The correction is committed as `770f8e5`, then integration `87884325763e67112c12dc71397a05ead78a2a21` (ticket 21 including its maintenance-marker repair) was merged into this branch at `6ee0cd3`. On that merged source, all **96 tests** passed with one existing deliberate crash test ignored, along with fmt and strict all-target Clippy (`resume09-loss-merged-tests.log`, `resume09-loss-merged-clippy.log`). The source tree is clean. A packaged candidate and real service acceptance are still pending; earlier candidate `962038d` is superseded and must not be used for new acceptance.

## Frozen package after integration of tickets 21 and 27

The final executable source is clean commit `8ce25a1087a12ad327d33955c1d6d075da342791`, which contains integration `9c6e5c87474b60b9dded5b1238639b8e8600e072` and the reviewed identity-loss correction. Later merge of `d59b28a` only preserves ticket-27 review evidence. On the executable source, fmt, all **100 tests** and strict all-target Clippy passed; two deliberate manual/crash tests remain ignored. The raw final logs and red→green loss regression are preserved under [09-package](09-package/).

`tools/package.ps1` built the package with `-C target-feature=+crt-static`, using the idle E: ticket-21 cache and two jobs. BUILD_ID is `0.1.0-8ce25a1087a1-1792234269946`. The ZIP is `E:/RIIR/TrafficMonitor-rs-notes/package09-candidate1/TrafficMonitor-rs-0.1.0-8ce25a1087a1-1792234269946-windows-x64.zip`, SHA-256 `7FA4EB86B403A67A3A8BAD0F683E259B25B5A334289D4F7507F8CA1F529F6B84`. The fresh extraction verified all 12 files. Independent merger verification confirmed source/tree provenance, both embedded build IDs, raw PE/PDB GUID+age pairing and absence of unbundled compiler runtimes. See the preserved [receipt](09-package/receipt.json), [manifest](09-package/PACKAGE.json) and [independent review](09-package/independent-review.json). No binary was launched during packaging or this verification.

The companion helper is frozen separately at `E:/RIIR/TrafficMonitor-rs-notes/package09-candidate1/validation-tools/tcp_acceptance.exe`, SHA-256 `59F0F454F2E017945A62412A89104F6FEAAAB62D889662D28EFFA0D5930C53E3`, built from the same `8ce25a1` source and static-CRT flags. It is outside the product ZIP; its build log and [provenance](09-package/helper.json) are preserved. Run at ordinary permission with `--output <absolute-report.json>` only after the separately coordinated service install/update has passed. Neither the helper nor the product binaries were executed by this implementer. Real LocalSystem capture, controlled TCP runtime results, native live-rate display and stop/disconnect acceptance remain pending; ticket 09 stays in progress.
