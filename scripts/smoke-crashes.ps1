param([Parameter(Mandatory)][string]$Executable, [Parameter(Mandatory)][string]$Output)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class CrashUiSmoke {
    public delegate bool EnumProc(IntPtr h, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc callback, IntPtr p);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder value, int length);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder value, int length);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint message, UIntPtr w, IntPtr l);
    public static string Text(IntPtr h) { var b = new StringBuilder(8192); GetWindowText(h,b,b.Capacity); return b.ToString(); }
    public static IntPtr Window(uint pid, string className) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h,p) => { uint owner; GetWindowThreadProcessId(h,out owner); var b = new StringBuilder(256); GetClassName(h,b,b.Capacity); if(owner==pid && b.ToString()==className) found=h; return true; }, IntPtr.Zero);
        return found;
    }
    public static string Children(IntPtr h) {
        var text = new List<string>(); EnumChildWindows(h,(child,p)=>{text.Add(Text(child));return true;},IntPtr.Zero);
        return string.Join("\n",text);
    }
}
'@
$exe = (Resolve-Path -LiteralPath $Executable).Path
$child = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        Start-Sleep -Milliseconds 100
        $window = [CrashUiSmoke]::Window($child.Id, 'TrafficMonitorRs.Desktop.v1')
    } while ($window -eq [IntPtr]::Zero -and [DateTime]::UtcNow -lt $deadline -and -not $child.HasExited)
    if ($window -eq [IntPtr]::Zero) { throw 'Owned desktop window did not start' }
    $mainText = [CrashUiSmoke]::Children($window)
    if (-not $mainText.Contains('运行与崩溃材料')) { throw 'Diagnostic button missing' }
    [CrashUiSmoke]::PostMessage($window, 0x111, [UIntPtr]1300, [IntPtr]::Zero) | Out-Null
    $deadline = [DateTime]::UtcNow.AddSeconds(5)
    do {
        Start-Sleep -Milliseconds 50
        $dialog = [CrashUiSmoke]::Window($child.Id, '#32770')
    } while ($dialog -eq [IntPtr]::Zero -and [DateTime]::UtcNow -lt $deadline)
    if ($dialog -eq [IntPtr]::Zero) { throw 'Diagnostic dialog did not open' }
    $detail = [CrashUiSmoke]::Children($dialog)
    foreach ($expected in @('本次运行：', '构建：', '本次日志：', '异常材料：', 'crashes', '16', 'dump_status')) {
        if (-not $detail.Contains($expected)) { throw "Diagnostic dialog missing $expected" }
    }
    [CrashUiSmoke]::PostMessage($dialog, 0x111, [UIntPtr]1, [IntPtr]::Zero) | Out-Null
    [CrashUiSmoke]::PostMessage($window, 0x111, [UIntPtr]40002, [IntPtr]::Zero) | Out-Null
    if (-not $child.WaitForExit(10000)) { throw 'Owned desktop failed to exit normally' }
    if ($child.ExitCode -ne 0) { throw "Desktop exit code $($child.ExitCode)" }
    [ordered]@{ executable=$exe; pid=$child.Id; exit=$child.ExitCode; main_text=$mainText; diagnostic_dialog=$detail } |
        ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $Output -Encoding UTF8
    Write-Output $Output
} finally {
    if (-not $child.HasExited) { $child.Kill(); $child.WaitForExit() }
    $child.Dispose()
}
