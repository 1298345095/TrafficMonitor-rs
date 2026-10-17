# Frozen process-validation package: static evidence

后续 2026-10-17 协调器已执行实际批次；结果与限制见 [runtime evidence](process-runtime-33f7997d.md)。本文“未来 / 待执行”描述保留为当时静态准备的历史状态；实际批次既有通过项也有失败项，不构成总体验收通过。

2026-10-17. Package source is deliberately pinned to
`33f7997d17b5494f4b2f3a2678eab547ccd300ba`, clean tree
`539e96bc54ab18cb7e8dece1d7e0542d0f90ce0c`; it is not the later integration
HEAD. Build ID: `0.1.0-33f7997d17b5-1792239745439`. Product and separate
validation tools were built release x64 with static MSVC CRT
(`-C target-feature=+crt-static`), jobs 2, using rustc/cargo 1.98.1. No product or
validation-helper executable was launched during static packaging, independent
review or this documentation pass. This is preparation evidence, not new runtime
acceptance.

## Artifact identities

All paths below are beneath the external evidence root
`E:/RIIR/TrafficMonitor-rs-notes/`. Binaries, ZIPs, PDBs and large evidence remain
there; only this summary and the small final independent reports are committed.

| Artifact | External relative path | SHA-256 |
| --- | --- | --- |
| Product ZIP | `package-process-33f7997d/product/TrafficMonitor-rs-0.1.0-33f7997d17b5-1792239745439-windows-x64.zip` | `CBFE590F5B98789AFAC9A548983C834C26DD13290FD366492CECF716971CE44B` |
| Validation-tool ZIP | `package-process-33f7997d/TrafficMonitor-rs-validation-tools-0.1.0-33f7997d17b5-1792239745439-windows-x64.zip` | `123CB6D4A4BEABC1290CFE0AA7F57885C5D12C0F4B55A33CA847740CED2E509C` |
| Full static receipt | `package-process-33f7997d/static-validation-receipt.json` | `B2984E9CB1F3F323FFDF5A6CD615A77AFBF949E16B09121884EF7D1EAD1D7038` |
| Review index | `package-process-33f7997d/review-index.json` | `D92578E4848C42AF200FFB46E390CB70C3DFD0A49E9551A08ACD21A8D7F77C03` |
| Final runtime plan | `package-process-validation-plan.txt` | `5FF514C1A80D8BF852E77ECB4EF98712A99441A71C27BBF622BD299578041E94` |

| Executable | SHA-256 | Actual embedded manifest / Build ID evidence |
| --- | --- | --- |
| Desktop | `0F427D379DA97C09D914820B71216A2C26AABE042B7C874DA792EE8E5E8AB3EC` | `asInvoker`, `uiAccess=false`, Windows 10 compatibility GUID; embedded Build ID |
| Service | `97C4E4CDD7C91DF01A5AD38100A93A1C6D80AD604EB22DFB45DB724565973B8B` | No embedded manifest; embedded Build ID |
| `network_acceptance` | `9EF05AB6154C08A04687E28727E58BB6403D7EADEE4397F82468C33C68B3FD49` | No embedded manifest or Build ID; external frozen source/tree, command/flags and matched EXE/PDB provenance |
| `observe_recovery` | `1FF0321F071758D6DABC6798E1EC27BCE160DCBAEFC79177BC13471BD973ACAA` | No embedded manifest; embedded Build ID |

Helper symbol identities (age 1 in each matched EXE CodeView/PDB pair):

- `network_acceptance`: GUID `{E14C7E0B-EF5A-4E69-A188-C537041DB1C3}`;
  PDB SHA-256 `BAE4F7A0B6C5F61929DB8EB2C4485F2AFA1CCE103279C728F206DC7102F629C5`.
- `observe_recovery`: GUID `{A45386DE-954C-472E-91C6-A1D939E4A69B}`;
  PDB SHA-256 `875C3AF98752FC5B2F1EC9E3178905B6C87C49B74766E0CB9BB6F44D99E65374`.

