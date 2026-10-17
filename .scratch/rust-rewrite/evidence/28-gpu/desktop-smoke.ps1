param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$OutputDirectory = "$PSScriptRoot/../target/settings-smoke",
    [switch]$VerifyHistory
)
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Path $OutputDirectory -Force
$output = (Resolve-Path -LiteralPath $OutputDirectory).Path
$config = Join-Path $env:LOCALAPPDATA 'TrafficMonitor-rs/display-settings.json'
$originalConfigExisted = Test-Path -LiteralPath $config
$previous = $null
if ($originalConfigExisted) { $previous = [IO.File]::ReadAllBytes($config) }
Add-Type -AssemblyName System.Drawing.Common
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class SettingsSmoke {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    public delegate bool EnumProc(IntPtr hwnd, IntPtr value);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr value);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr root, EnumProc callback, IntPtr value);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string name, string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr window, uint msg, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW")] static extern IntPtr Read(IntPtr window, uint msg, UIntPtr wp, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW")] static extern IntPtr Write(IntPtr window, uint msg, UIntPtr wp, string text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr token, int kind, out int value, int size, out int returned);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    public static bool Elevated(IntPtr process) { IntPtr token; if (!OpenProcessToken(process,8,out token)) throw new Exception("Token unavailable"); try { int value,size; if (!GetTokenInformation(token,20,out value,4,out size)) throw new Exception("Elevation unavailable"); return value != 0; } finally { CloseHandle(token); } }
    public static IntPtr Window(int process, bool taskbar) {
        IntPtr found = IntPtr.Zero;
        EnumProc locate = (window, _) => { uint pid; GetWindowThreadProcessId(window,out pid); if (pid != process) return true; var name = new StringBuilder(256); GetClassName(window,name,256); if (name.ToString() == (taskbar ? "TrafficMonitorRs.Taskbar.v1" : "TrafficMonitorRs.Desktop.v1")) { found=window; return false; } return true; };
        if (taskbar) EnumChildWindows(FindWindow("Shell_TrayWnd",null),locate,IntPtr.Zero); else EnumWindows(locate,IntPtr.Zero);
        return found;
    }
    public static IntPtr History(int process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, _) => { uint pid; GetWindowThreadProcessId(window,out pid); if (pid != process) return true; var name = new StringBuilder(256); GetClassName(window,name,256); if (name.ToString() == "TrafficMonitorRs.History.v1") { found=window; return false; } return true; },IntPtr.Zero);
        return found;
    }
    static void Own(IntPtr window, int expected) { uint pid; GetWindowThreadProcessId(window,out pid); if (pid != expected) throw new Exception("Refusing unrelated window"); }
    public static ulong SendOwn(IntPtr window, int expected, uint msg, ulong wp) { Own(window,expected); UIntPtr result; if (Send(window,msg,(UIntPtr)wp,IntPtr.Zero,2,2000,out result)==IntPtr.Zero) throw new Exception("UI timeout"); return result.ToUInt64(); }
    public static void SetText(IntPtr window, int expected, string text) { Own(window,expected); UIntPtr result; if (Write(window,12,UIntPtr.Zero,text,2,2000,out result)==IntPtr.Zero) throw new Exception("UI text timeout"); }
    public static string Text(IntPtr window) { var text = new StringBuilder(8192); UIntPtr result; if (Read(window,13,(UIntPtr)8192,text,2,2000,out result)==IntPtr.Zero) throw new Exception("UI read timeout"); return text.ToString(); }
    public static void ShowOwn(IntPtr window,int expected) { Own(window,expected); ShowWindow(window,9); }
    public static void PrintOwn(IntPtr window,int expected,IntPtr dc) { Own(window,expected); if (!PrintWindow(window,dc,0)) throw new Exception("Capture failed"); }
}
'@
$process = $null
$report = $null
$previousDpi = [SettingsSmoke]::SetThreadDpiAwarenessContext([IntPtr](-4))
$temporary = $null
$observations = [Collections.Generic.List[object]]::new()
$logs = [Collections.Generic.List[string]]::new()
function Start-App {
    $script:process = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -WindowStyle Hidden -PassThru
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do { $script:window = [SettingsSmoke]::Window($process.Id,$false); if ($window -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 100 } while ([DateTime]::UtcNow -lt $deadline)
    if ($window -eq [IntPtr]::Zero) { throw 'Desktop missing' }
    if ([SettingsSmoke]::Elevated($process.Handle)) { throw 'Expected ordinary permissions' }
    Start-Sleep -Milliseconds 500
    $details = Read-Control 1002
    $line = $details -split "`r?`n" | Where-Object { $_ -like '本次日志：*' }
    if (-not $line) { throw 'Log path missing' }
    Write-Output "GPU desktop PID=$($process.Id)"; $logs.Add($line.Substring('本次日志：'.Length))
}
function Read-Control([int]$id) { [SettingsSmoke]::Text([SettingsSmoke]::GetDlgItem($window,$id)) }
function Choose([int]$id,[int]$index) { $null = [SettingsSmoke]::SendOwn([SettingsSmoke]::GetDlgItem($window,$id),$process.Id,334,$index) }
function Interval([string]$value) { [SettingsSmoke]::SetText([SettingsSmoke]::GetDlgItem($window,1506),$process.Id,$value) }
function Apply { $null = [SettingsSmoke]::SendOwn($window,$process.Id,273,40400); Start-Sleep -Milliseconds 350 }
function Observe([string]$phase) {
    $taskbar = [SettingsSmoke]::Window($process.Id,$true)
    if ($taskbar -eq [IntPtr]::Zero) { throw 'Embedded taskbar child missing' }
    $rect = New-Object SettingsSmoke+Rect
    if (-not [SettingsSmoke]::GetWindowRect($taskbar,[ref]$rect)) { throw 'Taskbar geometry missing' }
    $entry = [ordered]@{phase=$phase; taskbar_text=[SettingsSmoke]::Text($taskbar); width=($rect.Right-$rect.Left); status=(Read-Control 1507); interval=(Read-Control 1204); gpu=(Read-Control 2602); selected_gpu=(Read-Control 2601)}
    $observations.Add($entry)
    return $entry
}
function Capture([IntPtr]$target,[string]$name) {
    $captureDpi = [IntPtr]::Zero
    if ($name -notlike 'taskbar*') { $captureDpi = [SettingsSmoke]::SetThreadDpiAwarenessContext([IntPtr](-1)) }
    $rect = New-Object SettingsSmoke+Rect
    if (-not [SettingsSmoke]::GetWindowRect($target,[ref]$rect)) { throw 'Capture geometry missing' }
    $bitmap = [Drawing.Bitmap]::new($rect.Right-$rect.Left,$rect.Bottom-$rect.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        if ($name -like 'taskbar*') { $graphics.CopyFromScreen($rect.Left,$rect.Top,0,0,$bitmap.Size) }
        else {
            $dc = $graphics.GetHdc()
            try { [SettingsSmoke]::PrintOwn($target,$process.Id,$dc) } finally { $graphics.ReleaseHdc($dc) }
        }
    } finally { $graphics.Dispose() }
    try {
        if ($name -like 'taskbar*') {
            $dark = 0
            for ($y = 0; $y -lt $bitmap.Height; $y++) { for ($x = 0; $x -lt $bitmap.Width; $x++) { $pixel = $bitmap.GetPixel($x,$y); if ($pixel.R -lt 128 -and $pixel.G -lt 128 -and $pixel.B -lt 128) { $dark++ } } }
            if ($dark -lt 40) { throw 'Taskbar crop does not contain visible text pixels' }
        }
        $bitmap.Save((Join-Path $output $name),[Drawing.Imaging.ImageFormat]::Png)
    } finally { $bitmap.Dispose() }
    if ($captureDpi -ne [IntPtr]::Zero) { $null = [SettingsSmoke]::SetThreadDpiAwarenessContext($captureDpi) }
}
function Stop-App {
    $null = [SettingsSmoke]::SendOwn($window,$process.Id,273,40002)
    if (-not $process.WaitForExit(5000) -or $process.ExitCode -ne 0) { throw 'Normal exit failed' }
    $process.Dispose(); $script:process = $null
}
try {
    Start-App
    Choose 1500 1; Choose 1501 2; Choose 1502 3; Choose 1503 4; Choose 2400 5; Choose 2600 6
    $inventoryDeadline = [DateTime]::UtcNow.AddSeconds(6)
    do { $gpuCount = [SettingsSmoke]::SendOwn([SettingsSmoke]::GetDlgItem($window,2601),$process.Id,326,0); if($gpuCount -ge 5) { break }; Start-Sleep -Milliseconds 100 } while([DateTime]::UtcNow -lt $inventoryDeadline)
    if($gpuCount -lt 5) { throw 'Native GPU inventory has not populated the selection list' }
    Choose 2601 1
    Interval '750'; Apply
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    do { Start-Sleep -Milliseconds 750; $selected = Observe 'all-six-selected-intel' } while ($selected.taskbar_text -notmatch 'GPU \d+\.\d%' -and [DateTime]::UtcNow -lt $deadline)
    if ($selected.status -notmatch '^已应用并保存' -or $selected.taskbar_text -notmatch 'CPU频率 \d+\.\d{2} GHz' -or $selected.taskbar_text -notmatch 'GPU \d+\.\d%') { throw 'Six-item taskbar selection/format unavailable' }
    [SettingsSmoke]::ShowOwn($window,$process.Id)
    Start-Sleep -Milliseconds 150
    Capture $window '28-settings.png'
    Capture ([SettingsSmoke]::Window($process.Id,$true)) 'taskbar-six-items.png'
    $saved = [IO.File]::ReadAllText($config)
    if ($saved -notmatch 'cpu-frequency' -or $saved -notmatch 'gpu_device' -or $saved -notmatch '8086:a7a0:14731043:00000004') { throw 'GPU stable descriptor not persisted' }
    if ($saved -match 'luid_') { throw 'Transient GPU LUID must not be persisted' }
    Choose 2601 2; Apply; Start-Sleep -Milliseconds 1400
    $unavailable = Observe 'nvidia-counters-unavailable'
    if ($unavailable.taskbar_text -notmatch 'GPU 不可用' -or $unavailable.gpu -notmatch 'NVIDIA' -or $unavailable.taskbar_text -notmatch 'CPU \d+\.\d%') { throw 'Unavailable GPU impaired other monitoring or was shown as zero' }
    Choose 2601 1; Apply; Start-Sleep -Milliseconds 1400
    $reselected = Observe 'intel-reselected'
    if ($reselected.taskbar_text -notmatch 'GPU \d+\.\d%') { throw 'GPU did not recover on available selection' }
    $firstPid = $process.Id
    Stop-App
    Start-App
    Start-Sleep -Milliseconds 1800
    $restored = Observe 'restart-identical-descriptor-requires-reselection'
    if ($restored.taskbar_text -notmatch 'GPU 不可用' -or $restored.status -notmatch '已恢复' -or $restored.gpu -notmatch '多个 GPU') { throw 'Ambiguous identical hardware restored an arbitrary GPU' }
    Choose 2601 1; Apply; Start-Sleep -Milliseconds 1800
    $restoredSelection = Observe 'restart-explicit-intel-selection-recovers'
    if ($restoredSelection.taskbar_text -notmatch 'GPU \d+\.\d%') { throw 'Explicit session selection did not recover GPU' }
    $secondPid = $process.Id
    Stop-App
    $events = @($logs | ForEach-Object { Get-Content -LiteralPath $_ -Encoding UTF8 } | Where-Object { $_ -match 'operation=gpu_sample' })
    if (-not ($events -match 'result=available') -or -not ($events -match 'result=unavailable')) { throw 'GPU availability diagnostic transitions absent' }
    $report = [ordered]@{binary_sha256=(Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash; ordinary_permissions=$true; process_ids=@($firstPid,$secondPid); observations=$observations; settings_json=$saved; gpu_events=$events; log_paths=$logs; observed_utc=[DateTime]::UtcNow.ToString('o')}
} finally {
    if ($process) {
        if (-not $process.HasExited) {
            try { $own = [SettingsSmoke]::Window($process.Id,$false); if ($own -ne [IntPtr]::Zero) { $null = [SettingsSmoke]::SendOwn($own,$process.Id,273,40002); $null = $process.WaitForExit(3000) } } catch {}
            if (-not $process.HasExited) { Stop-Process -Id $process.Id }
        }
        $process.Dispose()
    }
    if ($temporary -and (Test-Path -LiteralPath $temporary)) { Remove-Item -LiteralPath $temporary }
    if ($originalConfigExisted) {
        [IO.File]::WriteAllBytes($config,$previous)
        if ([Convert]::ToBase64String([IO.File]::ReadAllBytes($config)) -ne [Convert]::ToBase64String($previous)) { throw 'Original settings were not restored byte for byte' }
    } else {
        if (Test-Path -LiteralPath $config) { Remove-Item -LiteralPath $config }
        if (Test-Path -LiteralPath $config) { throw 'Own smoke settings were not removed' }
    }
    $null = [SettingsSmoke]::SetThreadDpiAwarenessContext($previousDpi)
}
if ($report) {
    $report.original_config_existed = $originalConfigExisted
    $report.original_config_restored = $true
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $output 'report.json') -Encoding UTF8
}
