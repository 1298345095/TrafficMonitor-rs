param([Parameter(Mandatory)][string]$CapturedRun)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../../../scripts/smoke-taskbar.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'Observer parse failed' }
$branches=@($ast.FindAll({param($node)$node -is [Management.Automation.Language.IfStatementAst] -and $node.ElseClause -and @($node.Clauses | Where-Object { $_.Item1.Extent.Text -eq '$ExpectOccupied' }).Count -eq 1 -and @($node.ElseClause.FindAll({param($call)$call -is [Management.Automation.Language.CommandAst] -and $call.GetCommandName() -eq 'Wait-OwnedNumericSamples'},$true)).Count -eq 1},$true))
if ($branches.Count -ne 1) { throw 'Expected the actual occupied/nonoccupied startup branch' }
$calls=@($branches[0].ElseClause.FindAll({param($node)$node -is [Management.Automation.Language.CommandAst] -and ($node.GetCommandName() -in @('Get-StableInitialGeometry','Wait-OwnedNumericSamples') -or $node.CommandElements[0].Extent.Text -eq '$PSCommandPath')},$true) | Sort-Object { $_.Extent.StartOffset })
if ($calls.Count -ne 3) { throw 'Actual startup transaction seam changed; update its controlled replay' }
$functions=[Collections.Generic.Dictionary[string,scriptblock]]::new()
foreach ($name in @('Assert-SameRect','Assert-OccupiedTaskbarRefusal')) {
    $definition=@($ast.FindAll({param($node)$node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name},$true))
    if ($definition.Count -ne 1) { throw "Missing actual observer helper: $name" }
    . ([scriptblock]::Create($definition[0].Extent.Text))
    $functions[$name]=(Get-Command $name -CommandType Function).ScriptBlock
}
$main=Get-Content -LiteralPath (Join-Path $CapturedRun 'taskbar-smoke.json') -Raw -Encoding UTF8 | ConvertFrom-Json -AsHashtable
$occupied=Get-Content -LiteralPath (Join-Path $CapturedRun 'taskbar-smoke.occupied.json') -Raw -Encoding UTF8 | ConvertFrom-Json -AsHashtable
$mainLog=Get-Content -LiteralPath (Join-Path $CapturedRun 'data/logs/desktop-1792947439072-31296-0_rCURRENT.log') -Raw -Encoding UTF8
if ($main.failure -ne 'Geometry changed at left' -or $occupied.failure -ne 'Geometry changed at left' -or $occupied.reservation_surface_before.left -ne 372 -or $mainLog -notmatch 'operation=reconcile[^\r\n]*right: 371, bottom: 1600') { throw 'Expected preserved run02 evidence differs' }
# Run02 did not record the failed actual After rectangle. This explicitly controlled
# replay uses the separately logged 371px owned-view layout as a possible transition,
# not as a reconstruction of that missing observation or proof of causality.
$state=[pscustomobject]@{before=$occupied.reservation_surface_before;root=$occupied.taskbar;diagnostic=$occupied.desktop_details;left=372;events=[Collections.Generic.List[string]]::new()}
$functions['Get-StableInitialGeometry']={param($Parent,$Surface,$View,$Observations,$Deadline,$Backend,$Root,$Ranking)$StartupReplay.events.Add('geometry');[ordered]@{bridge_left=$StartupReplay.left}}
$functions['Wait-OwnedNumericSamples']={param($Process,$Controller,$View,$Parent,$Deadline,$Trace)$StartupReplay.events.Add('numeric');$StartupReplay.left=371;return ,@('controlled-ready-1','controlled-ready-2','controlled-ready-3')}
$recursiveProbe={param($Executable,$Report,[switch]$ExpectOccupied)
    $StartupReplay.events.Add('occupied')
    $before=$StartupReplay.before.Clone();$before.left=$StartupReplay.left
    $StartupReplay.left=371
    $after=$before.Clone();$after.left=$StartupReplay.left
    Assert-OccupiedTaskbarRefusal 'native11' $StartupReplay.root $before $after ([IntPtr]::Zero) $StartupReplay.diagnostic 0
}
$variables=[Collections.Generic.List[Management.Automation.PSVariable]]::new()
$inputs=@{StartupReplay=$state;ControlledOccupiedProbe=$recursiveProbe;occupiedArguments=@{ExpectOccupied=$true};parent=[IntPtr]65810;surface=[IntPtr]66182;view=[IntPtr]526998;root=[IntPtr]65810;ranking=[IntPtr]::Zero;record=@{initial_geometry_observations=[Collections.Generic.List[object]]::new()};deadline=[DateTime]::UtcNow.AddSeconds(10);hostState=@{backend='native11'};appProcess=@{Id=31296};controller=[IntPtr]461778;startupTrace=[Collections.Generic.List[object]]::new()}
foreach ($key in $inputs.Keys) { $variables.Add([Management.Automation.PSVariable]::new($key,$inputs[$key])) }
# Substitute only the external recursive-process boundary; execute the actual command order.
foreach ($call in $calls) { [void]([scriptblock]::Create($call.Extent.Text.Replace('$PSCommandPath','$ControlledOccupiedProbe')).InvokeWithContext($functions,$variables,@())) }
if (($state.events -join ',') -ne 'numeric,geometry,occupied') { throw "Startup readiness did not precede baseline/occupied transaction: $($state.events -join ',')" }
Write-Output 'PASS: actual startup command order with captured run02 input and controlled372-to371 transition; missing real After remains unknown; no app/desktop execution'
