param(
    [ValidateSet('init','reopen','status','install','update','uninstall','start','stop','request','release','refresh','exit')][string]$Action='status',
    [string]$PackageRoot,
    [string]$ExpectedDesktopHash,
    [string]$ExpectedServiceHash,
    [string]$SessionRoot='E:/RIIR/TrafficMonitor-rs-notes/resume-service-session'
)
$ErrorActionPreference='Stop'
. 'E:/RIIR/TrafficMonitor-rs-notes/service-validation-native.ps1'
$statePath="$SessionRoot.json"
if ($Action -in @('init','reopen')) {
    if (-not $PackageRoot -or -not $ExpectedDesktopHash -or -not $ExpectedServiceHash) { throw 'An independently checked package path and both executable hashes are required' }
    $package=(Resolve-Path -LiteralPath $PackageRoot).Path
    $exe=Join-Path $package 'TrafficMonitor-rs.exe'
    $serviceExe=Join-Path $package 'traffic-monitor-service.exe'
    if ((Get-FileHash -LiteralPath $exe).Hash -ne $ExpectedDesktopHash) { throw 'Frozen desktop hash mismatch' }
    if ((Get-FileHash -LiteralPath $serviceExe).Hash -ne $ExpectedServiceHash) { throw 'Frozen service hash mismatch' }
    $manifest=Get-Content -LiteralPath (Join-Path $package 'PACKAGE.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($Action -eq 'init' -and (& $serviceExe --status) -ne 'Missing') { throw 'Expected no installed service at start of validation' }
    $app=Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
    $null=$app.Handle
    $main=Wait-Window $app.Id 'TrafficMonitorRs.Desktop.v1'
    if ([ServiceSmoke]::Elevated($app.Handle)) { throw 'Desktop is elevated' }
    [ServiceSmoke]::Command($main,$app.Id,273,40300)
    $panel=Wait-Window $app.Id 'TrafficMonitorRs.Service.v1'
    $saved=[ordered]@{ pid=$app.Id; start_ticks=$app.StartTime.ToUniversalTime().Ticks; executable=$exe; package_root=$package; build_id=$manifest.build_id; desktop_sha256=$ExpectedDesktopHash; service_sha256=$ExpectedServiceHash }
    $saved | ConvertTo-Json | Set-Content -LiteralPath $statePath -Encoding UTF8
    Start-Sleep -Milliseconds 800
} else {
    $saved=Get-Content -LiteralPath $statePath -Raw -Encoding UTF8 | ConvertFrom-Json
    $app=Get-Process -Id $saved.pid
    if ($app.Path -ine $saved.executable -or $app.StartTime.ToUniversalTime().Ticks -ne $saved.start_ticks) { throw 'Refusing a different process or reused PID' }
    if ((Get-FileHash -LiteralPath $saved.executable).Hash -ne $saved.desktop_sha256) { throw 'Running package was changed' }
    $null=$app.Handle
    $main=Wait-Window $app.Id 'TrafficMonitorRs.Desktop.v1'
    $panel=Wait-Window $app.Id 'TrafficMonitorRs.Service.v1'
}
$commands=@{ install=1402; update=2300; uninstall=1405; start=1403; stop=1404; request=1406; release=1407; refresh=1409 }
if ($commands.ContainsKey($Action)) {
    $control=[ServiceSmoke]::GetDlgItem($panel,$commands[$Action])
    if ($control -eq [IntPtr]::Zero) { throw 'Expected service panel control missing' }
    [ServiceSmoke]::Command($control,$app.Id,245,0)
    Start-Sleep -Milliseconds 1000
}
if ($Action -eq 'exit') {
    [ServiceSmoke]::Command($panel,$app.Id,16,0)
    [ServiceSmoke]::Command($main,$app.Id,273,40002)
    if (-not $app.WaitForExit(8000)) { throw 'Own desktop did not exit' }
    $record=[ordered]@{ utc=[DateTime]::UtcNow.ToString('o'); action=$Action; build_id=$saved.build_id; pid=$app.Id; exit_code=$app.ExitCode }
} else {
    $record=[ordered]@{ utc=[DateTime]::UtcNow.ToString('o'); action=$Action; build_id=$saved.build_id; pid=$app.Id; elevated=[ServiceSmoke]::Elevated($app.Handle); status=[ServiceSmoke]::Text([ServiceSmoke]::GetDlgItem($panel,1400)); paths=[ServiceSmoke]::Text([ServiceSmoke]::GetDlgItem($panel,1401)); memory=[ServiceSmoke]::Text([ServiceSmoke]::GetDlgItem($main,1001)) }
}
$record | ConvertTo-Json -Compress | Add-Content -LiteralPath "$SessionRoot.jsonl" -Encoding UTF8
$record | ConvertTo-Json
