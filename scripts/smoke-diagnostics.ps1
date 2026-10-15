param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$Report = "$PSScriptRoot/../target/diagnostics-smoke.json"
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class DiagnosticsSmoke {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int command);
    public static void ShowOwn(IntPtr window, int process) {
        uint owner; GetWindowThreadProcessId(window, out owner);
        if (owner != process) throw new Exception("Refusing to show another process window");
        ShowWindow(window, 5);
    }
    public delegate bool Callback(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr hwnd, uint msg, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW", CharSet=CharSet.Unicode)] static extern IntPtr Read(IntPtr hwnd, uint msg, UIntPtr wp, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    public static IntPtr Window(int process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, unused) => {
            uint owner; GetWindowThreadProcessId(window, out owner);
            if (owner != process) return true;
            var name = new StringBuilder(256); GetClassName(window, name, name.Capacity);
            if (name.ToString() != "TrafficMonitorRs.Desktop.v1") return true;
            found = window; return false;
        }, IntPtr.Zero);
        return found;
    }
    public static ulong Command(IntPtr window, int process, uint message, ulong wp) {
        uint owner; GetWindowThreadProcessId(window, out owner);
        if (owner != process) throw new Exception("Refusing to send to another process");
        UIntPtr result;
        if (Send(window, message, (UIntPtr)wp, IntPtr.Zero, 2, 2000, out result) == IntPtr.Zero) throw new Exception("UI did not respond");
        return result.ToUInt64();
    }
    public static string Text(IntPtr window) {
        var text = new StringBuilder(8192); UIntPtr result;
        if (Read(window, 13, (UIntPtr)text.Capacity, text, 2, 2000, out result) == IntPtr.Zero) throw new Exception("UI text unavailable");
        return text.ToString();
    }
}
'@

$appProcess = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -PassThru -WindowStyle Hidden
$originalDebug = $null
$checkbox = [IntPtr]::Zero
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $window = [DiagnosticsSmoke]::Window($appProcess.Id)
        if ($window -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline -and -not $appProcess.HasExited)
    if ($window -eq [IntPtr]::Zero) { throw 'Desktop did not start' }
    $checkbox = [DiagnosticsSmoke]::GetDlgItem($window, 1003)
    if ($checkbox -eq [IntPtr]::Zero) { throw 'Native detailed-debug checkbox is missing' }
    $originalDebug = [DiagnosticsSmoke]::Command($checkbox, $appProcess.Id, 240, 0)
    # BM_CLICK executes the native checkbox notification and the application's actual save handler.
    $null = [DiagnosticsSmoke]::Command($checkbox, $appProcess.Id, 245, 0)
    $changedDebug = [DiagnosticsSmoke]::Command($checkbox, $appProcess.Id, 240, 0)
    if ($changedDebug -eq $originalDebug) { throw 'Debug checkbox did not change' }
    $details = [DiagnosticsSmoke]::Text([DiagnosticsSmoke]::GetDlgItem($window, 1002))
    if ($details -notmatch '诊断设置' -or $details -notmatch '1 MiB.*8') { throw 'Settings lack diagnostics location/retention explanation' }
    $logLine = $details -split "`r?`n" | Where-Object { $_ -like '本次日志：*' }
    $logPath = $logLine.Substring('本次日志：'.Length)
    if (-not (Test-Path -LiteralPath $logPath)) { throw 'Current log path is not usable' }
    $openButton = [DiagnosticsSmoke]::GetDlgItem($window, 1004)
    if ($openButton -eq [IntPtr]::Zero) { throw 'Open-log-directory button missing' }
    Add-Type -AssemblyName System.Drawing
    [DiagnosticsSmoke]::ShowOwn($window, $appProcess.Id)
    Start-Sleep -Milliseconds 250
    $bounds = New-Object DiagnosticsSmoke+Rect
    if (-not [DiagnosticsSmoke]::GetWindowRect($window, [ref]$bounds)) { throw 'Cannot get own window bounds' }
    $bitmap = [System.Drawing.Bitmap]::new($bounds.Right - $bounds.Left, $bounds.Bottom - $bounds.Top)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $dc = $graphics.GetHdc()
    try { if (-not [DiagnosticsSmoke]::PrintWindow($window, $dc, 0)) { throw 'Cannot render own window' } }
    finally { $graphics.ReleaseHdc($dc); $graphics.Dispose() }
    try { $bitmap.Save("$Report.png", [System.Drawing.Imaging.ImageFormat]::Png) }
    finally { $bitmap.Dispose() }
    $null = [DiagnosticsSmoke]::Command($openButton, $appProcess.Id, 245, 0)
    $null = [DiagnosticsSmoke]::Command($checkbox, $appProcess.Id, 245, 0)
    if ([DiagnosticsSmoke]::Command($checkbox, $appProcess.Id, 240, 0) -ne $originalDebug) { throw 'Original debug choice not restored' }
    $originalDebug = $null
    $null = [DiagnosticsSmoke]::Command($window, $appProcess.Id, 273, 40002)
    if (-not $appProcess.WaitForExit(5000) -or $appProcess.ExitCode -ne 0) { throw 'Explicit Exit did not finish successfully' }
    $logText = Get-Content -LiteralPath $logPath -Raw -Encoding UTF8
    foreach ($expected in @('event=start', 'module=configuration operation=save', 'operation=open_log_directory event=open_log_directory result=ok', 'event=normal_exit', ' build=', ' tid=')) {
        if (-not $logText.Contains($expected)) { throw "Missing diagnostic: $expected" }
    }
    [ordered]@{ binary_sha256=(Get-FileHash -LiteralPath $Executable).Hash; pid=$appProcess.Id; log_path=$logPath; original_debug=$changedDebug -eq 0; native_checkbox_clicked=$true; choice_restored=$true; open_logs_succeeded=$true; exit_code=$appProcess.ExitCode; records=$logText; observed_utc=[DateTime]::UtcNow.ToString('o') } | ConvertTo-Json | Set-Content -LiteralPath $Report -Encoding UTF8
} finally {
    if (-not $appProcess.HasExited) {
        if ($null -ne $originalDebug -and $checkbox -ne [IntPtr]::Zero -and [DiagnosticsSmoke]::Command($checkbox, $appProcess.Id, 240, 0) -ne $originalDebug) { $null = [DiagnosticsSmoke]::Command($checkbox, $appProcess.Id, 245, 0) }
        $window = [DiagnosticsSmoke]::Window($appProcess.Id)
        if ($window -ne [IntPtr]::Zero) { $null = [DiagnosticsSmoke]::Command($window, $appProcess.Id, 273, 40002) }
        if (-not $appProcess.WaitForExit(3000)) { Stop-Process -Id $appProcess.Id }
    }
    $appProcess.Dispose()
}
