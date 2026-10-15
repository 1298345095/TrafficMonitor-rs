param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$Report = "$PSScriptRoot/../target/desktop-smoke.json"
)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class DesktopSmokeNative {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct NotifyIdentifier {
        public uint Size; public IntPtr Window; public uint Id; public Guid Guid;
    }
    public delegate bool EnumWindowProc(IntPtr hwnd, IntPtr parameter);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowProc callback, IntPtr parameter);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll")] private static extern bool PostMessage(IntPtr window, uint message, UIntPtr wp, IntPtr lp);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW")] public static extern IntPtr ReadText(IntPtr hwnd, uint message, UIntPtr capacity, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] private static extern IntPtr Send(IntPtr hwnd, uint message, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("advapi32.dll", SetLastError=true)] public static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError=true)] public static extern bool GetTokenInformation(IntPtr token, int tokenClass, out int value, int length, out int returned);
    [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr handle);
    [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref NotifyIdentifier identifier, out Rect rect);
    private static byte[] heldMemory;
    public static void HoldMemory() {
        heldMemory = new byte[512 * 1024 * 1024];
        for (int page = 0; page < heldMemory.Length; page += 4096) heldMemory[page] = 1;
    }
    public static void ReleaseMemory() { heldMemory = null; }
    public static int TrayRect(IntPtr window, out Rect rect) {
        var id = new NotifyIdentifier { Size = (uint)Marshal.SizeOf<NotifyIdentifier>(), Window = window, Id = 1 };
        return Shell_NotifyIconGetRect(ref id, out rect);
    }
    private static void AssertOwner(IntPtr hwnd, int expectedPid) {
        uint owner; GetWindowThreadProcessId(hwnd, out owner);
        if (owner != expectedPid) throw new Exception("Refusing window mutation outside the test-owned process");
    }
    public static IntPtr SendOwn(IntPtr hwnd, int expectedPid, uint message, UIntPtr wp, IntPtr lp) {
        AssertOwner(hwnd, expectedPid); UIntPtr result;
        return Send(hwnd, message, wp, lp, 2, 2000, out result);
    }
    public static bool PostOwn(IntPtr hwnd, int expectedPid, uint message, UIntPtr wp, IntPtr lp) {
        AssertOwner(hwnd, expectedPid);
        return PostMessage(hwnd, message, wp, lp);
    }
    public static IntPtr FindOwnWindow(int target) {
        return FindOwnClass(target, "TrafficMonitorRs.Desktop.v1");
    }
    public static IntPtr FindOwnClass(int target, string className) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, parameter) => {
            uint pid; GetWindowThreadProcessId(hwnd, out pid);
            if (pid != target) return true;
            var name = new StringBuilder(256); GetClassName(hwnd, name, name.Capacity);
            if (name.ToString() != className) return true;
            found = hwnd; return false;
        }, IntPtr.Zero);
        return found;
    }
    public static string Text(IntPtr hwnd) {
        var text = new StringBuilder(4096); UIntPtr result;
        if (ReadText(hwnd, 13, (UIntPtr)text.Capacity, text, 2, 2000, out result) == IntPtr.Zero)
            throw new Exception("Window did not respond to WM_GETTEXT");
        return text.ToString();
    }
    public static bool IsElevated(IntPtr process) {
        IntPtr token;
        if (!OpenProcessToken(process, 8, out token)) throw new Exception("Cannot inspect process token");
        try {
            int value, size;
            if (!GetTokenInformation(token, 20, out value, 4, out size)) throw new Exception("Cannot read token elevation");
            return value != 0;
        } finally { CloseHandle(token); }
    }
}
'@

