param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$Report = "$PSScriptRoot/../target/updates-smoke.json"
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

Add-Type -TypeDefinition @'
using System;
using System.Net;
using System.Net.Sockets;
using System.IO;
using System.Text;
using System.Threading;
using System.Runtime.InteropServices;
public sealed class ReleaseFixture : IDisposable {
    private TcpListener listener = new TcpListener(IPAddress.Loopback, 0);
    private Thread worker;
    public string Body = "{\"project\":\"TrafficMonitor-rs\",\"version\":\"0.10.0\"}";
    public int Requests;
    public int Delay;
    public string Url;
    public ReleaseFixture() {
        listener.Start(); Url = "http://127.0.0.1:" + ((IPEndPoint)listener.LocalEndpoint).Port + "/release";
        worker = new Thread(() => {
            try {
                while (true) {
                    using (var client = listener.AcceptTcpClient()) {
                        Interlocked.Increment(ref Requests);
                        using (var stream = client.GetStream()) {
                            var request = new byte[4096]; stream.Read(request, 0, request.Length);
                            Thread.Sleep(Delay);
                            var body = Encoding.UTF8.GetBytes(Body);
                            var header = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: " + body.Length + "\r\n\r\n");
                            stream.Write(header, 0, header.Length); stream.Write(body, 0, body.Length);
                        }
                    }
                }
            } catch (SocketException) { } catch (IOException) { }
        });
        worker.IsBackground = true; worker.Start();
    }
    public void Dispose() { listener.Stop(); }
}
public static class UpdateSmokeNative {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr dc, uint flags);
    public delegate bool EnumWindowProc(IntPtr hwnd, IntPtr parameter);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowProc callback, IntPtr parameter);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] private static extern IntPtr Send(IntPtr hwnd, uint message, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW")] private static extern IntPtr Read(IntPtr hwnd, uint message, UIntPtr wp, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    public static IntPtr Find(int target, string className) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, p) => {
            uint pid; GetWindowThreadProcessId(hwnd, out pid);
            if (pid != target) return true;
            var name = new StringBuilder(256); GetClassName(hwnd, name, name.Capacity);
            if (name.ToString() != className) return true;
            found = hwnd; return false;
        }, IntPtr.Zero);
        return found;
    }
    private static void AssertOwner(IntPtr hwnd, int target) {
        uint pid; GetWindowThreadProcessId(hwnd, out pid);
        if (pid != target) throw new Exception("Refusing mutation outside test-owned process");
    }
    public static void SendOwn(IntPtr hwnd, int target, uint message, uint value) {
        AssertOwner(hwnd, target); UIntPtr result;
        if (Send(hwnd, message, (UIntPtr)value, IntPtr.Zero, 2, 1500, out result) == IntPtr.Zero)
            throw new Exception("Window message timed out");
    }
    public static void SetText(IntPtr hwnd, int target, string text) {
        AssertOwner(hwnd, target); var memory = Marshal.StringToHGlobalUni(text);
        try { UIntPtr result; if (Send(hwnd, 12, UIntPtr.Zero, memory, 2, 1500, out result) == IntPtr.Zero) throw new Exception("Set text timed out"); }
        finally { Marshal.FreeHGlobal(memory); }
    }
    public static string Text(IntPtr hwnd) {
        var text = new StringBuilder(16384); UIntPtr result;
        if (Read(hwnd, 13, (UIntPtr)text.Capacity, text, 2, 1500, out result) == IntPtr.Zero)
            throw new Exception("Read text timed out");
        return text.ToString();
    }
}
'@

$settingsPath = Join-Path $env:LOCALAPPDATA 'TrafficMonitor-rs/updates.json'
$savedSettings = if (Test-Path -LiteralPath $settingsPath) { [IO.File]::ReadAllBytes($settingsPath) } else { $null }
$appProcess = $null
$fixture = [ReleaseFixture]::new()
$results = [ordered]@{}
$results.run_logs = @()
$results.update_events = @()

