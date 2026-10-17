# Ticket 09 independent merger review

Reviewed the TCP candidate against integration base `01ca895847b0ef111ba714d1ff8dee6e03ba76c5`, initially at `962038d29f33ca0ccec227dc2c1019862e3b2a75`. Separate Standards and Spec reviewers ran independently. Standards found no documented breaches or actionable baseline smells. Spec found one P2 identity attribution defect: ETW loss left cached PID lifetimes intact, allowing missed process lifecycle events around PID reuse to carry an old name/creation time into later Available snapshots.

Fix `770f8e55d16532318e02ba3be855a4de9bdb8ada` clears identities on either loss-counter change under the same shared mutex used by callbacks. Narrow independent re-review accepted the fix and read the actual red/green regression logs. The fixture runs native TCP records through TDH, changes PID 42 from old.exe/creation 100 to new.exe/creation 200 without lifecycle records, and verifies the later Available snapshot contains the new identity and literal 4,096 download bytes for both event-loss and real-time-buffer-loss cases.

Frozen candidate `f99079bdf77443e2d79aabd8a0e9f79bf6cd3512` was merged with `--no-ff` as `cc21bd6e10d784c3800cfbaa6ac2dd5db18e4a50`, preserving integration `d59b28a0879046aaa9b6bf97b4138fb2464c3175` and its tickets 21/27. `git diff 8ce25a1087a12ad327d33955c1d6d075da342791..cc21bd6e10d784c3800cfbaa6ac2dd5db18e4a50 -- . ':!.scratch'` is empty: all executable/test/Cargo/build/documentation/tool inputs remain byte-identical to the immutable package source. Subsequent source commits contain evidence only.

## Independent package verification

- Build ID: `0.1.0-8ce25a1087a1-1792234269946`; source tree `ecc7042b6f8bf46aaac7a6815271727a8953a5cb` matches Git and the clean-source package manifest.
- ZIP SHA-256: `7FA4EB86B403A67A3A8BAD0F683E259B25B5A334289D4F7507F8CA1F529F6B84`. A fresh independent extraction verified inventory, lengths and every manifest hash, including executable/PDB identities in the symbol manifests.
- LLVM read each extracted executable's CodeView directory and each actual PDB. Desktop GUID `{E7117B00-2D8F-446A-AB30-6F7E458906D8}` and service GUID `{986858F9-7C15-4632-A87E-1A9ED634B004}`, both age 1, match across raw files and manifests. Both executables contain the declared build ID.
- Raw imports contain Windows system DLLs and no dynamic CRT dependency. The frozen standalone helper also passed hash/import inspection: SHA-256 `59F0F454F2E017945A62412A89104F6FEAAAB62D889662D28EFFA0D5930C53E3`.
- External artifacts: `E:/RIIR/TrafficMonitor-rs-notes/package09-candidate1/independent-review.json`, fresh `package09-independent-extraction/`, and `independent-*-codeview.txt`, `independent-*-pdb.txt`, `independent-*-imports.txt`. No executable was launched for these checks.

## Combined checks

The exact candidate source passed `cargo test --offline --all-targets`: **100 passed, 2 ignored, 0 failed**, plus formatting and strict all-target Clippy. The ignores are the existing deliberate crash test and the explicit native PDH runtime fixture. The candidate logs are retained in `09-package/`.

With source equality established, the merger reused that full-suite evidence and ran focused checks from the merged root: `cargo fmt --all -- --check`, `cargo check --offline --all-targets`, and `cargo test --offline --lib loss_does_not_reuse_an_old_process_identity_in_later_available_snapshots`. All passed with `CARGO_BUILD_JOBS=2` and the implementer's confirmed-idle target `E:/RIIR/TrafficMonitor-rs-notes/build-resume09`; logs are retained in `09-merger/`.

Ticket 09 remains **in-progress**. No actual ETW session, SCM installation/update, UAC, visible desktop/taskbar launch, or controlled real TCP acceptance was performed by this merger. Package eligibility and offline checks do not establish real capture acceptance.
