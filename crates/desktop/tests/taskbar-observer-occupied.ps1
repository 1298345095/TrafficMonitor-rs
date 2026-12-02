param([Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$CoreRevision)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repository=Join-Path $PSScriptRoot '../../..'
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $repository 'scripts/smoke-taskbar.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'Observer parse failed' }
foreach ($name in @('Assert-SameRect','Assert-OccupiedTaskbarRefusal')) {
    $definition=@($ast.FindAll({param($node)$node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name},$true))
    if ($definition.Count -ne 1) { throw "Missing observer refusal policy: $name" }
    . ([scriptblock]::Create($definition[0].Extent.Text))
}
# Replay the actual immutable public-core diagnostic contract, not a synthetic error regex:
# native_lease.rs discover -> TaskbarDisplay::attach -> desktop.rs startup diagnostic + locale.
$nativeSource=(& git -C $repository show "${CoreRevision}:src/taskbar/native_lease.rs") -join "`n"
if ($LASTEXITCODE -ne 0) { throw 'Immutable native source not available' }
$desktopSource=(& git -C $repository show "${CoreRevision}:src/desktop.rs") -join "`n"
if ($LASTEXITCODE -ne 0) { throw 'Immutable desktop source not available' }
$nativeError=[regex]::Match($nativeSource,'"(native taskbar requires an unreserved (?:(?:primary )?horizontal full-root bridge|full-root bridge with a clear axis))"')
if (-not $nativeError.Success) { throw 'Reviewed public native refusal propagation changed' }
if ($desktopSource.Contains('localization::format("ui.not_attached", &[&error])')) {
    $englishSource=(& git -C $repository show "${CoreRevision}:locales/en-US.json") -join "`n"
    if ($LASTEXITCODE -ne 0) { throw 'Immutable rust-i18n resource not available' }
    $english=$englishSource | ConvertFrom-Json -AsHashtable
    $diagnosticId='ui.diagnostics_detailed_debugging_is_off_by_default_data_folder_current_log_each_log_is_lim'
    if (-not $desktopSource.Contains($diagnosticId)) { throw 'Reviewed diagnostic message ID changed' }
    $englishTemplate=@($english.GetEnumerator() | Where-Object { $_.Key -eq $diagnosticId })
    $notAttached=$english['ui.not_attached']
    $taskbarArgument='%{arg3}';$errorArgument='%{arg0}'
} else {
    if (-not $desktopSource.Contains('localization::format("未附着：{0}", &[&error])') -or -not $desktopSource.Contains('任务栏：{3}')) { throw 'Reviewed public native refusal propagation changed' }
    $englishSource=(& git -C $repository show "${CoreRevision}:src/localization/english.json") -join "`n"
    if ($LASTEXITCODE -ne 0) { throw 'Immutable legacy localization source not available' }
    $english=($englishSource | ConvertFrom-Json -AsHashtable).entries
    $englishTemplate=@($english.GetEnumerator() | Where-Object { $_.Key.EndsWith('任务栏：{3}') })
    $notAttached=$english['未附着：{0}']
    $taskbarArgument='{3}';$errorArgument='{0}'
}
if ($englishTemplate.Count -ne 1) { throw 'Public English taskbar diagnostic template missing' }
$englishLine=($englishTemplate[0].Value -split "`r?`n")[-1]
$coreError=$nativeError.Groups[1].Value
$diagnostics=@("任务栏：未附着：$coreError",$englishLine.Replace($taskbarArgument,$notAttached.Replace($errorArgument,$coreError)))
$root=@{hwnd=65810;pid=12972;dpi=144;left=0;top=1528;right=2560;bottom=1600}
$before=@{hwnd=66182;pid=12972;dpi=144;left=96;top=1528;right=2560;bottom=1600}
foreach ($diagnostic in $diagnostics) { Assert-OccupiedTaskbarRefusal 'native11' $root $before $before.Clone() ([IntPtr]::Zero) ("Other diagnostic text`r`n"+$diagnostic) }
# Exact historical/current sentences are supported; other wording remains a refusal-test failure.
foreach ($knownError in @('native taskbar requires an unreserved primary horizontal full-root bridge','native taskbar requires an unreserved horizontal full-root bridge','native taskbar requires an unreserved full-root bridge with a clear axis')) {
    foreach ($diagnostic in @("任务栏：未附着：$knownError",$englishLine.Replace($taskbarArgument,$notAttached.Replace($errorArgument,$knownError)))) {
        Assert-OccupiedTaskbarRefusal 'native11' $root $before $before.Clone() ([IntPtr]::Zero) $diagnostic
    }
}
foreach ($case in @('owned-view','nested-owned-view','surface-changed','unreserved','wrong-shell-pid','different-surface','wrong-dpi','wrong-root-shape','unrelated-error','error-outside-taskbar-line','unknown-error-variant','refusal-suffix')) {
    $r=$root.Clone();$b=$before.Clone();$a=$before.Clone();$view=[IntPtr]::Zero;$count=0;$text=$diagnostics[1]
    switch ($case) {
        'owned-view' {$view=[IntPtr]70001}
        'nested-owned-view' {$count=1}
        'surface-changed' {$a.left=97}
        'unreserved' {$b.left=0;$a.left=0}
        'wrong-shell-pid' {$b.pid=999;$a.pid=999}
        'different-surface' {$a.hwnd=66183}
        'wrong-dpi' {$a.dpi=96}
        'wrong-root-shape' {$r.right=72;$b.right=72;$a.right=72}
        'unrelated-error' {$text='Taskbar: Not attached: native bridge allocation failed; occupied'}
        'error-outside-taskbar-line' {$text="Other diagnostic: $coreError`r`nTaskbar: Not attached: another error"}
        'unknown-error-variant' {$text='Taskbar: Not attached: native taskbar requires an unreserved secondary horizontal full-root bridge'}
        'refusal-suffix' {$text=$diagnostics[1]+'; another failure'}
    }
    $rejected=$false;try{Assert-OccupiedTaskbarRefusal 'native11' $r $b $a $view $text $count}catch{$rejected=$true}
    if (-not $rejected) { throw "Invalid native refusal evidence accepted: $case" }
}
Assert-OccupiedTaskbarRefusal 'classic' $root $before $before.Clone() ([IntPtr]::Zero) 'Taskbar: Not attached: taskbar occupied by another visible child'
$rejected=$false;try{Assert-OccupiedTaskbarRefusal 'classic' $root $before $before.Clone() ([IntPtr]::Zero) $diagnostics[1]}catch{$rejected=$true}
if (-not $rejected) { throw 'Native refusal was silently accepted for classic' }
Write-Output "PASS: public native refusal source/text replay $CoreRevision (Chinese/English, exact historical/current messages), pre-reserved96px geometry, 12 invalid evidence cases, classic occupied path; no actual app/smoke execution"