function Start-TestApp {
    $script:appProcess = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -PassThru -WindowStyle Hidden
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $script:mainWindow = [UpdateSmokeNative]::Find($appProcess.Id, 'TrafficMonitorRs.Desktop.v1')
        $script:helpWindow = [UpdateSmokeNative]::Find($appProcess.Id, 'TrafficMonitorRs.Help.v1')
        if ($mainWindow -ne [IntPtr]::Zero -and $helpWindow -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline -and -not $appProcess.HasExited)
    if ($helpWindow -eq [IntPtr]::Zero) { throw 'Help window was not created' }
    [UpdateSmokeNative]::SendOwn($mainWindow, $appProcess.Id, 273, 40100)
    if (-not [UpdateSmokeNative]::IsWindowVisible($helpWindow)) { throw 'Help command did not show modeless native window' }
    $script:statusControl = [UpdateSmokeNative]::GetDlgItem($helpWindow, 1102)
    $details = [UpdateSmokeNative]::Text([UpdateSmokeNative]::GetDlgItem($mainWindow, 1002))
    $logLine = ($details -split "`r?`n" | Where-Object { $_ -like '本次日志：*' })
    if (-not $logLine) { throw 'Current run log is not visible' }
    $script:currentLog = $logLine.Substring('本次日志：'.Length)
}

function Stop-TestApp {
    [UpdateSmokeNative]::SendOwn($mainWindow, $appProcess.Id, 273, 40002)
    if (-not $appProcess.WaitForExit(2000)) { throw 'Exit waited on release network request' }
    if ($appProcess.ExitCode -ne 0) { throw "Application failed with $($appProcess.ExitCode)" }
    $lines = Get-Content -LiteralPath $currentLog -Encoding UTF8
    if (-not ($lines -match 'operation=normal_exit')) { throw 'Normal exit diagnostic missing' }
    $build = [regex]::Match($lines[0], 'build=(\S+)').Groups[1].Value
    if (-not $build -or -not $results.build_display.Contains($build)) { throw 'Help build identifier does not match this run log' }
    $results.run_logs += $currentLog
    $events = @($lines | Where-Object { $_ -match 'module=updates ' })
    foreach ($event in $events) {
        if (-not $event.Contains("build=$build ")) { throw 'Update event lost build correlation' }
    }
    $results.update_events += $events
    $appProcess.Dispose()
    $script:appProcess = $null
}

