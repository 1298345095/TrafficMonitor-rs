param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$Report = "$PSScriptRoot/../target/taskbar-smoke.json",
    [switch]$ExpectOccupied
)
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class TaskbarSmokeNative {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    public delegate bool EnumProc(IntPtr window, IntPtr parameter);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc, IntPtr parameter);
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc proc, IntPtr parameter);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr window, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] public static extern IntPtr GetStyle(IntPtr window, int index);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] private static extern IntPtr Send(IntPtr window, uint message, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW")] private static extern IntPtr ReadText(IntPtr window, uint message, UIntPtr capacity, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll")] private static extern bool PostMessage(IntPtr window, uint message, UIntPtr wp, IntPtr lp);
    [DllImport("advapi32.dll", SetLastError=true)] private static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError=true)] private static extern bool GetTokenInformation(IntPtr token, int cls, out int value, int length, out int returned);
    [DllImport("kernel32.dll")] private static extern bool CloseHandle(IntPtr handle);
    public static uint Pid(IntPtr window) { uint pid; GetWindowThreadProcessId(window, out pid); return pid; }
    public static Rect Bounds(IntPtr window) { Rect rect; if (!GetWindowRect(window, out rect)) throw new Exception("Window rectangle failed"); return rect; }
    public static string Text(IntPtr window) {
        var text = new StringBuilder(4096); UIntPtr result;
        if (ReadText(window, 13, (UIntPtr)text.Capacity, text, 2, 2000, out result) == IntPtr.Zero) throw new Exception("WM_GETTEXT failed");
        return text.ToString();
    }
    public static IntPtr FindOwned(int pid, string cls, IntPtr parent) {
        IntPtr found = IntPtr.Zero;
        EnumProc callback = (window, parameter) => {
            if (Pid(window) != pid) return true;
            var name = new StringBuilder(256); GetClassName(window, name, name.Capacity);
            if (name.ToString() != cls) return true;
            found = window; return false;
        };
        if (parent == IntPtr.Zero) EnumWindows(callback, IntPtr.Zero); else EnumChildWindows(parent, callback, IntPtr.Zero);
        return found;
    }
    public static void SendOwn(IntPtr window, int expectedPid, uint message, UIntPtr wp, IntPtr lp) {
        if (Pid(window) != expectedPid) throw new Exception("Refusing mutation of a different process");
        UIntPtr result;
        if (Send(window, message, wp, lp, 2, 2000, out result) == IntPtr.Zero) throw new Exception("Native message failed or timed out");
    }
    public static void PostOwn(IntPtr window, int expectedPid, uint message, UIntPtr wp, IntPtr lp) {
        if (Pid(window) != expectedPid) throw new Exception("Refusing mutation of a different process");
        if (!PostMessage(window, message, wp, lp)) throw new Exception("PostMessage failed");
    }
    public static bool Elevated(IntPtr process) {
        IntPtr token; if (!OpenProcessToken(process, 8, out token)) throw new Exception("OpenProcessToken failed");
        try { int value, size; if (!GetTokenInformation(token, 20, out value, 4, out size)) throw new Exception("Token elevation failed"); return value != 0; }
        finally { CloseHandle(token); }
    }
}
'@

function Get-Geometry([IntPtr]$Window) {
    $bounds = [TaskbarSmokeNative]::Bounds($Window)
    [ordered]@{ hwnd = $Window.ToInt64(); pid = [TaskbarSmokeNative]::Pid($Window); left = $bounds.Left; top = $bounds.Top; right = $bounds.Right; bottom = $bounds.Bottom; dpi = [TaskbarSmokeNative]::GetDpiForWindow($Window) }
}
function Assert-SameRect($First, $Second) {
    foreach ($key in @('left', 'top', 'right', 'bottom')) { if ($First[$key] -ne $Second[$key]) { throw "Geometry changed at $key" } }
}
function Save-TaskbarScreenshot([IntPtr]$Taskbar, [string]$Path) {
    $bounds = [TaskbarSmokeNative]::Bounds($Taskbar)
    $bitmap = [Drawing.Bitmap]::new($bounds.Right - $bounds.Left, $bounds.Bottom - $bounds.Top)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($bounds.Left, $bounds.Top, 0, 0, $bitmap.Size)
        $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $graphics.Dispose(); $bitmap.Dispose() }
}
function Measure-TextContrast([string]$Path, $View, $Taskbar) {
    $bitmap = [Drawing.Bitmap]::new($Path)
    $darkPixels = 0
    try {
        for ($y = $View.top - $Taskbar.top; $y -lt $View.bottom - $Taskbar.top; $y++) {
            for ($x = $View.left - $Taskbar.left; $x -lt $View.right - $Taskbar.left; $x++) {
                $pixel = $bitmap.GetPixel($x, $y)
                if ($pixel.R -lt 128 -and $pixel.G -lt 128 -and $pixel.B -lt 128) { $darkPixels++ }
            }
        }
    } finally { $bitmap.Dispose() }
    if ($darkPixels -lt 20) { throw 'The captured taskbar view has insufficient visible dark text pixels' }
    return $darkPixels
}

