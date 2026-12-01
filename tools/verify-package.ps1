param(
    [Parameter(Mandatory)][string]$Zip,
    [Parameter(Mandatory)][string]$ExtractionDirectory
)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $ExtractionDirectory) { throw 'Use a fresh clean extraction directory' }
Expand-Archive -LiteralPath $Zip -DestinationPath $ExtractionDirectory
$root = (Resolve-Path -LiteralPath $ExtractionDirectory).Path
$manifest = Get-Content -Raw -LiteralPath (Join-Path $root 'PACKAGE.json') | ConvertFrom-Json
if ($manifest.schema -ne 1 -or $manifest.target -ne 'x86_64-pc-windows-msvc') { throw 'Unsupported package manifest' }
if (Test-Path -LiteralPath (Join-Path $root 'RUNTIME.txt')) {
    foreach ($entry in (Get-Content -LiteralPath (Join-Path $root 'RUNTIME.txt') | Where-Object { $_.Trim() -and -not $_.StartsWith('#') })) {
        if (-not (Test-Path -LiteralPath (Join-Path $root $entry.Trim()))) { throw "Missing packaged WinUI runtime entry: $entry" }
    }
}
$actual = @(Get-ChildItem -LiteralPath $root -File -Recurse | ForEach-Object { [IO.Path]::GetRelativePath($root, $_.FullName).Replace('\', '/') } | Sort-Object)
$expected = @(@('PACKAGE.json') + @($manifest.files.name) | Sort-Object)
if (Compare-Object $actual $expected) { throw 'Package inventory differs from manifest' }
foreach ($file in $manifest.files) {
    if ($file.name -match '(^|/)\.\.(/|$)' -or [IO.Path]::IsPathRooted($file.name)) { throw 'Invalid manifest path' }
    $path = Join-Path $root $file.name
    if ((Get-Item -LiteralPath $path).Length -ne $file.bytes -or (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $file.sha256) { throw "Package hash mismatch: $($file.name)" }
}
if ($manifest.symbols_bundled -ne $false) {
    # Older packages carry PDBs; current application ZIPs retain their symbol archives externally.
    foreach ($role in @('desktop', 'service')) {
        $symbols = Get-Content -Raw -LiteralPath (Join-Path $root "symbols/$role/manifest.json") | ConvertFrom-Json
        if ($symbols.build_id -ne $manifest.build_id -or -not $symbols.pdb_guid -or $symbols.pdb_age -lt 1) { throw 'Invalid symbol identity' }
        foreach ($file in $symbols.files) {
            if ((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $root $file.name)).Hash -ne $file.sha256) { throw 'Symbol manifest does not identify packaged binary/PDB' }
        }
    }
}
[ordered]@{ verified_utc = [DateTime]::UtcNow.ToString('o'); extraction = $root; build_id = $manifest.build_id; source_commit = $manifest.source_commit; files_verified = $actual.Count; binary_launch_performed = $false } | ConvertTo-Json
