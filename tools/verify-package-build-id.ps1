param(
    [Parameter(Mandatory)][string]$OutputRoot,
    [Parameter(Mandatory)][string]$DesktopExecutable,
    [Parameter(Mandatory)][string]$ServiceExecutable,
    [Parameter(Mandatory)][string]$CompilerOutput,
    [Parameter(Mandatory)][string]$CapturedCargoMessages,
    [Parameter(Mandatory)][string]$ExpectedCommit,
    [Parameter(Mandatory)][string]$ExpectedVersion
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/package-build-id.ps1"
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh feedback directory' }
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$prefix = 'cargo:rustc-env=TRAFFICMONITOR_BUILD_ID='
$authority = @(Get-Content -LiteralPath $CompilerOutput -Encoding UTF8 | Where-Object { $_.StartsWith($prefix) })
if ($authority.Count -ne 1) { throw 'Expected one saved compiler-output authority' }
$expectedId = $authority[0].Substring($prefix.Length)
$captured = @(Get-Content -LiteralPath $CapturedCargoMessages -Encoding UTF8 | ForEach-Object { $_ | ConvertFrom-Json })
$packageIds = @($captured | Where-Object { $_.reason -ceq 'compiler-artifact' -and $_.target.name -ceq 'traffic_monitor_core' } | ForEach-Object package_id | Select-Object -Unique)
if ($packageIds.Count -ne 1) { throw 'Expected one shared core identity package in the real captured Cargo messages' }
$packageId = $packageIds[0]
$shapes = @($captured | Where-Object { $_.reason -ceq 'build-script-executed' -and $_.package_id -ceq $packageId })
if ($shapes.Count -ne 1) { throw 'Expected one real Cargo build-script message shape' }
# Honest adapted fixture: JSON shape comes from the recorded dev build; the release ID comes
# only from its separately saved build-script output. No release Cargo JSON was captured.
$shape = $shapes[0] | ConvertTo-Json -Depth 10 | ConvertFrom-Json
$shape.env = ,@('TRAFFICMONITOR_BUILD_ID',$expectedId)
$results = [Collections.Generic.List[object]]::new()
function Check-Identity([string]$Name,$Event,[bool]$Reject,[string]$Commit=$ExpectedCommit,[string]$Version=$ExpectedVersion,[string[]]$Executables=@($DesktopExecutable,$ServiceExecutable)) {
    $path = Join-Path $OutputRoot "$Name.jsonl"
    @($Event) | ForEach-Object { $_ | ConvertTo-Json -Depth 10 -Compress } | Set-Content -LiteralPath $path -Encoding UTF8
    $errorText = $null; $actual = $null
    try { $actual = Get-PackageBuildId -CargoMessages $path -PackageId $packageId -PackageVersion $Version -Commit $Commit -Executables $Executables }
    catch { $errorText = $_.Exception.Message }
    if (($Reject -and -not $errorText) -or (-not $Reject -and ($errorText -or $actual -cne $expectedId))) { throw "Unexpected identity result for ${Name}: $errorText / $actual" }
    $results.Add([ordered]@{name=$Name;expected_rejection=$Reject;returned_id=$actual;error=$errorText})
}
Check-Identity 'real-frozen-release-files' $shape $false
$missing = $shape | ConvertTo-Json -Depth 10 | ConvertFrom-Json; $missing.env = @()
Check-Identity 'missing-authority' $missing $true
$foreign = $shape | ConvertTo-Json -Depth 10 | ConvertFrom-Json; $foreign.package_id = 'foreign-package'
Check-Identity 'wrong-package-authority' $foreign $true
Check-Identity 'foreign-authority-ignored' @($foreign,$shape) $false
Check-Identity 'duplicate-root-events' @($shape,$shape) $true
$duplicate = $shape | ConvertTo-Json -Depth 10 | ConvertFrom-Json; $duplicate.env += ,@('TRAFFICMONITOR_BUILD_ID',$expectedId)
Check-Identity 'ambiguous-authority' $duplicate $true
Check-Identity 'wrong-source' $shape $true -Commit ('0'*40)
Check-Identity 'wrong-version' $shape $true -Version '99.0.0'
$absent = Join-Path $OutputRoot 'no-build-id.bin'
[IO.File]::WriteAllBytes($absent,[Text.Encoding]::ASCII.GetBytes('no compiler build identity'))
Check-Identity 'missing-desktop-id' $shape $true -Executables @($absent,$ServiceExecutable)
Check-Identity 'missing-service-id' $shape $true -Executables @($DesktopExecutable,$absent)
function Check-FeatureIdentities([string]$Name,$Events,[bool]$Reject) {
    $paths = @(for ($index = 0; $index -lt $Events.Count; $index++) {
        $path = Join-Path $OutputRoot "$Name-$index.jsonl"
        $Events[$index] | ConvertTo-Json -Depth 10 -Compress | Set-Content -LiteralPath $path -Encoding UTF8
        $path
    })
    $errorText = $null; $actual = $null
    try { $actual = Get-PackageBuildId -CargoMessages $paths -PackageId $packageId -PackageVersion $ExpectedVersion -Commit $ExpectedCommit -Executables @($DesktopExecutable,$ServiceExecutable) }
    catch { $errorText = $_.Exception.Message }
    if (($Reject -and -not $errorText) -or (-not $Reject -and ($errorText -or $actual -cne $expectedId))) { throw "Unexpected feature identity result for $($Name): $errorText / $actual" }
    $results.Add([ordered]@{name=$Name;expected_rejection=$Reject;returned_id=$actual;error=$errorText})
}
Check-FeatureIdentities 'matching-desktop-and-service-builds' @($shape,$shape) $false
$different = $shape | ConvertTo-Json -Depth 10 | ConvertFrom-Json
$different.env = ,@('TRAFFICMONITOR_BUILD_ID',"$($expectedId)1")
Check-FeatureIdentities 'different-desktop-and-service-builds' @($shape,$different) $true
Check-FeatureIdentities 'missing-service-build-authority' @($shape,$missing) $true
$inputs = @(foreach ($path in @($DesktopExecutable,$ServiceExecutable,$CompilerOutput,$CapturedCargoMessages)) {[ordered]@{path=$path;bytes=(Get-Item -LiteralPath $path).Length;sha256=(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash}})
[ordered]@{result='passed';fixture='Adapted real dev-Cargo JSON shape plus separately saved release build-script authority; actual frozen release product bytes';expected_id=$expectedId;expected_commit=$ExpectedCommit;expected_version=$ExpectedVersion;package_id=$packageId;inputs=$inputs;cases=$results.ToArray();cargo_or_product_execution_performed=$false} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputRoot 'results.json') -Encoding UTF8
Write-Output (Join-Path $OutputRoot 'results.json')