$oldDpi = [TaskbarSmokeNative]::SetThreadDpiAwarenessContext([IntPtr](-4))
$appProcess = $null
try {
    $root = [TaskbarSmokeNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
    $parent = [TaskbarSmokeNative]::FindWindowEx($root, [IntPtr]::Zero, 'ReBarWindow32', [NullString]::Value)
    $buttons = [TaskbarSmokeNative]::FindWindowEx($parent, [IntPtr]::Zero, 'MSTaskSwWClass', [NullString]::Value)
    if ($root -eq [IntPtr]::Zero -or $parent -eq [IntPtr]::Zero -or $buttons -eq [IntPtr]::Zero) { throw 'Current classic taskbar hierarchy not found' }
    $before = Get-Geometry $buttons
    $hostGeometry = Get-Geometry $parent
    $appProcess = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -PassThru -WindowStyle Hidden
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    $controller = [IntPtr]::Zero
    while ([DateTime]::UtcNow -lt $deadline -and -not $appProcess.HasExited) {
        $controller = [TaskbarSmokeNative]::FindOwned($appProcess.Id, 'TrafficMonitorRs.Desktop.v1', [IntPtr]::Zero)
        if ($controller -ne [IntPtr]::Zero) { Start-Sleep -Milliseconds 300; break }
        Start-Sleep -Milliseconds 100
    }
    if ($controller -eq [IntPtr]::Zero) { throw 'Desktop controller missing' }
    if ([TaskbarSmokeNative]::Elevated($appProcess.Handle)) { throw 'Application is elevated' }
    $view = [TaskbarSmokeNative]::FindOwned($appProcess.Id, 'TrafficMonitorRs.Taskbar.v1', $root)
    $details = [TaskbarSmokeNative]::Text([TaskbarSmokeNative]::GetDlgItem($controller, 1002))
    $windowsVersion = Get-ItemProperty 'HKLM:/SOFTWARE/Microsoft/Windows NT/CurrentVersion'
    $shellProcess = Get-Process -Id ([TaskbarSmokeNative]::Pid($root))
    $loadedStartAllBack = $shellProcess.Modules | Where-Object { $_.ModuleName -eq 'StartAllBackX64.dll' } | Select-Object -First 1
    if ($null -eq $loadedStartAllBack) { throw 'StartAllBack is not loaded in the actual taskbar process' }
    $record = [ordered]@{
        observed_utc = [DateTime]::UtcNow.ToString('o'); executable = (Resolve-Path $Executable).Path
        binary_sha256 = (Get-FileHash $Executable -Algorithm SHA256).Hash
        process_id = $appProcess.Id; elevated = $false; platform = [Environment]::OSVersion.Version.ToString()
        windows_build = "$($windowsVersion.CurrentBuildNumber).$($windowsVersion.UBR)"; process_architecture = [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture.ToString()
        startallback = (Get-Item "$env:LOCALAPPDATA/StartAllBack/StartAllBackX64.dll").VersionInfo.FileVersion
        loaded_startallback = $loadedStartAllBack.FileName; loaded_startallback_version = $loadedStartAllBack.FileVersionInfo.FileVersion
        scale_percent = [TaskbarSmokeNative]::GetDpiForWindow($parent) * 100 / 96
        taskbar = Get-Geometry $root; parent = $hostGeometry; task_buttons_before = $before; desktop_details = $details
    }
    if ($ExpectOccupied) {
        if ($view -ne [IntPtr]::Zero -or $details -notmatch 'occupied') { throw 'Expected explicit occupied-host refusal with no child view' }
        Assert-SameRect $before (Get-Geometry $buttons)
        $record.occupied_host_refused_without_resize = $true
    } else {
        if ($view -eq [IntPtr]::Zero) { throw "Taskbar view missing: $details" }
        $viewGeometry = Get-Geometry $view
        $during = Get-Geometry $buttons
        if ([TaskbarSmokeNative]::GetParent($view) -ne $parent -or -not [TaskbarSmokeNative]::IsChild($parent, $view)) { throw 'View is not a direct taskbar child' }
        if (([TaskbarSmokeNative]::GetStyle($view, -16).ToInt64() -band 0x40000000) -eq 0) { throw 'Taskbar view lacks WS_CHILD' }
        if (-not [TaskbarSmokeNative]::IsWindowVisible($view)) { throw 'Taskbar child is not visible' }
        if ($viewGeometry.left -lt $hostGeometry.left -or $viewGeometry.right -gt $hostGeometry.right -or $viewGeometry.top -lt $hostGeometry.top -or $viewGeometry.bottom -gt $hostGeometry.bottom) { throw 'View escapes taskbar host' }
        if ($during.right -ne $viewGeometry.left -or $viewGeometry.right -ne $before.right) { throw 'Reserved region does not meet view bounds' }
        # A second instance exercises real occupied-host failure without changing the original program.
        $occupiedReport = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Report), '.occupied.json')
        & $PSCommandPath -Executable $Executable -Report $occupiedReport -ExpectOccupied
        $record.occupied_instance_evidence = $occupiedReport
        $samples = @()
        for ($index = 0; $index -lt 3; $index++) {
            $memory = [TaskbarSmokeNative]::Text([TaskbarSmokeNative]::GetDlgItem($controller, 1001))
            $text = [TaskbarSmokeNative]::Text($view)
            if ($memory -notmatch '\((\d+)%\)' -or $text -ne "内存 $($Matches[1])%") { throw "Taskbar differs from desktop's live memory: $text / $memory" }
            $samples += [ordered]@{ at = [DateTime]::UtcNow.ToString('o'); desktop = $memory; taskbar = $text }
            Start-Sleep -Milliseconds 1100
        }
        [TaskbarSmokeNative]::SendOwn($controller, $appProcess.Id, 16, [UIntPtr]::Zero, [IntPtr]::Zero)
        [TaskbarSmokeNative]::SendOwn($view, $appProcess.Id, 515, [UIntPtr]::Zero, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 200
        if (-not [TaskbarSmokeNative]::IsWindowVisible($controller)) { throw 'Taskbar double-click did not open desktop' }
        [TaskbarSmokeNative]::SendOwn($controller, $appProcess.Id, 16, [UIntPtr]::Zero, [IntPtr]::Zero)
        $screenshot = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Report), '.png')
        Save-TaskbarScreenshot $root $screenshot
        $record.visible_dark_text_pixels = Measure-TextContrast $screenshot $viewGeometry (Get-Geometry $root)
        $position = [IntPtr](($viewGeometry.top -shl 16) -bor $viewGeometry.left)
        [TaskbarSmokeNative]::PostOwn($view, $appProcess.Id, 123, [UIntPtr]::Zero, $position)
        $menuDeadline = [DateTime]::UtcNow.AddSeconds(3)
        $menu = [IntPtr]::Zero
        while ([DateTime]::UtcNow -lt $menuDeadline) {
            $menu = [TaskbarSmokeNative]::FindOwned($appProcess.Id, '#32768', [IntPtr]::Zero)
            if ($menu -ne [IntPtr]::Zero) { break }
            Start-Sleep -Milliseconds 50
        }
        if ($menu -eq [IntPtr]::Zero) { throw 'Taskbar native context menu did not open' }
        $record.view = $viewGeometry; $record.task_buttons_during = $during; $record.samples = $samples
        $record.double_click_dispatch_opens_desktop = $true; $record.native_context_menu_shown = $true
        $record.physical_mouse_click_tested = $false; $record.screenshot = $screenshot
    }
    [TaskbarSmokeNative]::SendOwn($controller, $appProcess.Id, 273, [UIntPtr]40002, [IntPtr]::Zero)
    if (-not $appProcess.WaitForExit(5000) -or $appProcess.ExitCode -ne 0) { throw 'Menu Exit did not terminate successfully' }
    if ($view -ne [IntPtr]::Zero -and [TaskbarSmokeNative]::IsWindow($view)) { throw 'Taskbar child remains after exit' }
    $after = Get-Geometry $buttons
    Assert-SameRect $before $after
    $record.task_buttons_after_exit = $after; $record.exit_code = $appProcess.ExitCode; $record.child_removed = $true
    $logLine = $details -split "`r?`n" | Where-Object { $_ -like '本次日志：*' } | Select-Object -First 1
    if (-not $logLine) { throw 'Current run log is missing from the desktop' }
    $logPath = $logLine.Substring('本次日志：'.Length)
    $logRecords = @(Get-Content -LiteralPath $logPath -Encoding UTF8)
    $attachResult = if ($ExpectOccupied) { 'failed' } else { 'ok' }
    if (-not ($logRecords | Where-Object { $_ -match "module=taskbar operation=attach .*result=$attachResult" })) { throw 'Taskbar attachment result was not logged' }
    if (-not $ExpectOccupied -and -not ($logRecords | Where-Object { $_ -match 'module=taskbar operation=detach .*Restored' })) { throw 'Taskbar restoration was not logged' }
    if (-not ($logRecords | Where-Object { $_ -match 'operation=normal_exit' })) { throw 'Normal exit was not logged' }
    $record.log_path = $logPath; $record.log_records = $logRecords
    $record | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Report -Encoding UTF8
    Write-Output "Taskbar smoke passed: $Report"
} finally {
    if ($null -ne $appProcess) {
        if (-not $appProcess.HasExited) {
            $controller = [TaskbarSmokeNative]::FindOwned($appProcess.Id, 'TrafficMonitorRs.Desktop.v1', [IntPtr]::Zero)
            if ($controller -ne [IntPtr]::Zero) {
                [TaskbarSmokeNative]::PostOwn($controller, $appProcess.Id, 273, [UIntPtr]40002, [IntPtr]::Zero)
                $null = $appProcess.WaitForExit(5000)
            }
            if (-not $appProcess.HasExited) { Write-Warning "Test-owned process $($appProcess.Id) did not close; inspect before termination" }
        }
        $appProcess.Dispose()
    }
    $null = [TaskbarSmokeNative]::SetThreadDpiAwarenessContext($oldDpi)
}
