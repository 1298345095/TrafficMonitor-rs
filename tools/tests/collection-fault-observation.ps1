#Requires -Version 7.0
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$source = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../inject-collection-fault.ps1') -Raw -Encoding UTF8
$tokens = $null
$parseErrors = $null
$ast = [Management.Automation.Language.Parser]::ParseInput($source, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count -ne 0) { throw ($parseErrors | Out-String) }
$predicate = $ast.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Test-DirectOrphanObservation' }, $true)
if ($null -eq $predicate) { throw 'Missing direct orphan observation predicate at the actual fault observer seam.' }
. ([scriptblock]::Create($predicate.Extent.Text))
$native = [regex]::Match($source, "(?s)Add-Type -TypeDefinition @'\r?\n(?<code>.*?)\r?\n'@")
if (-not $native.Success) { throw 'Missing native declarations.' }
Add-Type -TypeDefinition $native.Groups['code'].Value
# Compiles declarations and exercises pure data functions only; no P/Invoke or timer is called.
[CollectionFaultNative]::ValidateLayout()
$owner = [pscustomobject]@{ pid = 38044; created = [ulong]134367149299739018; session_id = [ulong]1792241334606974100 }
$guid = [CollectionFaultNative]::ExpectedGuid($owner.session_id).ToString()
if ($guid -ne '6417ac99-168e-4709-af7f-bf3fdf2a7135') { throw 'GUID mapping differs from the actual Rust-owned session fixture.' }
$sample = @{ original_alive_before = $false; original_alive_after = $false; owner_before = $owner; owner_after = $owner; logger_error = 0; queried_guid = $guid; expected_guid = $guid }
if (-not (Test-DirectOrphanObservation $sample $owner)) { throw 'Pinned dead lifetime and unchanged owner with exact native GUID must qualify.' }
foreach ($field in @('original_alive_before', 'original_alive_after')) {
    $changed = $sample.Clone(); $changed[$field] = $true
    if (Test-DirectOrphanObservation $changed $owner) { throw "Live bracket falsely qualified: $field" }
    $changed[$field] = $null
    if (Test-DirectOrphanObservation $changed $owner) { throw "Unknown bracket falsely qualified: $field" }
}
foreach ($field in @('owner_before', 'owner_after')) {
    $changed = $sample.Clone(); $changed[$field] = [pscustomobject]@{ pid = 28496; created = $owner.created; session_id = $owner.session_id }
    if (Test-DirectOrphanObservation $changed $owner) { throw "Changed owner falsely qualified: $field" }
    $changed[$field] = $null
    if (Test-DirectOrphanObservation $changed $owner) { throw "Missing owner falsely qualified: $field" }
}
$changed = $sample.Clone(); $changed.logger_error = 5
if (Test-DirectOrphanObservation $changed $owner) { throw 'Failed native query falsely qualified.' }
$changed = $sample.Clone(); $changed.queried_guid = [guid]::Empty.ToString()
if (Test-DirectOrphanObservation $changed $owner) { throw 'Replacement/foreign GUID falsely qualified.' }
$changed.expected_guid = [guid]::Empty.ToString()
if (Test-DirectOrphanObservation $changed $owner) { throw 'Unverified expected-GUID metadata falsely qualified.' }
'PASS: parser/native declarations, Rust GUID fixture and direct-orphan positive/negative brackets; native calls/timers/faults not invoked.'