function Wait-Status([string]$Expected) {
    $deadline = [DateTime]::UtcNow.AddSeconds(14)
    do {
        $text = [UpdateSmokeNative]::Text($statusControl)
        if ($text -like "*$Expected*") { return $text }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "Expected status '$Expected', got '$text'"
}

try {
    $null = New-Item -ItemType Directory -Path (Split-Path -Parent $settingsPath) -Force
    '{"check_at_startup":true,"source":""}' | Set-Content -LiteralPath $settingsPath -Encoding UTF8
    Start-TestApp
    $results.source_unconfigured = Wait-Status '来源尚未配置'
    $bounds = [UpdateSmokeNative+Rect]::new()
    $null = [UpdateSmokeNative]::GetWindowRect($helpWindow, [ref]$bounds)
    $bitmap = [Drawing.Bitmap]::new($bounds.Right - $bounds.Left, $bounds.Bottom - $bounds.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $dc = $graphics.GetHdc()
    try {
        if (-not [UpdateSmokeNative]::PrintWindow($helpWindow, $dc, 2)) { throw 'Help screenshot failed' }
    } finally { $graphics.ReleaseHdc($dc); $graphics.Dispose() }
    $screenshot = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Report), '.png')
    try { $bitmap.Save($screenshot, [Drawing.Imaging.ImageFormat]::Png) } finally { $bitmap.Dispose() }
    $results.screenshot = $screenshot
    $results.build_display = [UpdateSmokeNative]::Text([UpdateSmokeNative]::GetDlgItem($helpWindow, 1110))
    $results.help = [UpdateSmokeNative]::Text([UpdateSmokeNative]::GetDlgItem($helpWindow, 1103))
    if ($results.help -notlike '*TrafficMonitor Rust 使用帮助*') { throw 'Bundled help not displayed' }
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40102)
    $results.project = [UpdateSmokeNative]::Text([UpdateSmokeNative]::GetDlgItem($helpWindow, 1103))
    if ($results.project -notlike '*docs/project.txt*') { throw 'Bundled project entry not displayed' }
    [UpdateSmokeNative]::SetText([UpdateSmokeNative]::GetDlgItem($helpWindow, 1100), $appProcess.Id, $fixture.Url)
    [UpdateSmokeNative]::SendOwn([UpdateSmokeNative]::GetDlgItem($helpWindow, 1101), $appProcess.Id, 241, 0)
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40103)
    $null = Wait-Status '设置已保存'
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40104)
    $results.new_version = Wait-Status '有新版本：0.10.0'
    $fixture.Body = '{"project":"TrafficMonitor-rs","version":"0.1.0"}'
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40104)
    $results.latest = Wait-Status '当前已是最新'
    $fixture.Body = '{"project":"TrafficMonitor-rs","version":null}'
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40104)
    $results.no_release = Wait-Status '来源没有可用发布版本'
    $requestCount = $fixture.Requests
    Stop-TestApp
    Start-TestApp
    $results.disabled = Wait-Status '启动检查已关闭'
    Start-Sleep -Milliseconds 1500
    if ($fixture.Requests -ne $requestCount) { throw 'Disabled startup setting still sent a request' }
    if ([UpdateSmokeNative]::Text([UpdateSmokeNative]::GetDlgItem($helpWindow, 1100)) -ne $fixture.Url) { throw 'Source setting was not restored' }
    $results.saved_source_restored = $true
    $fixture.Body = '{"project":"TrafficMonitor-rs","version":"0.1.0"}'
    [UpdateSmokeNative]::SendOwn([UpdateSmokeNative]::GetDlgItem($helpWindow, 1101), $appProcess.Id, 241, 1)
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40103)
    Stop-TestApp
    Start-TestApp
    $results.enabled_startup_check = Wait-Status '当前已是最新'
    if ($fixture.Requests -ne ($requestCount + 1)) { throw 'Enabled startup did not check the saved source exactly once' }
    $fixture.Dispose()
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40104)
    $results.network_failure = Wait-Status '无法检查'
    $fixture = [ReleaseFixture]::new()
    $fixture.Delay = 8000
    [UpdateSmokeNative]::SetText([UpdateSmokeNative]::GetDlgItem($helpWindow, 1100), $appProcess.Id, $fixture.Url)
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40103)
    [UpdateSmokeNative]::SendOwn($helpWindow, $appProcess.Id, 273, 40104)
    $null = Wait-Status '正在检查'
    Start-Sleep -Milliseconds 1200
    $results.monitor_during_check = [UpdateSmokeNative]::Text([UpdateSmokeNative]::GetDlgItem($mainWindow, 1001))
    if ($fixture.Requests -eq 0) { throw 'Slow fixture never received request' }
    $exitTimer = [Diagnostics.Stopwatch]::StartNew()
    Stop-TestApp
    $results.exit_during_check_ms = $exitTimer.ElapsedMilliseconds
    foreach ($outcome in @('source_unconfigured', 'latest', 'new_version', 'unavailable')) {
        if (-not ($results.update_events -match "result=$outcome ")) { throw "Update diagnostic missing: $outcome" }
    }
    $results.binary_sha256 = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash
    $results.observed_utc = [DateTime]::UtcNow.ToString('o')
    $results.physical_clicks_tested = $false
    $results.production_release_feed_tested = $false
    $results | ConvertTo-Json | Set-Content -LiteralPath $Report -Encoding UTF8
    Write-Output "Native help/update smoke passed; report: $Report"
} finally {
    $fixture.Dispose()
    if ($null -ne $appProcess -and -not $appProcess.HasExited) {
        try { Stop-TestApp } catch { Stop-Process -Id $appProcess.Id }
    }
    if ($null -ne $savedSettings) { [IO.File]::WriteAllBytes($settingsPath, $savedSettings) }
    elseif (Test-Path -LiteralPath $settingsPath) { Remove-Item -LiteralPath $settingsPath }
}