# This is the application under visible UI verification, rather than a background helper.
$appProcess = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -PassThru -WindowStyle Normal
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    $appWindow = [IntPtr]::Zero
    while ([DateTime]::UtcNow -lt $deadline -and -not $appProcess.HasExited) {
        $appWindow = [DesktopSmokeNative]::FindOwnWindow($appProcess.Id)
        if ($appWindow -ne [IntPtr]::Zero -and [DesktopSmokeNative]::IsWindowVisible($appWindow)) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($appWindow -eq [IntPtr]::Zero) { throw 'Rust desktop window did not appear' }
    if (-not [DesktopSmokeNative]::IsWindowVisible($appWindow)) { throw 'Desktop window is not visible' }
    if ([DesktopSmokeNative]::IsElevated($appProcess.Handle)) { throw 'Smoke requires an ordinary-permission process' }
    $memoryLabel = [DesktopSmokeNative]::GetDlgItem($appWindow, 1001)
    $sampleDeadline = [DateTime]::UtcNow.AddSeconds(5)
    do {
        $memoryBefore = [DesktopSmokeNative]::Text($memoryLabel)
        if ($memoryBefore -match 'MiB.*%') { break }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $sampleDeadline)
    if ($memoryBefore -notmatch 'MiB.*%') { throw "Memory label lacks a real reading: $memoryBefore" }
    [DesktopSmokeNative]::HoldMemory()
    Start-Sleep -Milliseconds 2200
    $memoryAfter = [DesktopSmokeNative]::Text($memoryLabel)
    if ($memoryAfter -eq $memoryBefore) { throw 'Memory display did not change after touching 512 MiB' }
    [DesktopSmokeNative]::ReleaseMemory()
    $trayRect = New-Object DesktopSmokeNative+Rect
    if ([DesktopSmokeNative]::TrayRect($appWindow, [ref]$trayRect) -ne 0) { throw 'Shell notification icon is not registered' }
    if ([DesktopSmokeNative]::SendOwn($appWindow, $appProcess.Id, 16, [UIntPtr]::Zero, [IntPtr]::Zero) -eq [IntPtr]::Zero) { throw 'Window close did not respond' }
    if ([DesktopSmokeNative]::IsWindowVisible($appWindow) -or $appProcess.HasExited) { throw 'Window close should hide while tray remains alive' }
    # This dispatches the actual version-4 Shell activation callback, not a physical click.
    $packedActivation = [IntPtr]((1 -shl 16) -bor 1024)
    if ([DesktopSmokeNative]::SendOwn($appWindow, $appProcess.Id, 32769, [UIntPtr]::Zero, $packedActivation) -eq [IntPtr]::Zero) { throw 'Tray activation did not respond' }
    if (-not [DesktopSmokeNative]::IsWindowVisible($appWindow)) { throw 'Tray activation did not restore window' }
    $details = [DesktopSmokeNative]::Text([DesktopSmokeNative]::GetDlgItem($appWindow, 1002))
    $logLine = ($details -split "`r?`n" | Where-Object { $_ -like '本次日志：*' })
    if (-not $logLine) { throw 'Current-run log is not locatable from the desktop' }
    $logPath = $logLine.Substring('本次日志：'.Length)
    # Open the real tray popup, then dispatch its ordinary Exit command to the owning application.
    # This verifies the menu and command handler; it does not claim a physical menu click.
    $packedContextMenu = [IntPtr]((1 -shl 16) -bor 123)
    if (-not [DesktopSmokeNative]::PostOwn($appWindow, $appProcess.Id, 32769, [UIntPtr]::Zero, $packedContextMenu)) { throw 'Cannot invoke tray context menu' }
    $menuDeadline = [DateTime]::UtcNow.AddSeconds(3)
    $popupWindow = [IntPtr]::Zero
    while ([DateTime]::UtcNow -lt $menuDeadline) {
        $popupWindow = [DesktopSmokeNative]::FindOwnClass($appProcess.Id, '#32768')
        if ($popupWindow -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 50
    }
    if ($popupWindow -eq [IntPtr]::Zero) { throw 'Native tray context menu did not appear' }
    $null = [DesktopSmokeNative]::SendOwn($appWindow, $appProcess.Id, 273, [UIntPtr]40002, [IntPtr]::Zero)
    if (-not $appProcess.WaitForExit(5000)) { throw 'Tray Exit command left the desktop process alive' }
    if ($appProcess.ExitCode -ne 0) { throw "Desktop failed with exit code $($appProcess.ExitCode)" }
    if ([DesktopSmokeNative]::TrayRect($appWindow, [ref]$trayRect) -eq 0) { throw 'Notification icon was not removed on exit' }
    $logLines = Get-Content -LiteralPath $logPath -Encoding UTF8
    if ($logLines[0] -notmatch 'event=start' -or $logLines[-1] -notmatch 'event=normal_exit') { throw 'Startup and normal exit records missing' }
    $startRun = [regex]::Match($logLines[0], 'run_id=(\S+)').Groups[1].Value
    $exitRun = [regex]::Match($logLines[-1], 'run_id=(\S+)').Groups[1].Value
    if (-not $startRun -or $startRun -ne $exitRun) { throw 'Run IDs do not correlate startup and exit' }
    $expectedData = Join-Path $env:LOCALAPPDATA 'TrafficMonitor-rs'
    if (-not $logPath.StartsWith((Join-Path $expectedData 'logs'), [StringComparison]::OrdinalIgnoreCase)) { throw 'Log escaped independent user data directory' }
    [ordered]@{
        binary_sha256 = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash
        platform = [Environment]::OSVersion.Version.ToString()
        process_id = $appProcess.Id
        elevated = $false
        exit_code = $appProcess.ExitCode
        memory_before = $memoryBefore
        memory_after_touching_512_mib = $memoryAfter
        shell_icon_registered = $true
        close_hides_to_tray = $true
        tray_activation_restores = $true
        tray_exit_command_terminates = $true
        native_tray_menu_shown = $true
        shell_icon_removed = $true
        run_id = $startRun
        log_path = $logPath
        log_records = $logLines
        physical_tray_click_tested = $false
        observed_utc = [DateTime]::UtcNow.ToString('o')
    } | ConvertTo-Json | Set-Content -LiteralPath $Report -Encoding UTF8
} finally {
    [DesktopSmokeNative]::ReleaseMemory()
    if (-not $appProcess.HasExited) {
        $cleanupWindow = [DesktopSmokeNative]::FindOwnWindow($appProcess.Id)
        if ($cleanupWindow -ne [IntPtr]::Zero) {
            $null = [DesktopSmokeNative]::SendOwn($cleanupWindow, $appProcess.Id, 273, [UIntPtr]40002, [IntPtr]::Zero)
            $null = $appProcess.WaitForExit(3000)
        }
        if (-not $appProcess.HasExited) { Stop-Process -Id $appProcess.Id }
    }
    $appProcess.Dispose()
}
