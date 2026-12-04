# Native taskbar layout adapter

`traffic_monitor_taskbar_layout.dll` preserves the Windows 11 taskbar backdrop while reserving real space for the desktop-owned monitor. Ship it beside `TrafficMonitor-rs.exe`; `tools/package.ps1` builds and includes it. Classic/StartAllBack taskbars retain the existing HWND reservation.

The DLL connects through XAML Diagnostics and runs property operations on the element's owning UI thread. It selects `Taskbar.TaskbarFrame > Grid#RootGrid > ItemsRepeater#TaskbarFrameRepeater`, maps the XAML hosting root back to the requested HWND, and rejects a repeater that contains the notification area. It changes only the repeater's left Margin. It retains the original boxed local value, clears overrides that were originally nonlocal, and avoids overwriting a value replaced by another layout owner. Normal release restores every UI thread, unsubscribes, and releases its diagnostics-site references before retiring the mailboxes. The desktop processes synchronous sent callbacks while waiting for completion, leaving posted controller commands queued. It waits for completion before reconnecting. A wait-only owner-process handle triggers release after unexpected desktop exit.

`windows` and `windows-core` remain at 0.101.0. That release's pregenerated `windows` source does not contain the XAML diagnostics interfaces; `build.rs` uses Microsoft's `windows-bindgen` and SDK metadata for those interfaces and the native XAML hosting interface. The DLL has no Reactor/App Runtime dependency. Its COM entry points stay loaded until Explorer exits, including after diagnostics detach. Restart Explorer before replacing a loaded DLL file, or stage the next build in another directory.

Production attachment disables visual-tree logging and accepts the narrow taskbar reservation protocol. `layout-probe` is an explicit diagnostic executable: its `attach` mode enables tree/property logging and diagnostic writes for isolation work. These handles are session-local and must never be persisted as target identities.

Run the real, noninteractive XAML regression scene with an installed Windows App Runtime:

```powershell
pwsh -File tools/verify-taskbar-layout.ps1 -OutputDirectory E:/RIIR/TrafficMonitor-rs-notes/layout-check-01
```

The script freezes its binaries outside Cargo output, never switches the input desktop, checks 134/302/450px reservation and button redistribution, preserves the background and notification geometry, and verifies local/default restoration, detach with a live lease, and three reconnection cycles. The desktop example `taskbar_live_acceptance` explicitly exercises the production monitor path on the current taskbar without opening user preferences or a collector. It reconciles every 250 ms and runs for 20 seconds by default; an optional second argument selects 1–120 seconds, for example `taskbar_live_acceptance ranking 120`. Closing its published controller HWND ends the scene early through normal detach.

Native acceptance on Windows build 26200 at 144 DPI, left alignment, covers accurate 134/302/450px slots, task-button label compression, an unchanged notification area and full-root content bridge, normal release, immediate reconnection, owner-process exit, and transparent monitor background samples matching the original taskbar. Windows 11 VM build 26300.9974 additionally covers center/left alignment with minimal, four-item, and ranking scenes at 150% scaling, plus live 150% → 125% → 150% changes in one monitor process. Evidence and the teardown diagnosis are recorded in `.scratch/native-taskbar-backdrop/issues/01-preserve-native-backdrop.md`. Live full-taskbar pressure, multiple displays, and other builds remain unverified. Unsupported trees report an error without moving the backdrop.
