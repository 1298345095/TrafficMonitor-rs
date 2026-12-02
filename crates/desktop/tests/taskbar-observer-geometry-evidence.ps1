param([Parameter(Mandatory)][string]$Report)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (Test-Path -LiteralPath $Report) { throw 'Use a fresh evidence report path' }
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../../../scripts/smoke-taskbar.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'Observer parse failed' }
$definition=@($ast.FindAll({param($node)$node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Assert-SameRect'},$true))
if ($definition.Count -ne 1) { throw 'Actual rectangle assertion missing' }
. ([scriptblock]::Create($definition[0].Extent.Text))
$failureCatch=@($ast.FindAll({param($node)$node -is [Management.Automation.Language.CatchClauseAst] -and $node.Body.Extent.Text.Contains('$record.result = ''failed''')},$true))
if ($failureCatch.Count -ne 1) { throw 'Actual observer failure-report boundary changed' }
$failureBody=($failureCatch[0].Body.Statements | ForEach-Object { $_.Extent.Text }) -join "`n"
$record=[ordered]@{backend='native11';shell_process_birth=134374137817442535}
$events=$null;$startupTrace=[Collections.Generic.List[object]]::new()
$expected=@{hwnd=66182;pid=12972;dpi=144;left=372;top=1528;right=2560;bottom=1600}
$actual=$expected.Clone();$actual.left=371
$thrown=$false
try { Assert-SameRect $expected $actual 'controlled_occupied_surface' }
catch { try { & ([scriptblock]::Create($failureBody)) } catch { $thrown=$true } }
if (-not $thrown -or -not (Test-Path -LiteralPath $Report)) { throw 'Geometry failure did not throw after writing its actual observer receipt' }
$saved=Get-Content -LiteralPath $Report -Raw -Encoding UTF8 | ConvertFrom-Json -AsHashtable
if (-not $saved.ContainsKey('geometry_failure')) { throw 'Failure receipt omitted exact expected/actual geometry' }
if ($saved.result -ne 'failed' -or $saved.geometry_failure.context -ne 'controlled_occupied_surface' -or $saved.geometry_failure.coordinate -ne 'left' -or $saved.geometry_failure.expected.left -ne 372 -or $saved.geometry_failure.actual.left -ne 371 -or $saved.geometry_failure.expected.hwnd -ne 66182 -or $saved.geometry_failure.actual.pid -ne 12972) { throw 'Structured geometry failure state differs from the actual comparison' }
Write-Output 'PASS: actual assertion and observer catch persist controlled expected372/actual371 identity, context and coordinate before rethrow; no desktop query'
