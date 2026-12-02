param([Parameter(Mandatory)][string]$CapturedReport)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../../../scripts/smoke-taskbar.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'Observer parse failed' }
$definition=@($ast.FindAll({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Get-NotificationWidthEvidence'},$true))
if ($definition.Count -ne 1) { throw 'Actual observer does not record notification-width evidence' }
. ([scriptblock]::Create($definition[0].Extent.Text))
$capture=Get-Content -LiteralPath $CapturedReport -Raw -Encoding UTF8 | ConvertFrom-Json
if (@($capture.recovery_observations | Where-Object { $_.event -in @('root_first_observed','taskbar_absent') }).Count) { throw 'Run03 replay needs its captured unchanged root generation' }
# The old observer omitted the root from visible_layout. Its initial root and absence of generation
# events qualify these legacy samples explicitly; the new observer records the actual root per sample.
$layouts=@($capture.recovery_observations | Where-Object event -eq 'visible_layout')
if (@($layouts | Where-Object { $_.parent.hwnd -ne $capture.parent.hwnd -or $_.parent.pid -ne $capture.parent.pid -or $_.parent.dpi -ne $capture.parent.dpi }).Count) { throw 'Run03 derived root context requires its unchanged captured parent identity/DPI' }
$samples=@($layouts | ForEach-Object { [ordered]@{taskbar=$capture.taskbar;notification_area=$_.notification_area} })
if ($samples.Count -lt 2) { throw 'Run03 must contain measured notification layouts' }
$unchanged=Get-NotificationWidthEvidence $samples
if ($unchanged.state -ne 'not_exercised' -or $unchanged.width_change_observed -ne $false -or @($unchanged.widths | Where-Object { $_ -ne 367 }).Count) { throw 'Run03 constant measured 367px notification width was counted as exercised' }
$changedSample=[ordered]@{taskbar=$capture.taskbar;notification_area=[ordered]@{hwnd=$samples[0].notification_area.hwnd;pid=$samples[0].notification_area.pid;dpi=$samples[0].notification_area.dpi;left=2177;right=2560;top=1540;bottom=1600}}
$changed=Get-NotificationWidthEvidence @($samples[0],$changedSample)
if ($changed.state -ne 'exercised' -or $changed.width_change_observed -ne $true -or $changed.widths[0] -ne 367 -or $changed.widths[1] -ne 383) { throw 'Controlled same-root/DPI notification-only width change was lost' }
$unknown=Get-NotificationWidthEvidence @($samples[0],[ordered]@{taskbar=$capture.taskbar;notification_area=$null})
if ($unknown.state -ne 'unknown' -or $null -ne $unknown.width_change_observed -or $null -ne $unknown.widths[1]) { throw 'Missing notification sample was treated as zero width or a proven change' }
$otherRoot=[ordered]@{hwnd=999;pid=$capture.taskbar.pid;dpi=$capture.taskbar.dpi}
$incomparable=Get-NotificationWidthEvidence @($samples[0],[ordered]@{taskbar=$otherRoot;notification_area=$changedSample.notification_area})
if ($incomparable.state -ne 'unknown' -or $null -ne $incomparable.width_change_observed) { throw 'Different root generations were compared as a notification-width change' }
$otherDpi=[ordered]@{hwnd=$capture.taskbar.hwnd;pid=$capture.taskbar.pid;dpi=120}
$dpiChange=Get-NotificationWidthEvidence @($samples[0],[ordered]@{taskbar=$otherDpi;notification_area=$changedSample.notification_area})
if ($dpiChange.state -ne 'unknown' -or $null -ne $dpiChange.width_change_observed) { throw 'Different DPI samples were compared as a notification-width change' }
Write-Output "PASS: run03 $($samples.Count) captured widths remain 367px/not_exercised (derived initial root, unchanged parent/DPI, no rebuild events); controlled change/unknown/root-generation/DPI cases"
