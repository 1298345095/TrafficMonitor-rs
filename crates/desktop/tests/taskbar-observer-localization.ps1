param([string]$CapturedReport = '', [string]$CapturedMemoryReport = '')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tokens = $null; $errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../../../scripts/smoke-taskbar.ps1'), [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw 'Observer parse failed' }
foreach ($name in @('Get-DiagnosticLogPath', 'Assert-IndependentDataRoot', 'Get-MemoryBracketState')) {
    $definition = @($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name }, $true))
    if ($definition.Count -ne 1) { throw "Missing actual observer function: $name" }
    . ([scriptblock]::Create($definition[0].Extent.Text))
}
if ($CapturedReport) {
    $captured = Get-Content -LiteralPath $CapturedReport -Raw -Encoding UTF8 | ConvertFrom-Json
    $root = [IO.Path]::GetFullPath((Join-Path (Split-Path $CapturedReport) 'data'))
    Assert-IndependentDataRoot $captured.desktop_details $root
}
if ($CapturedMemoryReport) {
    $capturedMemory = Get-Content -LiteralPath $CapturedMemoryReport -Raw -Encoding UTF8 | ConvertFrom-Json
    Assert-IndependentDataRoot $capturedMemory.desktop_details ([IO.Path]::GetFullPath((Join-Path (Split-Path $CapturedMemoryReport) 'data')))
    $brackets = @($capturedMemory.startup_observations | Where-Object { $_.PSObject.Properties.Name -contains 'bracket' })
    $phases = @($brackets | ForEach-Object { Get-MemoryBracketState $_.bracket })
    if ($brackets.Count -ne 145 -or @($phases | Where-Object { $_ -eq 'matched_numeric' }).Count -ne 142 -or @($phases | Where-Object { $_ -eq 'await_numeric' }).Count -ne 1 -or @($phases | Where-Object { $_ -eq 'read_race' }).Count -ne 2) { throw 'Captured run02 brackets must classify as 142 matching numeric, one sampling and two races' }
    $mismatch = @{}; foreach ($property in $brackets[-1].bracket.PSObject.Properties) { $mismatch[$property.Name] = $property.Value }
    $mismatch.view_before = $mismatch.view_before.Replace('Memory 38 %', 'Memory 37 %')
    $mismatch.view_after = $mismatch.view_after.Replace('Memory 38 %', 'Memory 37 %')
    $rejected = $false
    try { [void](Get-MemoryBracketState $mismatch) } catch { $rejected = $_.Exception.Message -like '*Stable numeric memory mismatch*' }
    if (-not $rejected) { throw 'Captured full taskbar numeric mismatch accepted' }
    Write-Output 'PASS: run02 current-log guard, all 145 captured full brackets (142 numeric / 1 sampling / 2 races) and captured full-row mismatch'
}
foreach ($prefix in @('Current log: ', '本次日志：')) {
    Assert-IndependentDataRoot ($prefix + 'E:/private/store/logs/owned.log') 'E:\private\store'
    if ((Get-DiagnosticLogPath ($prefix + 'E:/private/store/logs/owned.log')) -cne 'E:\private\store\logs\owned.log') { throw 'Final log extraction changed the owned path' }
    foreach ($bad in @(
        ($prefix + 'E:/private/store-other/logs/other.log'),
        ($prefix + 'E:/private/store/../outside.log'),
        ($prefix + 'logs/relative.log'),
        ($prefix + "E:/private/store/a`n" + $prefix + 'E:/private/store/b'),
        "Current log: E:/private/store/a`n本次日志：E:/private/store/b",
        'missing')) {
        $rejected = $false
        try { Assert-IndependentDataRoot $bad 'E:\private\store' } catch { $rejected = $true }
        if (-not $rejected) { throw "Invalid independent root accepted: $bad" }
    }
}
foreach ($locale in @(@{desktop='Memory: ';view='Memory '}, @{desktop='内存：';view='内存 '})) {
    foreach ($case in @(
        @{name='numeric';d1='16384 MiB / 32768 MiB (50%)';v1='50%';v2='50%';d2='16384 MiB / 32768 MiB (50%)';expected='matched_numeric'},
        @{name='numeric_spaced';d1='16384 MiB / 32768 MiB (50%)';v1='50 %';v2='50 %';d2='16384 MiB / 32768 MiB (50%)';expected='matched_numeric'},
        @{name='sampling';d1='sampling…';v1='Unavailable';v2='Unavailable';d2='sampling…';expected='await_numeric'},
        @{name='desktop_race';d1='(50%)';v1='51%';v2='51%';d2='(51%)';expected='read_race'},
        @{name='view_race';d1='(50%)';v1='50%';v2='51%';d2='(50%)';expected='read_race'})) {
        $phase = Get-MemoryBracketState @{desktop_before=$locale.desktop+$case.d1;view_before=$locale.view+$case.v1;view_after=$locale.view+$case.v2;desktop_after=$locale.desktop+$case.d2}
        if ($phase -ne $case.expected) { throw "Bracket classification failed: $($locale.view) $($case.name): $phase" }
    }
    foreach ($percent in @('49%', '49 %')) {
        $rejected = $false
        try { [void](Get-MemoryBracketState @{desktop_before=$locale.desktop+'(50%)';view_before=$locale.view+$percent;view_after=$locale.view+$percent;desktop_after=$locale.desktop+'(50%)'}) }
        catch { $rejected = $_.Exception.Message -like '*Stable numeric memory mismatch*' }
        if (-not $rejected) { throw "Stable numeric mismatch accepted: $($locale.view)$percent" }
    }
}
Write-Output 'PASS: 16 bilingual path/extraction checks, 14 numeric/race/mismatch checks; optional captured diagnostic replays'
