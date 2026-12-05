# One authorized quiet observation — not accepted as idle

The parent released one quiet slot after the coordinated project builds/tests
finished. Before execution the acceptance threshold was explicitly fixed at
**all five one-second CPU samples ≤10%**. There was one ordinary frequency test
and one independent five-sample `Get-Counter` observation. No ignored load test,
added load, GUI, retry, repeated polling until green or unrelated process shutdown
was performed. The earlier 44–94% background observations and controlled-load
results remain unchanged; this attempt does not relabel them as idle.

## Source, build and execution identity

The clean `codex/resume-27-frequency` worktree fast-forwarded from `297ee221` to
exact integration `5b92d58669c74d7f52cf71a6576c4073d0a8cb61`. Source
`c2cab0dabc2b36ffb9a9189068d224c0d817f236` adds exactly one diagnostic line before
the original assertion in the existing ordinary test:

```rust
println!("phase=one-second frequency_ghz={:?}", sample.cpu_frequency_ghz);
```

The product, existing assertion and Cargo.lock did not change. The only build
command was `cargo test --offline --test cpu_frequency --no-run --message-format=json`,
with `CARGO_BUILD_JOBS=2`, target
`E:/RIIR/TrafficMonitor-rs-notes/build-resume27` and process-local SDK PATH prefix
`D:/Windows Kits/10/bin/10.0.26100.0/x64;`. It finished successfully in 57.03s
without executing a test. The [build log](narrow-build.log) and
[frozen receipt](ready-before.json) record that preparation. The complete build
JSONL remains at `E:/RIIR/TrafficMonitor-rs-notes/ticket27-c2cab0d-narrow-build.jsonl`.

Frozen artifacts remain outside the worktree:

| Artifact | SHA-256 |
| --- | --- |
| `E:/RIIR/TrafficMonitor-rs-notes/ticket27-artifacts/c2cab0d/cpu_frequency.exe` | `783DAF2C5BDC5F411546698051CD642D10974E8CF9998090260583DB1C646591` |
| same directory, `cpu_frequency.pdb` | `E8BADFA95B405CB50AF4F7E70620179EF5E7F6D18D410CC5523293DF84264E99` |

The EXE hash was checked before the one run. Its exact arguments were
`--exact real_windows_cpu_frequency_is_available_without_service --nocapture --test-threads=1`.
The receipt's preparation-time `actual_executed: false` is intentionally retained;
the subsequent raw report/log establishes execution. No older test EXE is
attributed this diagnostic or this observation.

## Observed values and threshold

PID **31716** printed `Available(3.1257605752386644)` GHz at phase `one-second`.
The existing test passed and exited normally with code0; a read-only lookup
confirmed the PID absent. The coordinator was immediately notified and the
quiet slot released. External `DateTime.UtcNow` readings bracket the run at
**2026-10-17T14:50:51.6400215Z–14:50:57.5892400Z**; process ExitTime is separately
recorded as `2026-10-17T14:50:53.2713140Z`.

The independent command was `Get-Counter` with
`\Processor Information(_Total)\% Processor Performance` and
`\Processor(_Total)\% Processor Time`, `-SampleInterval 1 -MaxSamples 5`.
Both counter statuses were0 in every sample. In collection order:

| Sample | CPU % | Total performance % | Reference estimate GHz |
| --- | --- | --- | --- |
| 1 | 22.3839777252 | 117.1803165731 | 3.0466882309 |
| 2 | 18.3032555374 | 114.1453645129 | 2.9677794773 |
| 3 | 23.1757251714 | 115.6856722029 | 3.0078274773 |
| 4 | 15.2231147910 | 112.0540108022 | 2.9134042809 |
| 5 | 13.4700819750 | 114.1313281540 | 2.9674145320 |

CPU **13.4701–23.1757%** exceeds the predeclared ≤10% threshold. This is a valid
ordinary frequency read, **not an accepted idle-frequency observation**. Ticket27
remains in-progress, the final acceptance box remains unchecked, and the resolved
count remains23/48. No second observation followed.

The reference estimate uses the previously recorded2600MHz nominal baseline:
`performance_percent / 100 × 2.6`. The product uses the pinned Lite formula with
the highest `PROCESSOR_POWER_INFORMATION.MaxMhz`; a different counter or a
per-core/max-boost tool is not an equality oracle. Native and reference queries
have separate baselines/intervals, so their samples are not exactly synchronized
and no point-by-point numerical equality is claimed.

## Timestamp qualification: preserve, do not correct

After the run, reading [reference.json](reference.json) exposed a timestamp
inconsistency. The helper serialized the `Get-Counter` sample-set
`Timestamp.ToUniversalTime()` as fields named `timestamp_utc`, yielding
**2026-10-18T05:50:53.3438040Z–05:50:57.3798647Z**. Those values disagree with
the external UTC envelope above. They are retained exactly as emitted, but are
**not verified UTC sample times** and cannot establish temporal alignment with
the Rust sample. The cause is not inferred. There was no new counter query or
timestamp-correction attempt.

The externally recorded reference-call envelope is separately
`2026-10-17T14:50:51.6994790Z–14:50:57.3817223Z`. Only that external envelope,
the recorded one-second command interval and sample order are used to describe
when this observation occurred. Raw reports retain their original field names
and optimistic `reference_valid` status meaning valid counter status/count;
that boolean does not validate the provider-derived timestamp conversion.

[report.json](report.json), [reference.json](reference.json),
[Rust stdout](rust-frequency.log), [stderr](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/27-frequency/quiet-c2cab0d/rust-frequency-stderr.log),
[receipt](ready-before.json) and [hashes](hashes.json) are byte-identical copies
of the canonical originals in
`E:/RIIR/TrafficMonitor-rs-notes/ticket27-c2cab0d-quiet-once/`. No raw timestamp
or other raw result was rewritten. This evidence tail adds no build, test,
load, UI or sampling operation.
