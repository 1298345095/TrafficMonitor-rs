param(
    [string]$Executable = "$PSScriptRoot/../target/debug/TrafficMonitor-rs.exe",
    [string]$Report = "$PSScriptRoot/../target/service-smoke.json"
)
$ErrorActionPreference = 'Stop'
# This probe never clicks Install/Uninstall or requests elevation.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class ServiceSmoke {
    public delegate bool Callback(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr window, uint message, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW", CharSet=CharSet.Unicode)] static extern IntPtr Read(IntPtr window, uint message, UIntPtr wp, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool GetTokenInformation(IntPtr token, int type, out int elevation, uint length, out uint needed);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect bounds);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    public static bool Elevated(IntPtr process) {
        IntPtr token; if(!OpenProcessToken(process, 8, out token)) throw new Exception("OpenProcessToken failed");
        try { int elevated; uint needed; if(!GetTokenInformation(token,20,out elevated,4,out needed)) throw new Exception("TokenElevation failed"); return elevated != 0; }
        finally { CloseHandle(token); }
    }
    public static IntPtr Window(int process, string expected) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, unused) => { uint owner; GetWindowThreadProcessId(window, out owner); if(owner != process) return true;
            var name = new StringBuilder(256); GetClassName(window,name,name.Capacity); if(name.ToString() != expected) return true; found=window; return false; },IntPtr.Zero);
        return found;
    }
    public static void Command(IntPtr window, int process, uint message, ulong value) {
        uint owner; GetWindowThreadProcessId(window,out owner); if(owner != process) throw new Exception("Refusing another process window");
        UIntPtr result; if(Send(window,message,(UIntPtr)value,IntPtr.Zero,2,2000,out result)==IntPtr.Zero) throw new Exception("UI unresponsive");
    }
    public static string Text(IntPtr window) {
        var text = new StringBuilder(8192); UIntPtr result;
        if(Read(window,13,(UIntPtr)text.Capacity,text,2,2000,out result)==IntPtr.Zero) throw new Exception("Text unavailable"); return text.ToString();
    }
}
'@
function Wait-Window([int]$ProcessId, [string]$Class) {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do { $window = [ServiceSmoke]::Window($ProcessId, $Class); if($window -ne [IntPtr]::Zero) { return $window }; Start-Sleep -Milliseconds 100 } while([DateTime]::UtcNow -lt $deadline)
    throw "Window missing: $Class"
}
$serviceExecutable = Join-Path (Split-Path -Parent (Resolve-Path -LiteralPath $Executable).Path) 'traffic-monitor-service.exe'
$before = & $serviceExecutable --status
if($LASTEXITCODE -ne 0 -or $before -ne 'Missing') { throw 'This non-mutating missing-service probe requires the service to be absent' }
$app = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -PassThru -WindowStyle Hidden
try {
    $main = Wait-Window $app.Id 'TrafficMonitorRs.Desktop.v1'
    if([ServiceSmoke]::Elevated($app.Handle)) { throw 'Desktop unexpectedly elevated' }
    [ServiceSmoke]::Command($main, $app.Id, 273, 40300)
    $panel = Wait-Window $app.Id 'TrafficMonitorRs.Service.v1'
    Start-Sleep -Milliseconds 800
    $missingText = [ServiceSmoke]::Text([ServiceSmoke]::GetDlgItem($panel,1400))
    if($missingText -notmatch '未安装') { throw "Missing state not shown: $missingText" }
    foreach($id in 1402..1409) { if([ServiceSmoke]::GetDlgItem($panel,$id) -eq [IntPtr]::Zero) { throw "Service control missing: $id" } }
    $paths = [ServiceSmoke]::Text([ServiceSmoke]::GetDlgItem($panel,1401))
    if($paths -notmatch 'Program Files' -or $paths -notmatch 'ProgramData') { throw 'Fixed machine paths are not visible' }
    # Click Start only: it must fail as missing, without invoking UAC or installing anything.
    [ServiceSmoke]::Command([ServiceSmoke]::GetDlgItem($panel,1403), $app.Id, 245, 0)
    Start-Sleep -Milliseconds 800
    $failureText = [ServiceSmoke]::Text([ServiceSmoke]::GetDlgItem($panel,1400))
    if($failureText -notmatch '失败') { throw "Failure state not shown: $failureText" }
    $memory = [ServiceSmoke]::Text([ServiceSmoke]::GetDlgItem($main,1001))
    if($memory -notmatch '内存') { throw 'Basic monitor did not remain available' }
    [ServiceSmoke]::Command([ServiceSmoke]::GetDlgItem($panel,1409), $app.Id, 245, 0)
    Start-Sleep -Milliseconds 500
    Add-Type -AssemblyName System.Drawing
    $bounds = New-Object ServiceSmoke+Rect
    if(-not [ServiceSmoke]::GetWindowRect($panel,[ref]$bounds)) { throw 'Panel bounds unavailable' }
    $bitmap = [System.Drawing.Bitmap]::new($bounds.Right-$bounds.Left,$bounds.Bottom-$bounds.Top)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap); $dc = $graphics.GetHdc()
    try { if(-not [ServiceSmoke]::PrintWindow($panel,$dc,0)) { throw 'Panel rendering failed' } }
    finally { $graphics.ReleaseHdc($dc); $graphics.Dispose() }
    try { $bitmap.Save("$Report.png",[System.Drawing.Imaging.ImageFormat]::Png) } finally { $bitmap.Dispose() }
    [ServiceSmoke]::Command($panel,$app.Id,16,0)
    [ServiceSmoke]::Command($main,$app.Id,273,40002)
    if(-not $app.WaitForExit(5000) -or $app.ExitCode -ne 0) { throw 'Desktop did not exit normally' }
    $after = & $serviceExecutable --status
    if($after -ne 'Missing') { throw 'Probe changed service installation' }
    [ordered]@{ observed_utc=[DateTime]::UtcNow.ToString('o'); binary_sha256=(Get-FileHash -LiteralPath $Executable).Hash; pid=$app.Id; elevated=$false; missing_state=$missingText; start_failure=$failureText; memory=$memory; paths=$paths; before=$before; after=$after; uac_invoked=$false; exit_code=$app.ExitCode } | ConvertTo-Json | Set-Content -LiteralPath $Report -Encoding UTF8
} finally {
    if(-not $app.HasExited) { $main=[ServiceSmoke]::Window($app.Id,'TrafficMonitorRs.Desktop.v1'); if($main -ne [IntPtr]::Zero) { [ServiceSmoke]::Command($main,$app.Id,273,40002) }; if(-not $app.WaitForExit(3000)) { Stop-Process -Id $app.Id } }
    $app.Dispose()
}
