param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Report,
    [Parameter(Mandatory)][string]$Screenshot
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class NetworkDetailsSmoke {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    public delegate bool EnumProc(IntPtr window, IntPtr value);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr value);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr window, uint msg, UIntPtr wp, IntPtr lp, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageTimeoutW")] static extern IntPtr Read(IntPtr window, uint msg, UIntPtr wp, StringBuilder text, uint flags, uint timeout, out UIntPtr result);
    [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr token, int kind, out int value, int size, out int returned);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    public static bool Elevated(IntPtr process) {
        IntPtr token; if (!OpenProcessToken(process, 8, out token)) throw new Exception("Token unavailable");
        try { int value, size; if (!GetTokenInformation(token, 20, out value, 4, out size)) throw new Exception("Elevation unavailable"); return value != 0; } finally { CloseHandle(token); }
    }
    public static IntPtr Window(int process, string wanted) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, _) => { uint pid; GetWindowThreadProcessId(window, out pid); if (pid != process) return true; var name = new StringBuilder(256); GetClassName(window, name, 256); if (name.ToString() == wanted) { found = window; return false; } return true; }, IntPtr.Zero);
        return found;
    }
    static void Own(IntPtr window, int expected) { uint pid; GetWindowThreadProcessId(window, out pid); if (pid != expected) throw new Exception("Refusing unrelated window"); }
    public static ulong SendOwn(IntPtr window, int expected, uint msg, ulong wp, IntPtr lp) {
        Own(window, expected); UIntPtr result; if (Send(window, msg, (UIntPtr)wp, lp, 2, 2000, out result) == IntPtr.Zero) throw new Exception("UI did not respond"); return result.ToUInt64();
    }
    public static void PrintOwn(IntPtr window, int expected, IntPtr dc) { Own(window, expected); if (!PrintWindow(window, dc, 0)) throw new Exception("Capture failed"); }
    public static string Text(IntPtr window, int expected, uint message = 13, ulong index = 32768) {
        Own(window, expected); var text = new StringBuilder(32768); UIntPtr result; if (Read(window, message, (UIntPtr)index, text, 2, 2000, out result) == IntPtr.Zero) throw new Exception("Text timeout"); return text.ToString();
    }
}
'@
$process = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -WindowStyle Hidden -PassThru
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $window = [NetworkDetailsSmoke]::Window($process.Id, 'TrafficMonitorRs.Desktop.v1')
        if ($window -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($window -eq [IntPtr]::Zero) { throw 'Desktop absent' }
    if ([NetworkDetailsSmoke]::Elevated($process.Handle)) { throw 'Expected ordinary permissions' }
    Start-Sleep -Milliseconds 1600
    $null = [NetworkDetailsSmoke]::SendOwn($window, $process.Id, 273, 40600, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 1400
    $details = [NetworkDetailsSmoke]::Window($process.Id, 'TrafficMonitorRs.NetworkDetails.v1')
    if ($details -eq [IntPtr]::Zero -or -not [NetworkDetailsSmoke]::IsWindowVisible($details)) { throw 'Details absent' }
    $content = [NetworkDetailsSmoke]::GetDlgItem($details, 1700)
    $public = [NetworkDetailsSmoke]::GetDlgItem($details, 1701)
    $observations = [System.Collections.Generic.List[object]]::new()
    function Observe([string]$phase) {
        $text = [NetworkDetailsSmoke]::Text($content, $process.Id)
        $observations.Add([ordered]@{phase=$phase; content=$text; public_status=[NetworkDetailsSmoke]::Text($public, $process.Id)})
        return $text
    }
    $automatic = Observe 'automatic'
    foreach ($field in @('接口名：', '接口描述：', '连接类型：', '链路速度：', '物理地址：', 'IP 地址 (IPv4)：', '子网掩码', '默认网关', '接口运行状态：', '已接收字节数：', '已发送字节数：', '自程序启动以来已接收：', '自程序启动以来已发送：', '程序已运行：')) {
        if (-not $automatic.Contains($field)) { throw "Missing real field: $field" }
    }
    if ([NetworkDetailsSmoke]::Text($public, $process.Id) -notmatch '按需查询') { throw 'Public IP must stay manual' }
    # Independent local system observation; this does not send traffic or change interfaces.
    $ipv4 = @(Get-NetIPAddress -AddressFamily IPv4 | Select-Object -ExpandProperty IPAddress)
    if (-not @($ipv4 | Where-Object { $automatic.Contains($_) }).Count) { throw 'No displayed IPv4 matches the system observation' }
    $combo = [NetworkDetailsSmoke]::GetDlgItem($window, 1200)
    $count = [NetworkDetailsSmoke]::SendOwn($combo, $process.Id, 326, 0, [IntPtr]::Zero)
    $disconnected = -1
    for ($index = 2; $index -lt $count; $index++) {
        $name = [NetworkDetailsSmoke]::Text($combo, $process.Id, 328, $index)
        if ($name -match '未连接') { $disconnected = $index; break }
    }
    if ($disconnected -lt 0) { throw 'Requires an already disconnected interface; no adapter is modified' }
    foreach ($choice in @(1, $disconnected, 0)) {
        $null = [NetworkDetailsSmoke]::SendOwn($combo, $process.Id, 334, $choice, [IntPtr]::Zero)
        $null = [NetworkDetailsSmoke]::SendOwn($window, $process.Id, 273, (1200 -bor (1 -shl 16)), $combo)
        Start-Sleep -Milliseconds 1400
        $text = Observe "selection-$choice"
        if ($choice -eq 1) {
            if (($text -split '\[LUID ').Count -lt 3) { throw 'All must identify multiple interfaces' }
            $null = [NetworkDetailsSmoke]::SendOwn($content, $process.Id, 177, 5, [IntPtr]15)
            $null = [NetworkDetailsSmoke]::SendOwn($content, $process.Id, 182, 0, [IntPtr]30)
            $first = [NetworkDetailsSmoke]::SendOwn($content, $process.Id, 206, 0, [IntPtr]::Zero)
            Start-Sleep -Milliseconds 1400
            $after = [NetworkDetailsSmoke]::SendOwn($content, $process.Id, 206, 0, [IntPtr]::Zero)
            $selection = [NetworkDetailsSmoke]::SendOwn($content, $process.Id, 176, 0, [IntPtr]::Zero)
            if ($first -lt 1 -or $after -ne $first -or $selection -ne ((15 -shl 16) -bor 5)) { throw 'Live refresh lost edit scroll or copy selection' }
            $observations.Add([ordered]@{phase='live-scroll-and-selection'; first_visible_line=$after; selection_start=5; selection_end=15})
        }
        if ($choice -eq $disconnected -and $text -notmatch '连接状态：未连接') { throw 'Disconnected status missing' }
    }
    Add-Type -AssemblyName System.Drawing.Common
    $bounds = New-Object NetworkDetailsSmoke+Rect
    if (-not [NetworkDetailsSmoke]::GetWindowRect($details, [ref]$bounds)) { throw 'Bounds unavailable' }
    $bitmap = [System.Drawing.Bitmap]::new($bounds.Right - $bounds.Left, $bounds.Bottom - $bounds.Top)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $dc = $graphics.GetHdc()
    try { [NetworkDetailsSmoke]::PrintOwn($details, $process.Id, $dc) } finally { $graphics.ReleaseHdc($dc); $graphics.Dispose() }
    try { $bitmap.Save([IO.Path]::GetFullPath($Screenshot), [System.Drawing.Imaging.ImageFormat]::Png) } finally { $bitmap.Dispose() }
    $null = [NetworkDetailsSmoke]::SendOwn($details, $process.Id, 16, 0, [IntPtr]::Zero)
    if ([NetworkDetailsSmoke]::IsWindowVisible($details)) { throw 'Details did not close' }
    Start-Sleep -Milliseconds 2200
    $network = [NetworkDetailsSmoke]::Text([NetworkDetailsSmoke]::GetDlgItem($window, 1201), $process.Id)
    if ($network -notmatch 'KiB/s') { throw 'Closing details stopped base collection' }
    $null = [NetworkDetailsSmoke]::SendOwn($window, $process.Id, 273, 40600, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 1400
    $null = Observe 'reopened'
    $null = [NetworkDetailsSmoke]::SendOwn($window, $process.Id, 273, 40002, [IntPtr]::Zero)
    if (-not $process.WaitForExit(5000) -or $process.ExitCode -ne 0) { throw 'Normal exit failed' }
    [ordered]@{binary_sha256=(Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash; elevated=$false; process_id=$process.Id; observations=$observations; independent_ipv4=$ipv4; base_after_details_close=$network; public_ip_requested=$false; physical_adapter_changes=$false; observed_utc=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $Report -Encoding UTF8
} finally {
    if (-not $process.HasExited) {
        $window = [NetworkDetailsSmoke]::Window($process.Id, 'TrafficMonitorRs.Desktop.v1')
        if ($window -ne [IntPtr]::Zero) { $null = [NetworkDetailsSmoke]::SendOwn($window, $process.Id, 273, 40002, [IntPtr]::Zero); $null = $process.WaitForExit(3000) }
        if (-not $process.HasExited) { Stop-Process -Id $process.Id }
    }
    $process.Dispose()
}
