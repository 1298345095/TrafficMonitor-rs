param([string]$CapturedReport = '')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tokens = $null; $errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../scripts/smoke-taskbar.ps1'), [ref]$tokens, [ref]$errors)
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
        @{name='sampling';d1='sampling…';v1='Unavailable';v2='Unavailable';d2='sampling…';expected='await_numeric'},
        @{name='desktop_race';d1='(50%)';v1='51%';v2='51%';d2='(51%)';expected='read_race'},
        @{name='view_race';d1='(50%)';v1='50%';v2='51%';d2='(50%)';expected='read_race'})) {
        $phase = Get-MemoryBracketState @{desktop_before=$locale.desktop+$case.d1;view_before=$locale.view+$case.v1;view_after=$locale.view+$case.v2;desktop_after=$locale.desktop+$case.d2}
        if ($phase -ne $case.expected) { throw "Bracket classification failed: $($locale.view) $($case.name): $phase" }
    }
    $rejected = $false
    try { [void](Get-MemoryBracketState @{desktop_before=$locale.desktop+'(50%)';view_before=$locale.view+'49%';view_after=$locale.view+'49%';desktop_after=$locale.desktop+'(50%)'}) }
    catch { $rejected = $_.Exception.Message -like '*Stable numeric memory mismatch*' }
    if (-not $rejected) { throw "Stable numeric mismatch accepted: $($locale.view)" }
}
Write-Output 'PASS: 16 bilingual path/extraction checks, 10 numeric/race/mismatch checks; optional captured diagnostic replay'
