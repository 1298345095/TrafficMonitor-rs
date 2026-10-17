param(
    [Parameter(Mandatory,ParameterSetName='Actual')][string]$Executable,
    [Parameter(Mandatory,ParameterSetName='Actual')][string]$Sha256,
    [Parameter(Mandatory,ParameterSetName='Actual')][string]$NativeSha256,
    [Parameter(Mandatory,ParameterSetName='Actual')][string]$Store,
    [Parameter(Mandatory,ParameterSetName='Private')][switch]$PrivatePreflight
)
$ErrorActionPreference='Stop'
$nativePath="$PSScriptRoot/ticket44-native-v3.cs"
if (-not $PrivatePreflight -and (Get-FileHash -LiteralPath $nativePath -Algorithm SHA256).Hash -ne $NativeSha256) { throw 'Native helper hash differs' }
Add-Type -Path $nativePath
if ($PrivatePreflight) { [Ranking44NativeV3]::PrivatePreflight() | ConvertTo-Json -Depth 5; return }
# Prepared only: requires a newly coordinated desktop/input slot. No clicks/options/menu.
if ((Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash -ne $Sha256) { throw 'Fixture hash differs' }
if (Test-Path -LiteralPath $Store) { throw 'Use a fresh independent store' }
New-Item -ItemType Directory -Path $Store | Out-Null
@{version=1;items=@('cpu','memory');network_unit='kibibytes';memory_unit='percent';refresh_ms=1000;gpu_device=$null} | ConvertTo-Json | Set-Content -LiteralPath "$Store/display-settings.json" -Encoding UTF8
@{version=1;show_process_name=$true;transparent_area=$true;transparent_width=120;popup_enabled=$true;native_tooltip_enabled=$true;taskbar_tooltip_enabled=$true;floating_tooltip_enabled=$true;color_mode='light'} | ConvertTo-Json | Set-Content -LiteralPath "$Store/process-ranking-settings.json" -Encoding UTF8
@{version=1;visible=$true;always_on_top=$true;locked=$true;click_through=$false;hide_fullscreen=$true;taskbar_visible=$true;position=@(1100,900);dpi=144} | ConvertTo-Json | Set-Content -LiteralPath "$Store/floating-settings.json" -Encoding UTF8
@{version=1;login_startup_enabled=$false;process_monitoring_enabled=$false} | ConvertTo-Json | Set-Content -LiteralPath "$Store/login-settings.json" -Encoding UTF8
Add-Type -AssemblyName System.Drawing
function Check-Time { if ($clock.Elapsed.TotalSeconds -ge 30) { throw '30-second input deadline expired' } }
function Pause-Step([int]$Milliseconds) { Check-Time; Start-Sleep -Milliseconds $Milliseconds; Check-Time }
function Owned([IntPtr]$Handle) {
    Check-Time
    [uint32]$ownerId=0
    if ($Handle -eq [IntPtr]::Zero -or -not [Ranking44NativeV3]::IsWindow($Handle)) { throw 'Owned window missing' }
    [void][Ranking44NativeV3]::GetWindowThreadProcessId($Handle,[ref]$ownerId)
    if ($ownerId -ne $fixture.Id) { throw 'Unexpected window owner' }
}
function Bounds([IntPtr]$Handle) {
    Owned $Handle
    $r=[Ranking44NativeV3+Rect]::new()
    if (-not [Ranking44NativeV3]::GetWindowRect($Handle,[ref]$r)) { throw 'Window rectangle unavailable' }
    return $r
}
function Move-Owned([IntPtr]$Handle) {
    $r=Bounds $Handle
    $point=[Ranking44NativeV3+Point]::new(); $point.x=[int](($r.left+$r.right)/2); $point.y=[int](($r.top+$r.bottom)/2)
    Check-Time
    $hit=[Ranking44NativeV3]::WindowFromPoint($point)
    if ($hit -ne $Handle -and -not [Ranking44NativeV3]::IsChild($Handle,$hit)) { throw 'Owned anchor occluded before input' }
    if (-not [Ranking44NativeV3]::SetCursorPos($point.x,$point.y)) { throw 'Cursor move failed' }
    return $point
}
function Capture([IntPtr]$Handle,[string]$Name) {
    $r=Bounds $Handle
    if (-not [Ranking44NativeV3]::IsWindowVisible($Handle)) { throw 'Capture target hidden' }
    $monitor=[Ranking44NativeV3]::MonitorArea($Handle)
    if (-not [Ranking44NativeV3]::Contains($monitor,$r)) { throw 'Capture target extends off its physical monitor; no pixels copied' }
    foreach ($xy in @(@(($r.left+5),($r.top+5)),@(($r.right-6),($r.top+5)),@(($r.left+5),($r.bottom-6)),@(($r.right-6),($r.bottom-6)),@([int](($r.left+$r.right)/2),[int](($r.top+$r.bottom)/2)))) {
        Check-Time
        $point=[Ranking44NativeV3+Point]::new(); $point.x=$xy[0]; $point.y=$xy[1]
        $hit=[Ranking44NativeV3]::WindowFromPoint($point)
        if ($hit -ne $Handle -and -not [Ranking44NativeV3]::IsChild($Handle,$hit)) { throw 'Capture target occluded; no pixels copied' }
    }
    $bitmap=[System.Drawing.Bitmap]::new(($r.right-$r.left),($r.bottom-$r.top)); $graphics=[System.Drawing.Graphics]::FromImage($bitmap)
    try { Check-Time; $graphics.CopyFromScreen($r.left,$r.top,0,0,$bitmap.Size); Check-Time; $bitmap.Save("$Store/$Name.png",[System.Drawing.Imaging.ImageFormat]::Png) }
    finally { $graphics.Dispose(); $bitmap.Dispose() }
    return $r
}
$clock=[System.Diagnostics.Stopwatch]::StartNew()
$report=[ordered]@{executable=$Executable;sha256=$Sha256;store=$Store;input_limit_seconds=30;scope='fixed bottom-edge native tooltip and ranking coexistence/placement only'}
$original=[Ranking44NativeV3+Point]::new()
if (-not [Ranking44NativeV3]::GetCursorPos([ref]$original)) { throw 'Cannot preserve original pointer' }
$context=[Ranking44NativeV3]::SetThreadDpiAwarenessContext([IntPtr](-4))
$fixture=$null; $desktop=[IntPtr]::Zero; $area=[IntPtr]::Zero; $tip=[IntPtr]::Zero; $failure=$null
try {
    $fixture=Start-Process -FilePath $Executable -ArgumentList $Store -WindowStyle Hidden -PassThru -RedirectStandardOutput "$Store/stdout.log" -RedirectStandardError "$Store/stderr.log"
    $report.pid=$fixture.Id
    Write-Output "Owned edge fixture PID=$($fixture.Id) executable=$Executable store=$Store"
    $ready=[DateTime]::UtcNow.AddSeconds(8)
    do {
        Pause-Step 100
        $desktop=[Ranking44NativeV3]::Find($fixture.Id,'TrafficMonitorRs.Desktop.v1')
        $area=[Ranking44NativeV3]::Find($fixture.Id,'TrafficMonitorRs.RankingArea.v1')
        $popup=[Ranking44NativeV3]::Find($fixture.Id,'TrafficMonitorRs.ProcessRanking.v1')
    } while (($area -eq [IntPtr]::Zero -or $popup -eq [IntPtr]::Zero) -and [DateTime]::UtcNow -lt $ready)
    Owned $desktop; Owned $area; Owned $popup
    Check-Time
    if (-not [Ranking44NativeV3]::SetCursorPos(20,20)) { throw 'Cursor move failed' }
    Pause-Step 350
    $report.anchor_point=Move-Owned $area
    Pause-Step 1100
    $tip=[Ranking44NativeV3]::TrackingTip($fixture.Id,$desktop,$true)
    $a=Bounds $popup; $b=Bounds $tip; $work=[Ranking44NativeV3]::WorkArea($area)
    if (-not [Ranking44NativeV3]::IsWindowVisible($popup)) { throw 'Ranking popup did not coexist' }
    if (-not [Ranking44NativeV3]::SameMonitor($popup,$area) -or -not [Ranking44NativeV3]::SameMonitor($tip,$area)) { throw 'Coexisting windows left the anchor monitor' }
    if (-not [Ranking44NativeV3]::Contains($work,$a) -or -not [Ranking44NativeV3]::Contains($work,$b)) { throw 'Popup or native tooltip exceeds anchor work area' }
    if ($a.left -lt $b.right -and $b.left -lt $a.right -and $a.top -lt $b.bottom -and $b.top -lt $a.bottom) { throw 'Popup overlaps native tooltip' }
    $report.anchor_work_area=$work; $report.dpi=[Ranking44NativeV3]::GetDpiForWindow($area)
    $report.popup=Capture $popup 'edge-ranking-popup'
    $report.native_tip=Capture $tip 'edge-native-tooltip'
    $report.qualified_coexistence='both visible owner-qualified windows fully inside anchor work area and physical monitor, with disjoint bounds and five owned capture points each'
} catch { $failure=$_; $report.failure=$_.Exception.Message }
finally {
    # This helper never presses a mouse button or opens Options/menu.
    $report.pointer_restore=[Ranking44NativeV3]::SetCursorPos($original.x,$original.y)
    $report.input_elapsed_seconds=$clock.Elapsed.TotalSeconds
    [void][Ranking44NativeV3]::SetThreadDpiAwarenessContext($context)
    if ($desktop -ne [IntPtr]::Zero -and [Ranking44NativeV3]::IsWindow($desktop)) { [void][Ranking44NativeV3]::PostMessage($desktop,0x0111,[IntPtr]40002,[IntPtr]::Zero) }
    if ($null -ne $fixture) { $report.normal_exit=$fixture.WaitForExit(10000); if ($report.normal_exit) {$report.exit_code=$fixture.ExitCode}; $report.area_removed= -not [Ranking44NativeV3]::IsWindow($area); $report.tip_removed= -not [Ranking44NativeV3]::IsWindow($tip) }
    $report.elapsed_seconds=$clock.Elapsed.TotalSeconds
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$Store/report.json" -Encoding UTF8
}
if ($null -ne $failure) { throw $failure }
if (-not $report.normal_exit -or $report.exit_code -ne 0 -or -not $report.area_removed -or -not $report.tip_removed -or -not $report.pointer_restore) { throw 'Normal cleanup failed' }
Get-Content -LiteralPath "$Store/report.json"
