# Ticket 25 implementation and acceptance evidence

Implementation branch: `codex/ticket25-ini-skins`. Baseline: fixed Lite source
`930f17533d6098989ebad62f210aa97d75ef174b`. Independent review and merge verification
are complete; ticket 25 is resolved. See [final merger evidence](25-merger-review.md)
for the exact merged source, checks and remaining scope.

## Concrete compatibility

`SkinFile.cpp:303–394`, `SettingsHelper.cpp:27–58`, `IniHelper.cpp:374–414`,
`SkinFile.cpp:558–663`, `TrafficMonitorDlg.cpp:925–965`, and
`DrawCommon.cpp:63–79,109–134,169–212` establish the implemented INI path:

- Original `skin.ini`, `background.bmp`, `background_l.bmp`; no conversion.
- Upload/download/CPU/memory only, with the original large/small defaults, visibility,
  positions, width, text height, no-label flag, and alignment 0–3 including label/value
  separation. No old plugin ordinal or DLL ABI is inferred.
- Skin font name/point size/style bit mask; the Chinese default is `微软雅黑`, 10pt,
  from `language/Simplified_Chinese.ini`. Font height follows original MulDiv rounding;
  DEFAULT_QUALITY and FF_SWISS match original `FontInfo::Create`.
- COLORREF lists use the first color for missing entries and for a disabled per-item
  flag. Optional labels use the original four string keys.
- BMP drawing uses HALFTONE, brush origin zero, and SRCCOPY. Optional
  `background_mask.bmp` / `background_mask_l.bmp` are stretched, then mean RGB > 128
  defines the native window region. Missing/invalid/empty masks fall back to a rectangle.
- The read-only INI reader reuses the existing host-import reader's encoding and
  duplicate/spacing precedence. Missing backgrounds, invalid configuration, and unknown
  `show_` items return or display concrete feedback while the controller remains usable.

`DisplayContent` now includes typed item/label/value records; floating skin rendering
requests its concrete four items from the shared snapshot. Taskbar item selection,
collection, and historical accumulation are not changed by a skin switch.

`skin-settings.json` saves the selected directory, layout, and explicit font/color/label
overrides. Relative choices are resolved to an absolute directory before persistence,
so a different working directory at restart does not lose the selected resource.
The existing host import group mechanism applies retained choices once,
uses saved receipt baselines to protect later native choices, and retains original bytes.
For a legacy config without an executable-location pointer, the resource candidate is
`config parent/skins/name`. Missing resources require selecting the existing skin folder;
the implementation does not guess the original executable's location or rewrite it.

## DPI correction included in this ticket

The initial production-controller probe showed DPI-unaware floating windows (96 DPI,
awareness 0) virtualized by Windows at the current 150% scale. The floating view now
uses a scoped PMv2 thread context for creation and public geometry/layout/fullscreen
queries. Each scope restores its caller; the settings controller remains DPI-unaware.
This is a deliberate mixed-DPI arrangement, not a global manifest change.

Positions remain physical coordinates in the Rust floating interface and are fitted to
the work area. Original `TrafficMonitorDlg.cpp:1158–1159,2363` applies/saves coordinates
directly. No unsupported conversion of imported positions is guessed. A previous
unaware Rust build's virtualized pixel placement can differ after this correction.

Reference: [Microsoft mixed-DPI window creation and message contexts](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-improvements-for-desktop-applications),
[SetThreadDpiAwarenessContext](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setthreaddpiawarenesscontext).
Private native tests exercise creation from an unaware caller, restored caller context,
public updates, mask shape, and the previous floating recovery/retained-activation paths.
Synthetic WM_DPICHANGED is not claimed as an actual system DPI transition.

## Actual ordinary desktop pass

Independent data root: `E:/RIIR/TrafficMonitor-rs-notes/ticket25-actual-pmv2/data`.
The probe calls production `desktop::run_with_data`; the EXE embeds the production
`app.manifest`. Optional privileged process collection remained disabled. The fixture
disabled taskbar attachment. No real user data, service installation, UAC, SCM changes,
Explorer changes, or OS DPI changes were used. Every fixture process exited normally.
Latest visible pass PIDs: 36848 and 20436.

Captures and raw report:
`E:/RIIR/TrafficMonitor-rs-notes/ticket25-actual-pmv2/`.
Portable copies, the native-driver script, reference-comparison script, and raw report
are also committed under `25-ini-skins/` beside this note.

| Case at observed 144 DPI / awareness 2 | Physical geometry | Result |
| --- | --- | --- |
| [Original 皮肤11 small](25-ini-skins/legacy11-small.png) | 135 × 61 | Native button selection, real shared readings |
| [Original 皮肤11 large](25-ini-skins/legacy11-large.png) | 261 × 61 | Native checkbox/button switch, real shared readings |
| [Original 皮肤03 large](25-ini-skins/legacy03-large.png) | 330 × 64 | Original default layout/font and BMP |
| [Unknown item](25-ini-skins/unknown-item-feedback.png) | Operable settings + floating view | `show_gpu_l` explicitly reported |
| [Invalid config](25-ini-skins/bad-config-feedback.png) | Previous floating view retained | `width_l` integer requirement reported |
| [Missing directory](25-ini-skins/missing-feedback.png) | Previous floating view retained | Missing directory and recovery instructions reported |
| [Font/color/label overrides + restart](25-ini-skins/restart-legacy03-large.png) | 330 × 64 | Semibold 11pt style 3, four colors, TX/RX/CPU/RAM labels restored |

