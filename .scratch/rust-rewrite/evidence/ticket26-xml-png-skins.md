# 26 — XML / transparent PNG skin compatibility

Source candidate: `1a98a299ba45799e589e2ddca6cef13e650c1f49`, refreshed through root
`99f5b640d0deeafe607cd286ca46337d2f1aa18c`. Standards correction
`f8471c820350e362034793553ee3ceac3ee7f189` adds only eight precise SAFETY comment
lines to the four GDI+ resource destructors. Further integration convergence is
recorded below before handoff. Independent merger verification is complete;
ticket 26 is resolved within the scope in [26 merger review](26-merger-review.md).

## Original contract and implementation

Pinned original: `E:/RIIR/TrafficMonitor` at
`930f17533d6098989ebad62f210aa97d75ef174b`. Read-only source evidence:

- `SkinFile.cpp:89–155`: XML wins over INI. Image choice is independent of the
  config format: both PNG images must decode, otherwise both BMP images are used.
- `SkinFile.cpp:158–300`, `TinyXml2Helper.cpp:67–70`: original XML attributes,
  labels, colors, layouts, and nonempty/non-`0` booleans. UTF-8 labels and XML
  entities retain their text. Duplicate named placements keep their final value.
- `DisplayItem.h:5–30` and `DisplayItem.cpp:19–28`: Lite built-in color order is
  up/down/CPU/memory/GPU/disk/total speed/CPU frequency/today traffic. This is
  actual enum/map order, not inferred plugin ordinals.
- `DrawCommonEx.cpp:34–38,46–77,188–195`, `DrawCommonHelper.cpp:20–76,80–164`:
  GDI+ HighQuality interpolation, aspect-preserving centered FILL, GDI font
  conversion, no-wrap/no-fit-black-box text, centered line alignment, rounded
  measured widths, and original text-alpha repair.
- `SkinFile.cpp:558–615`: premultiplied per-pixel layered-window composition.
  `TrafficMonitorDlg.cpp:1028–1035` resets the layered style when changing image
  mode. `TrafficMonitorDlg.cpp:925–965` applies optional BMP masks to **both** PNG
  and BMP backgrounds; threshold/empty fallback remains the existing INI path.

`LegacySkin::read/text/monitor_items/render_png` preserve the original resources
and bind only the existing typed Upload, Download, CPU, memory, GPU, disk and CPU
frequency metrics. Unknown nodes, unavailable built-ins and opaque plugin-map IDs
retain their named placements and labels; visible entries report `不可用`, and
the skin settings show warnings. No DLL lookup, ABI adapter or generic plugin
framework is introduced. Sampling/unavailable values come from the shared display
model; missing metrics are never fabricated zeroes.

Existing four-item native overrides remain compatible. XML's additional built-in
labels/colors come from its definition. Skin selection, font/core-label/color
overrides, retained host-import promotion and native-change protection continue
through the existing store/import boundary. Invalid XML or unusable image pairs
return a filename/reason and keep the window operable. A corrupt PNG pair may use
the original BMP fallback, with an explicit warning. XML failure does not silently
select the neighboring INI definition.

