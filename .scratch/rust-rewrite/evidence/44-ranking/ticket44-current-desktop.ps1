param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Sha256,
    [Parameter(Mandatory)][string]$Store
)
$ErrorActionPreference = 'Stop'
# Run only during the parent-coordinated exclusive desktop/input slot.
# This fixture never enables collection or touches the user's settings root.
if ((Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash -ne $Sha256) { throw 'Fixture hash differs' }
if (Test-Path -LiteralPath $Store) { throw 'Use a fresh independent store' }
New-Item -ItemType Directory -Path $Store | Out-Null
@{ version=1; items=@('cpu','memory'); network_unit='kibibytes'; memory_unit='percent'; refresh_ms=1000; gpu_device=$null } | ConvertTo-Json | Set-Content -LiteralPath "$Store/display-settings.json" -Encoding UTF8
@{ version=1; show_process_name=$true; transparent_area=$true; transparent_width=120; popup_enabled=$true; native_tooltip_enabled=$true; taskbar_tooltip_enabled=$true; floating_tooltip_enabled=$true; color_mode='light' } | ConvertTo-Json | Set-Content -LiteralPath "$Store/process-ranking-settings.json" -Encoding UTF8
@{ version=1; visible=$true; always_on_top=$true; locked=$true; click_through=$false; hide_fullscreen=$true; taskbar_visible=$true; position=@(1100,900); dpi=144 } | ConvertTo-Json | Set-Content -LiteralPath "$Store/floating-settings.json" -Encoding UTF8
@{ version=1; login_startup_enabled=$false; process_monitoring_enabled=$false } | ConvertTo-Json | Set-Content -LiteralPath "$Store/login-settings.json" -Encoding UTF8
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class Ranking44Native {
 [StructLayout(LayoutKind.Sequential)] public struct Point { public int x,y; }
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int left,top,right,bottom; }
 public delegate bool WindowCallback(IntPtr h,IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumWindows(WindowCallback f,IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h,WindowCallback f,IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point p);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
 [DllImport("user32.dll")] public static extern bool IsChild(IntPtr p,IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr p);
 [DllImport("user32.dll",SetLastError=true)] public static extern IntPtr SendMessageTimeout(IntPtr h,uint m,IntPtr w,IntPtr l,uint flags,uint timeout,out UIntPtr result);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
 public static IntPtr Find(uint pid,string cls) {
   IntPtr result=IntPtr.Zero;
   WindowCallback match=(h,p)=> { uint owner; GetWindowThreadProcessId(h,out owner); var b=new StringBuilder(256); GetClassName(h,b,256); if(owner==pid && b.ToString()==cls) result=h; return true; };
   EnumWindows((h,p)=> { match(h,p); EnumChildWindows(h,match,p); return true; },IntPtr.Zero);
   return result;
 }
}
'@
function Assert-Time {
    if ($inputClock.Elapsed.TotalSeconds -ge 60) { throw 'Exclusive input deadline expired' }
}
function Pause-Step([int]$Milliseconds) {
    Assert-Time
    Start-Sleep -Milliseconds $Milliseconds
    Assert-Time
}
function Send-Bounded([IntPtr]$Handle,[uint32]$Message,[IntPtr]$WParam,[IntPtr]$LParam) {
    Owned $Handle
    $remaining=[uint32][Math]::Max(1,[Math]::Min(1000,60000-$inputClock.ElapsedMilliseconds))
    [UIntPtr]$result=[UIntPtr]::Zero
    # SMTO_BLOCK | SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT, at most one second.
    if ([Ranking44Native]::SendMessageTimeout($Handle,$Message,$WParam,$LParam,35,$remaining,[ref]$result) -eq [IntPtr]::Zero) { throw 'Owned window command timed out or failed' }
    Assert-Time
}
function Owned([IntPtr]$Handle) {
    Assert-Time
    [uint32]$ownerId=0
    if ($Handle -eq [IntPtr]::Zero -or -not [Ranking44Native]::IsWindow($Handle)) { throw 'Required owned window missing' }
    [void][Ranking44Native]::GetWindowThreadProcessId($Handle,[ref]$ownerId)
    if ($ownerId -ne $fixture.Id) { throw "Unexpected owner $ownerId" }
}
function Bounds([IntPtr]$Handle) {
    Owned $Handle
    $r=[Ranking44Native+Rect]::new()
    if (-not [Ranking44Native]::GetWindowRect($Handle,[ref]$r)) { throw 'Rectangle unavailable' }
    return $r
}
function Move-Owned([IntPtr]$Handle) {
    $r=Bounds $Handle
    $p=[Ranking44Native+Point]::new(); $p.x=[int](($r.left+$r.right)/2); $p.y=[int](($r.top+$r.bottom)/2)
    if (-not [Ranking44Native]::SetCursorPos($p.x,$p.y)) { throw 'Cursor move failed' }
    $hit=[Ranking44Native]::WindowFromPoint($p)
    if ($hit -ne $Handle -and -not [Ranking44Native]::IsChild($Handle,$hit)) { throw 'Owned target is occluded; input stopped' }
}
function Click-Owned([IntPtr]$Handle) {
    Move-Owned $Handle
    Assert-Time
    [Ranking44Native]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
    Assert-Time
    [Ranking44Native]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
}
function Move-Elsewhere {
    Assert-Time
    if (-not [Ranking44Native]::SetCursorPos(20,20)) { throw 'Cursor move failed' }
}
function Visible([bool]$Expected,[string]$Label) {
    Assert-Time
    if ([Ranking44Native]::IsWindowVisible($popup) -ne $Expected) { throw $Label }
    $report[$Label]=$true
}
function Capture([IntPtr]$Handle,[string]$Name) {
    $r=Bounds $Handle
    Assert-Time
    if (-not [Ranking44Native]::IsWindowVisible($Handle)) { throw "Capture target hidden: $Name" }
    foreach ($xy in @(@(($r.left+5),($r.top+5)),@(($r.right-6),($r.top+5)),@(($r.left+5),($r.bottom-6)),@(($r.right-6),($r.bottom-6)),@([int](($r.left+$r.right)/2),[int](($r.top+$r.bottom)/2)))) {
        Assert-Time
        $p=[Ranking44Native+Point]::new(); $p.x=$xy[0]; $p.y=$xy[1]
        $hit=[Ranking44Native]::WindowFromPoint($p)
        if ($hit -ne $Handle -and -not [Ranking44Native]::IsChild($Handle,$hit)) { throw "Capture target occluded or hit testing cannot verify it: $Name" }
    }
    $bitmap=[System.Drawing.Bitmap]::new(($r.right-$r.left),($r.bottom-$r.top))
    $drawing=[System.Drawing.Graphics]::FromImage($bitmap)
    try { Assert-Time; $drawing.CopyFromScreen($r.left,$r.top,0,0,$bitmap.Size); Assert-Time; $bitmap.Save("$Store/$Name.png",[System.Drawing.Imaging.ImageFormat]::Png) }
    finally { $drawing.Dispose(); $bitmap.Dispose() }
    return $r
}
$report=[ordered]@{ executable=$Executable; sha256=$Sha256; store=$Store; input_limit_seconds=60 }
$inputClock=[System.Diagnostics.Stopwatch]::StartNew()
$original=[Ranking44Native+Point]::new()
if (-not [Ranking44Native]::GetCursorPos([ref]$original)) { throw 'Cannot retain original pointer' }
$context=[Ranking44Native]::SetThreadDpiAwarenessContext([IntPtr](-4))
$fixture=$null; $desktop=[IntPtr]::Zero; $area=[IntPtr]::Zero; $failure=$null
try {
    $fixture=Start-Process -FilePath $Executable -ArgumentList $Store -WindowStyle Hidden -PassThru -RedirectStandardOutput "$Store/stdout.log" -RedirectStandardError "$Store/stderr.log"
    $report.pid=$fixture.Id
    $deadline=[DateTime]::UtcNow.AddSeconds(8)
    do {
        Pause-Step 100
        $desktop=[Ranking44Native]::Find($fixture.Id,'TrafficMonitorRs.Desktop.v1')
        $area=[Ranking44Native]::Find($fixture.Id,'TrafficMonitorRs.RankingArea.v1')
        $popup=[Ranking44Native]::Find($fixture.Id,'TrafficMonitorRs.ProcessRanking.v1')
    } while (($area -eq [IntPtr]::Zero -or $popup -eq [IntPtr]::Zero) -and [DateTime]::UtcNow -lt $deadline)
    Owned $desktop; Owned $area
    $floating=[Ranking44Native]::Find($fixture.Id,'TrafficMonitorRs.Floating.v1'); Owned $floating
    $view=[Ranking44Native]::Find($fixture.Id,'TrafficMonitorRs.Taskbar.v1'); Owned $view
    $popup=[Ranking44Native]::Find($fixture.Id,'TrafficMonitorRs.ProcessRanking.v1'); Owned $popup
    $report.dpi=[Ranking44Native]::GetDpiForWindow($area)
    $r=Bounds $area
    if (($r.right-$r.left) -ne (120*$report.dpi/96)) { throw 'Transparent width was not scaled once' }
    $text=[System.Text.StringBuilder]::new(2048); [void][Ranking44Native]::GetWindowText($view,$text,$text.Capacity)
    if ($text.ToString() -match '进程') { throw 'Fixture must have no selected visible process rows' }
    $report.taskbar_text=$text.ToString(); $report.area=$r
    Move-Elsewhere; Pause-Step 350
    Move-Owned $floating; Pause-Step 250; Visible $false 'hover_before_400ms_hidden'
    Pause-Step 400; Visible $true 'floating_hover_open'
    $report.light_popup=Capture $popup 'light-floating-popup'
    Move-Owned $popup; Pause-Step 450; Visible $true 'pointer_in_popup_keeps_open'
    Move-Elsewhere; Pause-Step 150; Visible $true 'leave_grace_keeps_open'
    Pause-Step 300; Visible $false 'leave_grace_expires'
    Move-Owned $area; Pause-Step 950; Visible $true 'transparent_area_hover_open'
    $report.taskbar=Capture $view 'cpu-memory-taskbar'
    $report.area_popup=Capture $popup 'transparent-area-popup'
    $tip=[Ranking44Native]::Find($fixture.Id,'tooltips_class32')
    if ($tip -eq [IntPtr]::Zero -or -not [Ranking44Native]::IsWindowVisible($tip)) { throw 'Native tooltip did not coexist' }
    $report.native_tip=Capture $tip 'native-tooltip'
    $a=Bounds $popup; $b=Bounds $tip
    $report.tooltip_does_not_overlap= -not ($a.left -lt $b.right -and $b.left -lt $a.right -and $a.top -lt $b.bottom -and $b.top -lt $a.bottom)
    if (-not $report.tooltip_does_not_overlap) { throw 'Native tooltip overlaps ranking' }
    Click-Owned $area; Pause-Step 100
    Move-Elsewhere; Pause-Step 500; Visible $true 'click_pins_after_pointer_leaves'
    Click-Owned $area; Pause-Step 100; Visible $false 'second_click_unpins_and_hides'
    Move-Elsewhere; Pause-Step 350
    Send-Bounded $desktop 0x0111 ([IntPtr]42400) ([IntPtr]::Zero)
    $options=[Ranking44Native]::Find($fixture.Id,'TrafficMonitorRs.RankingOptions.v1'); Owned $options
    Send-Bounded ([Ranking44Native]::GetDlgItem($options,3504)) 0x014e ([IntPtr]1) ([IntPtr]::Zero)
    Send-Bounded $options 0x0111 ([IntPtr]42401) ([IntPtr]::Zero)
    Send-Bounded $options 0x0111 ([IntPtr]42402) ([IntPtr]::Zero)
    Move-Owned $floating; Pause-Step 800; Visible $true 'dark_floating_hover_open'
    $report.dark_popup=Capture $popup 'dark-floating-popup'
    Move-Owned $area
    Assert-Time
    [Ranking44Native]::mouse_event(8,0,0,0,[UIntPtr]::Zero)
    Assert-Time
    [Ranking44Native]::mouse_event(16,0,0,0,[UIntPtr]::Zero)
    Pause-Step 200; Visible $false 'context_menu_dismisses_popup'
    Assert-Time
    [void][Ranking44Native]::PostMessage($desktop,0x001f,[IntPtr]::Zero,[IntPtr]::Zero)
    $report.saved_settings=Get-Content -LiteralPath "$Store/process-ranking-settings.json" -Raw | ConvertFrom-Json
} catch { $failure=$_; $report.failure=$_.Exception.Message }
finally {
    if ($desktop -ne [IntPtr]::Zero -and [Ranking44Native]::IsWindow($desktop)) { [void][Ranking44Native]::PostMessage($desktop,0x0111,[IntPtr]40002,[IntPtr]::Zero) }
    if ($null -ne $fixture) { $report.normal_exit=$fixture.WaitForExit(10000); if ($report.normal_exit) { $report.exit_code=$fixture.ExitCode }; $report.area_removed= -not [Ranking44Native]::IsWindow($area) }
    $report.pointer_restore=[Ranking44Native]::SetCursorPos($original.x,$original.y)
    $report.elapsed_seconds=$inputClock.Elapsed.TotalSeconds
    [void][Ranking44Native]::SetThreadDpiAwarenessContext($context)
    $report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$Store/report.json" -Encoding UTF8
}
if ($null -ne $failure) { throw $failure }
if (-not $report.normal_exit -or $report.exit_code -ne 0 -or -not $report.area_removed -or -not $report.pointer_restore) { throw 'Normal exit, child cleanup or pointer restoration failed' }
Get-Content -LiteralPath "$Store/report.json"
