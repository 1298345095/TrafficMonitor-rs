param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Pdb,
    [Parameter(Mandatory)][string]$BuildId,
    [ValidateSet('desktop', 'service', 'probe')][string]$Role = 'desktop',
    [ValidateSet('release', 'debug')][string]$Profile = 'release',
    [string]$DestinationRoot = 'symbols',
    [string]$ReadObj = 'D:/LLVM/bin/llvm-readobj.exe',
    [string]$PdbUtil = 'D:/LLVM/bin/llvm-pdbutil.exe'
)
$ErrorActionPreference = 'Stop'
if ($BuildId -notmatch '^[A-Za-z0-9_.-]+$') { throw 'Invalid build ID' }
$exePath = (Resolve-Path -LiteralPath $Executable).Path
$pdbPath = (Resolve-Path -LiteralPath $Pdb).Path
$destination = Join-Path (Join-Path $DestinationRoot $BuildId) $Role
if (Test-Path -LiteralPath $destination) { throw "Refusing to overwrite symbol archive: $destination" }
New-Item -ItemType Directory -Path $destination -Force | Out-Null
Copy-Item -LiteralPath $exePath, $pdbPath -Destination $destination
# Inspect the saved copies, so a concurrent rebuild cannot change an already checked pair.
$exePath = Join-Path $destination ([IO.Path]::GetFileName($exePath))
$pdbPath = Join-Path $destination ([IO.Path]::GetFileName($pdbPath))
$exeDebug = (& $ReadObj --coff-debug-directory $exePath | Out-String)
if ($LASTEXITCODE -ne 0) { throw 'Cannot inspect executable CodeView identity' }
if ($exeDebug -notmatch 'Format: COFF-x86-64') { throw 'Expected the supported x64 MSVC executable' }
$pdbDebug = (& $PdbUtil dump --summary $pdbPath | Out-String)
if ($LASTEXITCODE -ne 0) { throw 'Cannot inspect PDB identity' }
$exeGuid = [regex]::Match($exeDebug, 'PDBGUID: (\{[^}]+\})').Groups[1].Value.ToUpperInvariant()
$exeAge = [regex]::Match($exeDebug, 'PDBAge: (\d+)').Groups[1].Value
$pdbGuid = [regex]::Match($pdbDebug, 'GUID: (\{[^}]+\})').Groups[1].Value.ToUpperInvariant()
$pdbAge = [regex]::Match($pdbDebug, 'Age: (\d+)').Groups[1].Value
if (-not $exeGuid -or -not $exeAge -or $exeGuid -ne $pdbGuid -or $exeAge -ne $pdbAge) {
    throw "EXE/PDB identity mismatch: EXE=$exeGuid/$exeAge PDB=$pdbGuid/$pdbAge"
}
if (-not [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exePath)).Contains($BuildId)) {
    throw 'The supplied build ID is absent from the executable'
}
$manifest = [ordered]@{
    schema = 1
    build_id = $BuildId
    role = $Role
    target = 'x86_64-pc-windows-msvc'
    version = ($BuildId -split '-')[0]
    declared_profile = $Profile
    archive_rustc = (& rustc --version | Out-String).Trim()
    pdb_guid = $exeGuid
    pdb_age = [int]$exeAge
    files = @($exePath, $pdbPath | ForEach-Object {
        $archived = Join-Path $destination ([IO.Path]::GetFileName($_))
        [ordered]@{ name = [IO.Path]::GetFileName($_); sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $archived).Hash }
    })
}
$manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $destination 'manifest.json') -Encoding UTF8
$exeDebug | Set-Content -LiteralPath (Join-Path $destination 'exe-codeview.txt') -Encoding UTF8
$pdbDebug | Set-Content -LiteralPath (Join-Path $destination 'pdb-summary.txt') -Encoding UTF8
Write-Output ((Resolve-Path -LiteralPath $destination).Path)