The only added crate is pinned `roxmltree 0.21.1` (declared MSRV 1.60); the existing
`windows 0.62.2` bindings enable system GDI+. Context7 official library/source docs
were consulted for XML text/error positions and GDI+ function signatures. Windows
layering requirements were checked against [Microsoft's window documentation](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows)
and [UpdateLayeredWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow).

## Tests and gates

Approved seams: public read-only skin loader/text/frame renderer, production
`FloatingWindow::set_skin/bounds`, and public settings/import stores. No internal
mocks or test-only rendering branch is used.

- Reader first failed against the old four-item-only model, then passed on the
  byte-preserved bundled `xml_test` definition.
- PNG frame first failed for absent native renderer, then passed with source alpha
  and explicit 96/144 DPI layout sizes.
- Private non-input-desktop `set_skin` first failed loading PNG as BMP, then passed
  PNG ↔ BMP ↔ default switches, mode checks, missing-image retention and live HWND.
- Final original-source check exposed the PNG+BMP-mask rule. Native GetWindowRgn
  first failed without a mask, then passed the same threshold/geometry path as BMP.
- Regression coverage includes original INI defaults/spacing, XML/INI precedence,
  exact Lite color slots, boolean semantics, UTF-8/entities, retained unavailable
  placement followed by usable items, damaged XML/location, damaged PNG pair/BMP
  fallback, store restart/overrides, crop instead of distortion, and transparent
  edges. The synthetic crop sample is explicitly separate from original samples.
- Final source gates on `1a98a299`: `cargo fmt -- --check`, strict
  `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and
  `cargo build --bins --example skin_render_probe` passed, jobs=2. **203 passed,
  0 failed, 2 existing ignored**: bounded manual CPU-load observation and the
  crash-probe child fixture. No service, UAC, Explorer restart or OS DPI change was
  performed by these checks. The f8471c82 follow-up is comments-only.

Raw red/green and final logs are preserved under [26-xml-png-skins](26-xml-png-skins/).
Build output remained outside the worktree at
`E:/RIIR/TrafficMonitor-rs-notes/build-ticket26`, SDK rc PATH process-only.

## Independent frame comparison

`examples/skin_render_probe.rs` renders through the exact frame consumed by the
production layered window. `26-xml-png-skins/reference.ps1` independently
transcribes literal known layout/font/color values from the fixed original into
GDI+/GDI calls, without using the Rust parser. The checkerboard previews show only
these generated frame bytes, never a desktop screenshot.

Two byte-preserved samples: original `skins/xml_test` and `skins/0默认皮肤`
(`png_default` fixture). Six original files have SHA-256 equality with the pinned
source in `ticket26-fixture-hashes.json`. Both small/large layouts, explicit 96/144
DPI and default versus Microsoft YaHei 11pt bold+italic/core colors+labels were
compared: **16 cases, 379,320 pixels, zero differing pixels/channels**.
`comparison.json` preserves every case. Representative previews were visually
inspected for Chinese text, positions, colors and transparent edges.

Unsupported plugin placeholders are hidden only in the independent reference
comparison because the reference does not load old plugins. Their retained and
visible unavailable layout is exercised separately by reader/private/native tests
and the passive Windows composition observation. This is not a claim of running
the original C++ application or of old plugin-rendered pixel equivalence.

## Actual passive Windows composition

Coordinator authorized exactly one bounded passive run after reviewing exact
helper source and EXE. `passive.rs` is evidence-only, linked against the frozen
`1a98a299` production library. The exact production manifest was embedded and
extracted with mt; no global DPI manifest change was made.

- EXE SHA-256: `ccca5e0777fa4b6cefa1f6e517e67d3768fab1482c488510f63b9e0ddc60ca04`.
  Helper source SHA-256: `8c03211ae9ad5dc20908bf889dbce8cc36f2b93e06e679ac80ad660c1bdba971`.
- PID **48324**, exit **0** after about **4.1 seconds**, PID absent afterward;
  no retry. Both owned windows were destroyed, and the prior thread DPI context
  was restored. The desktop slot was released to the coordinator immediately.
- Ordinary no-activate, non-topmost owned solid backdrop at physical (40,80),
  440×260; production floating view initially at (56,96). No pointer, focus,
  topmost, collector, service, SCM, UAC, real user data or OS DPI action.
- Every screenshot crop pixel plus a two-pixel border was checked with
  WindowFromPoint to belong to the floating view or its owned solid backdrop.
  Foreground stayed unchanged. All four cases passed visibility; no unrelated
  foreground pixels were captured. The native window reported **144 DPI**.
- XML small 348×75: 2,448 nontext pixels; XML large 348×160: 11,616;
  INI/PNG small 348×60: 8,892; INI/PNG large 348×82: 6,558.
  All **29,514** checked actual background pixels had **maximum RGB difference 0**
  versus the premultiplied source frame composed over known owned RGB(32,80,128).
  The configured comparison tolerance was one channel unit; even that was unused.
- `compositing.json` and the four owned-window crops are preserved and visually
  inspected. Text comparison belongs to the independent full-frame reference;
  the actual compositing numeric check deliberately excludes original text
  rectangles and compares transparent/partial/opaque background pixels.

This verifies current single-monitor Windows compositing and current native DPI.
Explicit 96/144 frame rendering is separate. **Actual OS DPI transitions and a
second monitor were not exercised or claimed.** PNG mode transitions are native
private-desktop tests; full controller/click/restart UI interaction was established
for INI in ticket 25, while this ticket's selection/restart uses the public store.

## Retained artifacts and convergence

Outside the managed worktree:

- `E:/RIIR/TrafficMonitor-rs-notes/ticket26-render`: all raw/reference frames,
  previews and comparison report.
- `.../ticket26-passive/artifact`: exact executed EXE/PDB, helper source, extracted
  manifest and source archive `source-1a98a299.zip`; `.../output`: original owned
  crop bytes and composition report. No frozen executed artifact is overwritten.
- `.../ticket26-final`: source archive and desktop/service/render-probe EXE/PDB
  copies. `artifacts.json` distinguishes compiled 1a98 source from f847 comments.

The original resource files remain untouched. Independent Spec review reported
zero actionable findings; the Standards P3 documentation finding was corrected
and its narrow closure review passed. Original review reports are retained by the
coordinator.

## Final convergence and frozen delta

Exact root `87f6da8a3ee2e6d8687b7baf1ad5e5b704fab5f9` was merged in
`ef2ef99baf1961a96c98903a9f991d1d6e80d22a`. One mechanical conflict in the host
import preview list was resolved by retaining the incoming
`ranking_options_baseline` group and the existing `skins_baseline` group with its
generic `皮肤` label. There were no other conflicts or authored integration
behavior changes. The skin reader, renderer, floating native/mask/DPI files were
byte-identical to reviewed f8471c82 after this merge. Shared typed records,
`process_parts`, and zero-initialized ranking-area metadata remain intact.

On exact **ef2ef99b**, all convergence gates passed: **72 focused/shared tests**,
**214 all-target tests, 0 failed, 2 existing ignored**, formatting, strict
all-target Clippy and desktop/service binary builds. Logs named
`ticket26-convergence-*` preserve this completed run.

Final product source is **`9094ee284b6ab41b7aa2edea1086427f7a9f413e`**. Its only
product delta after the full convergence gates is the unavailable
`today_traffic` fallback label `已用流量: ` → **`总流量: `**. The confirmed source
is original `DisplayItem.cpp:117–118` (`IDS_TRAFFIC_USED`) and
`language/Simplified_Chinese.ini:41` (`总流量`). The public reader/text regression
failed on the exact former label, then all **six XML tests** passed with the
correction; final formatting and diff checks passed. This default-label-only
delta touches no available metric, font, image, renderer, native window, mask or
DPI code and is absent from all reference/passive fixture layouts. At the
coordinator's instruction the complete suite and actual desktop run were not
repeated solely for this literal. The final binary packaging build also passed.

Final exact source ZIP, desktop/service EXE/PDB and SHA-256 metadata are outside
the worktree at
`E:/RIIR/TrafficMonitor-rs-notes/ticket26-final/converged-9094ee2/`;
`converged-artifacts.json` is the committed portable pointer. Earlier executed
passive and independent-reference artifacts retain their original identities.
Final original HEAD remained `930f17533d6098989ebad62f210aa97d75ef174b`, tracked
original working tree clean.

Final handoff adds only evidence/ticket commentary after 9094ee2. No ignored or
untracked worktree artifact is needed beyond the committed evidence and retained
external notes. The managed worktree may be archived after the independent
merger completes; no manual artifact deletion was performed.
