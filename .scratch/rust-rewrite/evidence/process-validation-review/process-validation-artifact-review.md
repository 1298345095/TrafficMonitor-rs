# Process validation artifact review

**Final static artifact review: PASS for product and validation tools.**

Reviewed actual `package-process-33f7997d/product/receipt.json`, product ZIP, clean extraction, packaged symbol manifests, native EXE/PDB metadata and executable resources. No binaries were launched or rebuilt.

Frozen source is `33f7997d17b5494f4b2f3a2678eab547ccd300ba`; independent Git tree resolution matches `539e96bc54ab18cb7e8dece1d7e0542d0f90ce0c`. The earlier preflight captured this source clean. Build ID `0.1.0-33f7997d17b5-1792239745439` appears independently in both actual product executables. Package declares release x64 and `-C target-feature=+crt-static`.

Independent SHA-256 recomputation and ZIP inspection verified:

- ZIP: `CBFE590F5B98789AFAC9A548983C834C26DD13290FD366492CECF716971CE44B`.
- All 12 receipt inventory entries, exact sizes/hashes, no extra ZIP files, and byte-for-byte equality with clean extraction.
- Desktop EXE: `0F427D379DA97C09D914820B71216A2C26AABE042B7C874DA792EE8E5E8AB3EC`.
- Service EXE: `97C4E4CDD7C91DF01A5AD38100A93A1C6D80AD604EB22DFB45DB724565973B8B`.
- Desktop PDB: `7585041BF2B9C91D6AA0BAD2BA8E0949728451342D2EAEC676AE2F4514DED5CD`.
- Service PDB: `A757F076F79AAAED617A5DC9198445950C9DC5603A092B9324C77D11B4EEFB46`.

Fresh `llvm-readobj` / `llvm-pdbutil` inspection matches each packaged symbol manifest:

| Role | EXE CodeView and PDB GUID | Age |
| --- | --- | --- |
| Desktop | `{4184148C-6C3C-4C2B-8211-8B52636E1D4E}` | 1 |
| Service | `{EA1C8979-4B61-45FB-BAB4-8A0601744AF5}` | 1 |

Both actual PEs are COFF x86-64. Their imports contain Windows system libraries and no VCRUNTIME/MSVCP/CONCRT dependency. Direct PE resource-directory parsing independently extracts desktop RT_MANIFEST type 24/name 1/language 1033: `asInvoker`, `uiAccess=false`, Windows 10 compatibility GUID `{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}`. The service has no embedded manifest; desktop compatibility is not inferred for it.

## Final helper and receipt closure

Independently recomputed final metadata hashes:

- `review-index.json`: `D92578E4848C42AF200FFB46E390CB70C3DFD0A49E9551A08ACD21A8D7F77C03`.
- `static-validation-receipt.json`: `B2984E9CB1F3F323FFDF5A6CD615A77AFBF949E16B09121884EF7D1EAD1D7038`.
- Validation-tool ZIP: `123CB6D4A4BEABC1290CFE0AA7F57885C5D12C0F4B55A33CA847740CED2E509C`.

All 20 tool ZIP/extraction files, exact inventory, sizes/hashes, and extracted byte equality pass independently. Fresh LLVM inspection verifies helper EXE/PDB hashes against the receipt, x64, import sets, no VCRUNTIME/MSVCP/CONCRT dependency, and empty actual PE resources:

| Helper | EXE CodeView and PDB GUID | Age | Embedded Build ID |
| --- | --- | --- | --- |
| `network_acceptance` | `{E14C7E0B-EF5A-4E69-A188-C537041DB1C3}` | 1 | Absent |
| `observe_recovery` | `{A45386DE-954C-472E-91C6-A1D939E4A69B}` | 1 | Matches product |

Network helper identity is explicitly external provenance, not a fabricated embedded ID: clean source commit/tree, original build script, successful release build log, exact command/static-CRT flags, binary/PDB hashes, and matched GUID/age. The source worktree independently remains clean at frozen `33f7997d`/tree `539e96bc`. The observer's actual import of `combase.dll` caused the preserved initial static-check failure. Independent read-only verification confirms `C:/Windows/System32/combase.dll` has Valid Authenticode signed by Microsoft Windows and Microsoft company/product metadata. The original build script remains archived with SHA `80B0F1F4...ABE7F8`; reviewed resume-only checks add that OS import and skip rebuilding, with SHA `D98B2435...DA348`. The successfully built binaries are unchanged. Frozen tool fault-script SHA independently matches `D210D586...CE72F1`.

Root's fresh baseline/candidate runtime extractions each independently verify all 12 manifest files against their inventories/hashes. The four original TrafficMonitor files still match `state-before.json`; its Run-absent/service-absent/no-PID entries are recorded snapshot observations, not fresh runtime queries by this reviewer.

Final runtime-plan SHA `5FF514C1A80D8BF852E77ECB4EF98712A99441A71C27BBF622BD299578041E94` was independently checked and reviewed; see the updated preflight review. **No remaining concrete static-artifact or plan blocker identified.** This does not establish live acceptance. No binaries were launched, rebuilt, installed or faulted. Frozen stale service-panel TCP-only wording remains a UI-copy limitation, not a capture-result claim. Source HEAD may advance separately without changing this identified artifact.
