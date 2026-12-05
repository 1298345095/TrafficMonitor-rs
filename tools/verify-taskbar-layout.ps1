param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$TargetDirectory = 'E:/RIIR/TrafficMonitor-rs/target'
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Use a new verification output directory' }
New-Item -ItemType Directory -Path $OutputDirectory | Out-Null
$run = (Resolve-Path -LiteralPath $OutputDirectory).Path
$sourceRoot = Split-Path -Parent $PSScriptRoot
$oldTarget = $env:CARGO_TARGET_DIR
$oldIncremental = $env:CARGO_INCREMENTAL
$oldDesktop = $env:TM_LAYOUT_DESKTOP
$desktopName = "TrafficMonitor.LayoutTest.$([guid]::NewGuid().ToString('N'))"
$hostProcess = $null
$hostWindow = 0
$mailbox = 0
$detached = $false
function Invoke-Probe([object[]]$Arguments, [switch]$PrivateDesktop) {
    if ($PrivateDesktop) { $env:TM_LAYOUT_DESKTOP = $desktopName } else { Remove-Item Env:TM_LAYOUT_DESKTOP -ErrorAction SilentlyContinue }
    & (Join-Path $run 'layout-probe.exe') @Arguments >> (Join-Path $run 'probe.log') 2>&1
    if ($LASTEXITCODE) { throw "Layout probe failed ($LASTEXITCODE): $Arguments; see probe.log" }
}
function Observe([string]$Name) {
    Start-Sleep -Milliseconds 250
    Invoke-Probe @('observe', $hostProcess.Id, $hostWindow, (Join-Path $run "$Name.json")) -PrivateDesktop
    return @(Get-Content -LiteralPath (Join-Path $run "$Name.json") -Raw | ConvertFrom-Json)
}
function Command([string]$Operation, [ulong]$Element = 0, [double]$Width = 0) {
    Invoke-Probe @('command', $hostProcess.Id, $mailbox, $Operation, $Element, $Width.ToString('R', [Globalization.CultureInfo]::InvariantCulture)) -PrivateDesktop
}
function ButtonGeometry($Rows) {
    return (@($Rows | Where-Object id -Like 'layout-test-button-*' | Sort-Object id | Select-Object id,bounds) | ConvertTo-Json -Compress)
}
function NotificationGeometry($Rows) {
    return (($Rows | Where-Object name -eq 'Notification area').bounds | ConvertTo-Json -Compress)
}
Push-Location $sourceRoot
try {
    $env:CARGO_TARGET_DIR = $TargetDirectory
    $env:CARGO_INCREMENTAL = '1'
    & cargo build --locked --offline -p traffic-monitor-taskbar-layout >> (Join-Path $run 'build.log') 2>&1
    if ($LASTEXITCODE) { throw 'Layout DLL build failed; see build.log' }
    & cargo build --locked --offline -p TrafficMonitor-rs --example taskbar_layout_host >> (Join-Path $run 'build.log') 2>&1
    if ($LASTEXITCODE) { throw 'Isolation host build failed; see build.log' }
    foreach ($file in @('traffic_monitor_taskbar_layout.dll', 'layout-probe.exe')) {
        Copy-Item -LiteralPath (Join-Path $TargetDirectory "debug/$file") -Destination $run
    }
    Copy-Item -LiteralPath (Join-Path $TargetDirectory 'debug/examples/taskbar_layout_host.exe') -Destination $run
    $hostProcess = Start-Process -FilePath (Join-Path $run 'taskbar_layout_host.exe') -ArgumentList $desktopName -WorkingDirectory $run -WindowStyle Hidden -RedirectStandardOutput (Join-Path $run 'host.stdout.log') -RedirectStandardError (Join-Path $run 'host.stderr.log') -PassThru
    for ($attempt = 0; $attempt -lt 80; $attempt++) {
        Start-Sleep -Milliseconds 100
        $line = Get-Content -LiteralPath (Join-Path $run 'host.stdout.log') -Raw -ErrorAction SilentlyContinue
        if ($line -match 'host_hwnd=(\d+)') { $hostWindow = [long]$Matches[1]; break }
        if ($hostProcess.HasExited) { throw 'Isolation host exited before XAML was ready' }
    }
    if (!$hostWindow) { throw 'Isolation host did not publish its window' }
    $runtime = (Get-Process -Id $hostProcess.Id).Modules | Where-Object ModuleName -eq 'Microsoft.Internal.FrameworkUdk.dll' | Select-Object -First 1
    if (!$runtime) { throw 'Host has no loaded WinUI diagnostics module' }
    $baseline = Observe 'before'
    $clientBounds = ($baseline | Where-Object class -eq 'Microsoft.UI.Content.DesktopChildSiteBridge' | Select-Object -First 1).bounds
    $scale = ($clientBounds[2] - $clientBounds[0]) / 1000.0
    if ($scale -le 0) { throw 'Host client DPI scale is unavailable' }
    $geometry = ButtonGeometry $baseline
    $notify = NotificationGeometry $baseline
    Invoke-Probe @('attach', $hostProcess.Id, (Join-Path $run 'traffic_monitor_taskbar_layout.dll'), $runtime.FileName, 'WinUIVisualDiagConnection', (Join-Path $run 'xaml.jsonl'))
    for ($attempt = 0; $attempt -lt 80; $attempt++) {
        Start-Sleep -Milliseconds 50
        $events = @(Get-Content -LiteralPath (Join-Path $run 'xaml.jsonl') -ErrorAction SilentlyContinue | ForEach-Object { $_ | ConvertFrom-Json })
        if ($events | Where-Object { $_.event -eq 'advised' -and $_.result.Ok -eq 'ok' }) { break }
    }
    $buttons = $events | Where-Object { $_.event -eq 'node' -and $_.kind -eq 'Microsoft.UI.Xaml.Controls.Grid' -and $_.children -eq 11 } | Select-Object -First 1
    if (!$buttons) { throw 'Button container not found in the isolation tree' }
    $mailbox = ($events | Where-Object { $_.event -eq 'ui_window' -and $_.thread -eq $buttons.thread } | Select-Object -First 1).hwnd
    $cases = @()
    $leftWidths = @{}
    foreach ($operation in @('apply', 'margin', 'right-margin')) {
        foreach ($width in @(134,302,450)) {
            $requested = if ($operation -ne 'apply') { $width / $scale } else { 860 - $width / $scale }
            Command $operation $buttons.handle $requested
            $during = Observe "$operation-$width"
            if ((NotificationGeometry $during) -cne $notify) { throw 'Notification area moved' }
            $first = ($during | Where-Object id -eq 'layout-test-button-0').bounds
            $last = ($during | Where-Object id -eq 'layout-test-button-10').bounds
            $originalFirst = ($baseline | Where-Object id -eq 'layout-test-button-0').bounds
            $originalLast = ($baseline | Where-Object id -eq 'layout-test-button-10').bounds
            if ($operation -eq 'margin' -and [Math]::Abs($first[0] - $originalFirst[0] - $width) -gt 1) { throw 'Incorrect reserved width' }
            if ($operation -eq 'apply' -and $last[2] -ge $originalLast[2]) { throw 'Buttons did not shrink' }
            if ($operation -eq 'right-margin' -and ($last[2] -ge $originalLast[2] -or $first[0] -ne $originalFirst[0])) { throw 'Trailing reservation did not shrink buttons or leading position changed' }
            Command inspect $buttons.handle
            $propertyEvents = @(Get-Content -LiteralPath (Join-Path $run 'xaml.jsonl') | ForEach-Object { $_ | ConvertFrom-Json })
            $properties = ($propertyEvents | Where-Object { $_.event -eq 'properties' -and $_.element -eq $buttons.handle } | Select-Object -Last 1).values
            $actualWidth = ($properties | Where-Object name -eq 'ActualWidth').value
            if ($operation -eq 'margin') { $leftWidths[$width] = $actualWidth }
            # Grid rounds individual star columns. Opposite margins of equal size must still
            # produce exactly the same container width, without assuming unrounded geometry.
            if ($operation -eq 'right-margin' -and $actualWidth -cne $leftWidths[$width]) { throw 'Trailing reservation compressed buttons differently from the matching leading reservation' }
            Command inspect $buttons.parent
            Command restore
            $restored = Observe "$operation-$width-restored"
            if ((ButtonGeometry $restored) -cne $geometry -or (NotificationGeometry $restored) -cne $notify) { throw 'Layout did not restore exactly' }
            $cases += [ordered]@{ operation=$operation; width_px=$width; restored_exactly=$true }
        }
    }
    Command apply $buttons.parent 800
    $null = Observe 'nonlocal-applied'
    Command restore
    if ((ButtonGeometry (Observe 'nonlocal-restored')) -cne $geometry) { throw 'Default MaxWidth did not restore' }
    Command margin $buttons.handle (302 / $scale)
    $null = Observe 'detach-before'
    Command detach
    $detached = $true
    $restored = Observe 'detached'
    if ((ButtonGeometry $restored) -cne $geometry) { throw 'Detach did not restore the live reservation' }
    $events = @(Get-Content -LiteralPath (Join-Path $run 'xaml.jsonl') | ForEach-Object { $_ | ConvertFrom-Json })
    if (-not ($events | Where-Object { $_.event -eq 'unadvised' -and $_.result.Ok -eq 'ok' })) { throw 'Unsubscription did not complete' }
    $backgroundWidths = @($events | Where-Object { $_.event -eq 'properties' -and $_.element -eq $buttons.parent } | ForEach-Object { ($_.values | Where-Object name -eq 'ActualWidth').value } | Sort-Object -Unique)
    if ($backgroundWidths.Count -ne 1) { throw 'Background width changed during reservation' }
    foreach ($round in 1..3) {
        $logPath = Join-Path $run "reconnect-$round.jsonl"
        Invoke-Probe @('attach', $hostProcess.Id, (Join-Path $run 'traffic_monitor_taskbar_layout.dll'), $runtime.FileName, 'WinUIVisualDiagConnection', $logPath)
        $detached = $false
        for ($attempt = 0; $attempt -lt 80; $attempt++) {
            Start-Sleep -Milliseconds 50
            $roundEvents = @(Get-Content -LiteralPath $logPath -ErrorAction SilentlyContinue | ForEach-Object { $_ | ConvertFrom-Json })
            if ($roundEvents | Where-Object { $_.event -eq 'advised' -and $_.result.Ok -eq 'ok' }) { break }
        }
        $roundButtons = $roundEvents | Where-Object { $_.event -eq 'node' -and $_.kind -eq 'Microsoft.UI.Xaml.Controls.Grid' -and $_.children -eq 11 } | Select-Object -First 1
        if (!$roundButtons) { throw "Button container not found after reconnect $round" }
        $mailbox = ($roundEvents | Where-Object { $_.event -eq 'ui_window' -and $_.thread -eq $roundButtons.thread } | Select-Object -First 1).hwnd
        Command margin $roundButtons.handle (302 / $scale)
        $null = Observe "reconnect-$round-applied"
        Command detach
        $detached = $true
        if ((ButtonGeometry (Observe "reconnect-$round-restored")) -cne $geometry) { throw "Reconnect $round did not restore the layout" }
        $roundEvents = @(Get-Content -LiteralPath $logPath | ForEach-Object { $_ | ConvertFrom-Json })
        if (-not ($roundEvents | Where-Object { $_.event -eq 'unadvised' -and $_.result.Ok -eq 'ok' })) { throw "Reconnect $round did not finish unsubscription" }
    }
    [ordered]@{ cases=$cases; default_value_restored=$true; detach_restored=$true; reconnect_cycles=3; background_width_dip=$backgroundWidths[0]; desktop_switched=$false } | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $run 'acceptance.json') -Encoding utf8
    Get-Content -LiteralPath (Join-Path $run 'acceptance.json')
} finally {
    if ($hostProcess -and !$hostProcess.HasExited -and $hostWindow) {
        if ($mailbox -and !$detached) { try { Command detach } catch { Write-Warning $_ } }
        try { Invoke-Probe @('close', $hostProcess.Id, $hostWindow) -PrivateDesktop } catch { Write-Warning $_ }
        $hostProcess.WaitForExit(5000) | Out-Null
    }
    $env:TM_LAYOUT_DESKTOP = $oldDesktop
    $env:CARGO_TARGET_DIR = $oldTarget
    $env:CARGO_INCREMENTAL = $oldIncremental
    Pop-Location
}
