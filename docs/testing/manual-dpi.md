# Taskbar and WinUI manual DPI validation

The old process-details Win32 form, its acceptance executable, and the taskbar smoke observer that read the old form's diagnostic/memory STATIC controls have been retired. Their historical evidence remains in Git and `.scratch`; it does not establish DPI acceptance for the WinUI forms.

Current automated checks use private, invisible desktops:

```powershell
cargo test --locked -p TrafficMonitor-rs --bin TrafficMonitor-rs --test taskbar_display --test ranking_interactions -- --test-threads=1
cargo test --locked -p TrafficMonitor-rs --bin TrafficMonitor-rs app::modern_ui::native_tests::close_to_tray_reopen_and_shutdown -- --ignored --exact --nocapture --test-threads=1
```

The WinUI fixture requires the configured Windows App Runtime and covers settings, feature windows, hover cards and normal shutdown. These checks do not change system scaling or prove readable pixels on a real Explorer/StartAllBack taskbar.

For real DPI acceptance, use a frozen build and a separately coordinated user session. Keep the same taskbar and WinUI process/window lifetimes alive while the user changes the monitor from 125% to 150%; record actual HWND DPI and physical bounds before and after. Review taskbar reservation, numeric units, complete WinUI tables/buttons, scrolling, hover placement, and close/reopen behavior. Preserve logs, screenshots, binary hashes and matched symbols outside build output; restore the user's original scale after normal exit. Missing real observations remain unverified. Collection, service installation and login registration are independent operations and are not required for DPI validation.