`ticket25-compare.ps1` renders the original BMP using independent literal baseline
dimensions/rectangles and the pinned original GDI algorithm. Excluding text rectangles,
the actual capture exactly matches 2,158 / 6,064 / 2,502 checked background pixels for
skin11 small / skin11 large / skin03 large respectively, with zero differing pixels.
Text positioning, alignment, no-label behavior, fonts, and override colors were also
visually inspected in the captures. This is not a claim of whole-window pixel identity
to an executed C++ binary; metric formatting follows the Rust shared display model.

The original six fixture resources were byte-compared with the fixed source and have
matching SHA-256 hashes, recorded in `artifact/source-and-fixture-hashes.txt`.

Exact actual-run source and symbols were preserved outside the worktree:

- `artifact/skin_desktop_probe.exe`: SHA-256 `847fcb7437fe7ffb3c13b593f6ff95877a78e23d0e853027b3a38268cfc1b8cd`.
- `artifact/skin_desktop_probe.pdb`: SHA-256 `99b50e81b6d84b3a2b2d6875266618d8bac75a87b4c4c9a3ada941c1db3d7860`.
- `artifact/source.zip`: SHA-256 `a1569f15132726a58fdd21bf11b172cd988ca80d4829f715de30f95e3148fb2f`.

These artifacts record the actual pre-integration run; final integration checks and any
later exact artifacts are recorded separately below.

## Automated checks

- Reader red then green: `ticket25-red.log`, `ticket25-green.log`.
- Retained import red then green: `ticket25-import-red.log`, `ticket25-green2.log`.
- Optional BMP mask native shape red then green: `ticket25-mask-red.log`, `ticket25-green2.log`.
- Public reader/import/formatter/floating boundaries: `ticket25-boundaries.log`.
- PMv2/private native checks: `ticket25-pmv2-tests.log`.
- Strict all-target clippy: `ticket25-clippy-all.log` (passed before integration).
- Before integration refresh: `cargo test --all-targets -- --test-threads=2` passed
  139 tests, zero failures, two existing ignored tests across 40 targets
  (`ticket25-all-tests.log`). Strict all-target clippy passed after the final fixture
  updates. Final integration refresh verification is recorded below when complete.

## Final integration refresh

Code is frozen at `bf2ee34875de92cc1ad0ab33333a3e785f614f59`; the final handoff commit
adds evidence only. The worktree merged foundation `6641376`, released ranking integration
`33f7997d17b5494f4b2f3a2678eab547ccd300ba`, and the copy-only service-panel tail `8ba04ae`.
Login registration/import outcomes, process details, recovery, disk formatting, process
item order and capture-state labels were preserved.

Process item records now update their typed label/value alongside the unchanged
`item(index)` and `process_parts(index)` interfaces. The ranking regression checks known
names and 8.0/4.0 KiB/s rates through both public formats. `FloatingWindow::bounds()`
returns physical bounds under the owned window's DPI context for the concrete ticket44
hover consumer; a private native regression compares it with a correctly scoped Win32
query while confirming that the original unaware caller context is restored.

Checks, committed under `25-ini-skins/checks/`:

- Foundation refresh: 175 tests passed, zero failed, two existing ignored.
- Ranking refresh at `5aab976`: full all-target suite passed 188 tests, zero failed,
  two existing ignored (`ticket25-final-tests.log`).
- The relative-path restart regression first reproduced the missing-resource failure
  in a child with another current directory (`ticket25-relative-red.log`), then passed.
- Final code: 39 focused tests passed across the skin, ranking, floating, import, and
  full desktop boundaries (`ticket25-final-focused.log`). This includes the new restart
  case, six legacy-skin tests in total. No extra full-suite claim is made after this
  narrow persistence fix and the copy-only tail.
- Final `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, and
  `cargo build --bins` passed. No final build executable was launched against user data.

Final source and both executable/PDB pairs are preserved outside the worktree in
`E:/RIIR/TrafficMonitor-rs-notes/ticket25-final/`. Exact sizes, SHA-256 values, compiler
version and the immutable code commit are in [artifacts.json](25-ini-skins/artifacts.json).
The source archive is `source-bf2ee348.zip` (SHA-256
`e177f77e22526958d4c235b0bac5526600f519d54e1c06bb0ba80ab66f0583df`). These final
build artifacts are separate from the exact executable/source used for the visible
pre-integration pass; later integration did not change the skin painting algorithm.

## Explicit remaining scope

XML skins and PNG alpha resources remain ticket 26. Actual multi-monitor and live system
DPI transitions were not performed; the observed desktop pass is the current single
monitor at 144 DPI. This ticket does not satisfy the separate seven-day stability gate.