Product PDBs and symbol manifests are in the product ZIP and
`package-process-33f7997d/product/symbols/0.1.0-33f7997d17b5-1792239745439/`.
The full receipt records imports, executable resources, symbol identities,
20 verified helper-extraction files and the build environment. Desktop manifest
compatibility is not inferred for service/helpers. No VCRUNTIME/MSVCP/CONCRT
imports were found; static CRT does not mean absence of Windows system DLLs.

## Preparation correction and independent review

The initial helper import check failed because its explicit Windows DLL list
omitted `combase.dll`. The existing successful builds were retained. Inspection
identified `C:/Windows/System32/combase.dll` as a validly signed Microsoft Windows
COM runtime; the list was corrected and static checks resumed without rebuild
or source changes. Original failure and original build script are preserved in
`package-process-33f7997d/initial-static-check-failure.json` and
`prepare-original-build-script.ps1`. Final prepare-script SHA-256 is
`D98B2435D9966535D66D22323EF329E89338C1C6802F457B2C7D6A15EE8DA348`;
the original script was `80B0F1F41071B1177D083716A632FDD30F0BBD4AA64947935C6A26DE16ABE7F8`.
Fault-script static checks parse and compile its literal declaration block;
they do not invoke fault methods.

Final independent reports: [preflight](process-validation-review/process-validation-preflight-review.md)
and [artifact review](process-validation-review/process-validation-artifact-review.md).
Both final reviews passed: no remaining concrete static-artifact or plan blocker
was identified. The artifact reviewer independently verified all 12 product and
20 validation-tool inventory entries, EXE/PDB identities and both fresh runtime
extractions. Earlier pending language in the reports is historical; their final
closure paragraphs govern the final static result.
The external `package-process-33f7997d/review-index.json` is the artifact and
receipt navigation index. Earlier review plan hashes/five-consent wording are
historical; the final plan hash above specifies **six separate UAC interactions**:
baseline Install approval, candidate Update denial, Update approval, bounded
SuspendConsumer approval, separately repinned ExitProcess approval, Uninstall
approval. This document neither executes nor grants fresh runtime consent.

## Fresh extraction and pre-runtime state

Root prepared and hash-verified 12 files in each fresh extraction, recorded in
`process-runtime-33f7997d/fresh-extractions.json`:

- Baseline: source `8ce25a1087a12ad327d33955c1d6d075da342791`, Build ID
  `0.1.0-8ce25a1087a1-1792234269946`, ZIP SHA-256
  `7FA4EB86B403A67A3A8BAD0F683E259B25B5A334289D4F7507F8CA1F529F6B84`,
  extraction `process-runtime-33f7997d/baseline/`.
- Candidate: frozen source/Build ID/product ZIP above, extraction
  `process-runtime-33f7997d/candidate/`.

`process-runtime-33f7997d/state-before.json` at
`2026-10-17T12:28:09.5539300Z` records service absent, no owned product processes,
Run value absent, all four original TrafficMonitor configuration/history hashes
and the existing native `host-traffic.json` hash. This is a timestamped baseline;
immediately before any future runtime batch the coordinator must recheck state.
No application/helper was launched to obtain these static records.

The frozen service panel still contains the known TCP-only/no-UDP text, fixed
separately in later integration `da24054`/`7274000`; this package is intentionally
not rebuilt. That text is not capture evidence. Real four-combination capture,
positive GUI data, idle heartbeat delivery, upgrade-policy migration,
crash/stall/disconnect recovery, final lease release/Idle and preservation remain
future coordinated runtime work. TUN, actual DPI changes, Run/login/logout and
other excluded scenarios retain their existing pending status. Static readiness
does not resolve tickets 10 / 14 / 15 / 22; the resolved total remains **20 / 48**.
