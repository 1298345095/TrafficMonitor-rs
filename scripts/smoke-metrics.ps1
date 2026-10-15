param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$Report = "$PSScriptRoot/../target/metrics-smoke.json",
    [string]$Screenshot = "$PSScriptRoot/../target/metrics-desktop.png"
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class MetricsSmoke {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    public delegate bool EnumProc(IntPtr window, IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr value);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr window, uint msg, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW")] static extern IntPtr Read(IntPtr window, uint msg, UIntPtr wp, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr token, int kind, out int value, int size, out int returned);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    public static bool Elevated(IntPtr process) {
        IntPtr token; if (!OpenProcessToken(process, 8, out token)) throw new Exception("Token unavailable");
        try { int value, size; if (!GetTokenInformation(token, 20, out value, 4, out size)) throw new Exception("Elevation unavailable"); return value != 0; } finally { CloseHandle(token); }
    }
    public static IntPtr Window(int process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, _) => { uint pid; GetWindowThreadProcessId(window, out pid); if (pid != process) return true; var name = new StringBuilder(256); GetClassName(window, name, 256); if (name.ToString() == "TrafficMonitorRs.Desktop.v1") { found = window; return false; } return true; }, IntPtr.Zero);
        return found;
    }
    public static ulong SendOwn(IntPtr window, int expected, uint msg, ulong wp, IntPtr lp) {
        uint pid; GetWindowThreadProcessId(window, out pid); if (pid != expected) throw new Exception("Refusing unrelated window");
        UIntPtr result; if (Send(window, msg, (UIntPtr)wp, lp, 2, 2000, out result) == IntPtr.Zero) throw new Exception("UI did not respond"); return result.ToUInt64();
    }
    public static void PrintOwn(IntPtr window, int expected, IntPtr dc) {
        uint pid; GetWindowThreadProcessId(window, out pid); if (pid != expected) throw new Exception("Refusing unrelated window capture");
        if (!PrintWindow(window, dc, 0)) throw new Exception("Window capture failed");
    }
    public static void ShowOwn(IntPtr window, int expected) { uint pid; GetWindowThreadProcessId(window, out pid); if (pid != expected) throw new Exception("Refusing unrelated window"); ShowWindow(window, 9); }
    public static string Text(IntPtr window) {
        var text = new StringBuilder(4096); UIntPtr result; if (Read(window, 13, (UIntPtr)4096, text, 2, 2000, out result) == IntPtr.Zero) throw new Exception("UI text timeout"); return text.ToString();
    }
    public static string ComboText(IntPtr window, int index) {
        var text = new StringBuilder(4096); UIntPtr result; if (Read(window, 328, (UIntPtr)index, text, 2, 2000, out result) == IntPtr.Zero) throw new Exception("Combo text timeout"); return text.ToString();
    }
}
'@
$process = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -WindowStyle Hidden -PassThru
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    $window = [IntPtr]::Zero
    do {
        $window = [MetricsSmoke]::Window($process.Id)
        if ($window -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($window -eq [IntPtr]::Zero) { throw 'Desktop window absent' }
    if ([MetricsSmoke]::Elevated($process.Handle)) { throw 'Expected ordinary permissions' }
    function Read-Control([int]$id) { [MetricsSmoke]::Text([MetricsSmoke]::GetDlgItem($window, $id)) }
    $observations = [System.Collections.Generic.List[object]]::new()
    function Observe([string]$phase) {
        $observations.Add([ordered]@{phase=$phase; memory=(Read-Control 1001); network=(Read-Control 1201); cpu=(Read-Control 1202); selection=(Read-Control 1203); interval=(Read-Control 1204)})
    }
    Start-Sleep -Milliseconds 1600
    $details = Read-Control 1002
    $logLine = $details -split "`r?`n" | Where-Object { $_ -like '本次日志：*' }
    if (-not $logLine) { throw 'Current run log is not visible' }
    $logPath = $logLine.Substring('本次日志：'.Length)
    Observe 'automatic'
    if ((Read-Control 1201) -notmatch 'KiB/s' -or (Read-Control 1202) -notmatch '%') { throw 'Real rate/CPU reading missing' }
    $combo = [MetricsSmoke]::GetDlgItem($window, 1200)
    $count = [MetricsSmoke]::SendOwn($combo, $process.Id, 326, 0, [IntPtr]::Zero)
    if ($count -lt 3) { throw 'Automatic/all/specific entries missing' }
    $loopbackChoice = -1
    $disconnectedChoice = -1
    for ($index = 2; $index -lt $count; $index++) {
        $name = [MetricsSmoke]::ComboText($combo, $index)
        if ($name -match 'Loopback') { $loopbackChoice = $index }
        if ($name -match '未连接') { $disconnectedChoice = $index }
    }
    if ($loopbackChoice -lt 2 -or $disconnectedChoice -lt 2) { throw 'This smoke needs a loopback and a disconnected interface already present; it never modifies adapters' }
    foreach ($choice in @(1, $disconnectedChoice, $loopbackChoice, 0)) {
        $null = [MetricsSmoke]::SendOwn($combo, $process.Id, 334, $choice, [IntPtr]::Zero)
        $null = [MetricsSmoke]::SendOwn($window, $process.Id, 273, (1200 -bor (1 -shl 16)), $combo)
        Start-Sleep -Milliseconds 400
        Observe "selection-$choice-baseline"
        Start-Sleep -Milliseconds 1000
        Observe "selection-$choice-settled"
        if ($choice -eq $disconnectedChoice -and (Read-Control 1201) -notmatch '不可用') { throw 'Disconnected interface must be unavailable' }
        if ($choice -eq $loopbackChoice -and (Read-Control 1201) -notmatch '0.0 KiB/s') { throw 'Idle loopback should have a real zero reading on this system' }
    }
    # Dispatch a resume notification to our own window only; does not suspend Windows.
    $null = [MetricsSmoke]::SendOwn($window, $process.Id, 536, 18, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 400
    Observe 'own-window-resume-notification-baseline'
    if ((Read-Control 1201) -notmatch '采样中') { throw 'Resume did not reset the network baseline' }
    Start-Sleep -Milliseconds 1100
    Observe 'own-window-resume-notification-recovered'
    if ((Read-Control 1201) -notmatch 'KiB/s') { throw 'Rate did not recover after baseline' }
    Add-Type -AssemblyName System.Drawing.Common
    [MetricsSmoke]::ShowOwn($window, $process.Id)
    Start-Sleep -Milliseconds 250
    $bounds = New-Object MetricsSmoke+Rect
    if (-not [MetricsSmoke]::GetWindowRect($window, [ref]$bounds)) { throw 'Window bounds unavailable' }
    $bitmap = [System.Drawing.Bitmap]::new($bounds.Right - $bounds.Left, $bounds.Bottom - $bounds.Top)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $dc = $graphics.GetHdc()
    try { [MetricsSmoke]::PrintOwn($window, $process.Id, $dc) } finally { $graphics.ReleaseHdc($dc); $graphics.Dispose() }
    try { $bitmap.Save([IO.Path]::GetFullPath($Screenshot), [System.Drawing.Imaging.ImageFormat]::Png) } finally { $bitmap.Dispose() }
    $null = [MetricsSmoke]::SendOwn($window, $process.Id, 273, 40002, [IntPtr]::Zero)
    if (-not $process.WaitForExit(5000) -or $process.ExitCode -ne 0) { throw 'Normal exit failed' }
    $metricEvents = @(Get-Content -LiteralPath $logPath -Encoding UTF8 | Where-Object { $_ -match 'module=base_monitor' })
    foreach ($expected in @('operation=network_selection', 'operation=network_sample event=network_sample result=unavailable', 'operation=network_sample event=network_sample result=available', 'operation=cpu_sample', 'operation=power_rebaseline')) {
        if (-not ($metricEvents -match [regex]::Escape($expected))) { throw "Missing metric diagnostic: $expected" }
    }
    if (@($metricEvents -match 'operation=network_sample').Count -gt 20) { throw 'Default logging is recording samples instead of transitions' }
    [ordered]@{binary_sha256=(Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash; elevated=$false; process_id=$process.Id; observations=$observations; native_combo_command_dispatch=$true; actual_system_suspend=$false; physical_adapter_changes=$false; metric_events=$metricEvents; observed_utc=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $Report -Encoding UTF8
} finally {
    if (-not $process.HasExited) {
        $window = [MetricsSmoke]::Window($process.Id)
        if ($window -ne [IntPtr]::Zero) { $null = [MetricsSmoke]::SendOwn($window, $process.Id, 273, 40002, [IntPtr]::Zero); $null = $process.WaitForExit(3000) }
        if (-not $process.HasExited) { Stop-Process -Id $process.Id }
    }
    $process.Dispose()
}
