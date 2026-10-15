param(
    [Parameter(Mandatory)][string]$Probe,
    [Parameter(Mandatory)][string]$OutputRoot,
    [Parameter(Mandatory)][string]$ProbeArchiveManifest
)
$ErrorActionPreference = 'Stop'
$probePath = (Resolve-Path -LiteralPath $Probe).Path
$archiveManifest = (Resolve-Path -LiteralPath $ProbeArchiveManifest).Path
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh, disposable output directory' }
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$root = (Resolve-Path -LiteralPath $OutputRoot).Path
$elevated = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if ($elevated) { throw 'Run the controlled validation from an ordinary, non-elevated shell' }
$runs = @()
foreach ($mode in @('normal', 'panic', 'native', 'dump-failure')) {
    $directory = Join-Path $root $mode
    $stdout = Join-Path $root "$mode.stdout.txt"
    $stderr = Join-Path $root "$mode.stderr.txt"
    $start = [Diagnostics.ProcessStartInfo]::new($probePath)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.ArgumentList.Add($mode)
    $start.ArgumentList.Add($directory)
    $child = [Diagnostics.Process]::Start($start)
    $pidRecorded = $child.Id
    $outTask = $child.StandardOutput.ReadToEndAsync()
    $errTask = $child.StandardError.ReadToEndAsync()
    if (-not $child.WaitForExit(30000)) {
        $child.Kill()
        $child.WaitForExit()
        throw "Only the owned probe PID $pidRecorded was terminated after timeout"
    }
    $outTask.Result | Set-Content -LiteralPath $stdout -Encoding UTF8
    $errTask.Result | Set-Content -LiteralPath $stderr -Encoding UTF8
    $exitCode = $child.ExitCode
    $child.Dispose()
    if (($mode -eq 'normal') -ne ($exitCode -eq 0)) { throw "Unexpected exit for $mode : $exitCode" }
    $records = @(Get-ChildItem -LiteralPath $directory -Filter 'event.txt' -File -Recurse)
    if ($mode -eq 'normal') {
        if ($records.Count -ne 0) { throw 'Normal run created a false crash record' }
        $runs += [ordered]@{mode=$mode; pid=$pidRecorded; exit=$exitCode; artifacts=0}
        continue
    }
    if ($records.Count -ne 1) { throw "Expected one event for $mode" }
    $fields = @{}
    foreach ($line in Get-Content -LiteralPath $records[0].FullName -Encoding UTF8) {
        $parts = $line -split '=', 2
        if ($parts.Count -eq 2) { $fields[$parts[0]] = $parts[1] }
    }
    if ([int]$fields.pid -ne $pidRecorded) { throw 'Recorded PID mismatch' }
    $expectedKind = if ($mode -eq 'native') { 'native_exception' } else { 'rust_panic' }
    if ($fields.kind -ne $expectedKind) { throw 'Wrong event classification' }
    if ($mode -eq 'dump-failure') {
        if ($fields.dump_status -ne 'failed' -or $fields.failure_stage -ne 'create' -or $fields.failure -notmatch 'os_error=Some\(\d+\)') { throw 'Real dump failure was not recorded' }
    } else {
        if ($fields.dump_status -ne 'written') { throw 'Dump not written' }
        $dump = Join-Path (Join-Path $directory 'dumps') "$($fields.event_id).dmp"
        $inspectArgs = @('-X', 'utf8', (Join-Path $PSScriptRoot 'inspect-dump.py'), $dump, $archiveManifest)
        if ($mode -eq 'native') { $inspectArgs += @('--exception-code', '0xE0420001', '--thread', $fields.tid) }
        $validation = (& python @inspectArgs | Out-String)
        if ($LASTEXITCODE -ne 0) { throw "Dump structure or symbols failed for $mode" }
        $validation | Set-Content -LiteralPath (Join-Path $root "$mode.dump-validation.json") -Encoding UTF8
    }
    $runs += [ordered]@{mode=$mode; pid=$pidRecorded; exit=$exitCode; record=$records[0].FullName; event=$fields.event_id; run=$fields.run_id; build=$fields.build_id; dump_status=$fields.dump_status; failure=$fields.failure}
}
$hashesBefore = @(Get-ChildItem -LiteralPath (Join-Path $root 'panic'), (Join-Path $root 'native') -Recurse -File | Get-FileHash -Algorithm SHA256 | Select-Object Path, Hash)
# A later healthy run uses the same diagnostics root and must not alter prior artifacts.
$laterStart = [Diagnostics.ProcessStartInfo]::new($probePath)
$laterStart.UseShellExecute = $false
$laterStart.CreateNoWindow = $true
$laterStart.ArgumentList.Add('normal')
$laterStart.ArgumentList.Add((Join-Path $root 'panic'))
$later = [Diagnostics.Process]::Start($laterStart)
if (-not $later.WaitForExit(30000)) {
    $later.Kill()
    $later.WaitForExit()
    throw 'Owned later normal probe timed out'
}
if ($later.ExitCode -ne 0) { throw 'Later normal run failed' }
$later.Dispose()
$hashesAfter = @(Get-ChildItem -LiteralPath (Join-Path $root 'panic'), (Join-Path $root 'native') -Recurse -File | Get-FileHash -Algorithm SHA256 | Select-Object Path, Hash)
if (Compare-Object $hashesBefore $hashesAfter -Property Path, Hash) { throw 'Later run changed preserved artifacts' }
[ordered]@{ elevated=$elevated; executable=$probePath; executable_sha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $probePath).Hash; runs=$runs; preserved_hashes=$hashesAfter } |
    ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $root 'results.json') -Encoding UTF8
Write-Output (Join-Path $root 'results.json')
