param(
    [Parameter(Mandatory)][string]$OutputRoot,
    [Parameter(Mandatory)][string]$TargetDirectory,
    [string]$ReadObj = 'D:/LLVM/bin/llvm-readobj.exe',
    [string]$PdbUtil = 'D:/LLVM/bin/llvm-pdbutil.exe'
)
$ErrorActionPreference = 'Stop'
$sourceRoot = Split-Path $PSScriptRoot -Parent
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh package output directory' }
if (-not [IO.Path]::IsPathRooted($OutputRoot) -or -not [IO.Path]::IsPathRooted($TargetDirectory)) { throw 'Output and target directories must be absolute' }
Push-Location $sourceRoot
$previousTarget = $env:CARGO_TARGET_DIR
$previousFlags = $env:RUSTFLAGS
$previousEncodedFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $sourceState = & git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -ne 0 -or $sourceState) { throw 'Package only a clean committed source tree' }
    $commit = (& git rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify source commit' }
    $tree = (& git rev-parse 'HEAD^{tree}').Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify source tree' }
    New-Item -ItemType Directory -Path $OutputRoot | Out-Null
    $output = (Resolve-Path -LiteralPath $OutputRoot).Path
    $env:CARGO_TARGET_DIR = $TargetDirectory
    # The ZIP must run on Windows without a separate Visual C++ Redistributable install.
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    $env:CARGO_ENCODED_RUSTFLAGS = $null
    & cargo build --locked --offline --release --bins --target x86_64-pc-windows-msvc *> (Join-Path $output 'build.log')
    if ($LASTEXITCODE -ne 0) { throw "Release build failed: $output/build.log" }
    $release = Join-Path $TargetDirectory 'x86_64-pc-windows-msvc/release'
    $buildIds = foreach ($name in @('TrafficMonitor-rs', 'traffic-monitor-service')) {
        $bytes = [IO.File]::ReadAllBytes((Join-Path $release "$name.exe"))
        $ids = @([regex]::Matches([Text.Encoding]::ASCII.GetString($bytes), '\d+\.\d+\.\d+-[a-f0-9]{12}-\d{13,}') | ForEach-Object { $_.Value } | Sort-Object -Unique)
        if ($ids.Count -ne 1 -or -not $ids[0].Contains("-$($commit.Substring(0,12))-")) { throw "Missing or stale build identity in $name.exe" }
        $ids[0]
    }
    if ($buildIds[0] -ne $buildIds[1]) { throw 'Product binary build identities differ' }
    $buildId = $buildIds[0]
    $package = Join-Path $output "TrafficMonitor-rs-$buildId-windows-x64"
    New-Item -ItemType Directory -Path $package | Out-Null
    foreach ($entry in @(@{name='TrafficMonitor-rs'; role='desktop'}, @{name='traffic-monitor-service'; role='service'})) {
        $pdbName = $entry.name.Replace('-', '_') + '.pdb'
        $archive = & "$PSScriptRoot/archive-symbols.ps1" -Executable (Join-Path $release "$($entry.name).exe") -Pdb (Join-Path $release $pdbName) -BuildId $buildId -Role $entry.role -DestinationRoot (Join-Path $output 'symbols') -ReadObj $ReadObj -PdbUtil $PdbUtil
        Copy-Item -LiteralPath (Join-Path $archive "$($entry.name).exe"), (Join-Path $archive $pdbName) -Destination $package
        $symbolDirectory = Join-Path $package "symbols/$($entry.role)"
        New-Item -ItemType Directory -Path $symbolDirectory -Force | Out-Null
        foreach ($file in @('manifest.json', 'exe-codeview.txt', 'pdb-summary.txt')) { Copy-Item -LiteralPath (Join-Path $archive $file) -Destination $symbolDirectory }
        # Supported Windows 10/11 machines provide these imports; no compiler or developer runtime is bundled.
        & $ReadObj --coff-imports (Join-Path $package "$($entry.name).exe") | Set-Content -LiteralPath (Join-Path $output "$($entry.role)-imports.txt") -Encoding UTF8
        if ($LASTEXITCODE -ne 0) { throw 'Cannot inspect executable dependencies' }
        if (Select-String -LiteralPath (Join-Path $output "$($entry.role)-imports.txt") -Pattern 'Name: (VCRUNTIME|MSVCP|CONCRT)' -Quiet) { throw 'Executable requires an unbundled Visual C++ runtime' }
    }
    Copy-Item -LiteralPath (Join-Path $sourceRoot 'docs/testing/zip-maintenance.md') -Destination (Join-Path $package 'README.md')
    $inventory = @(Get-ChildItem -LiteralPath $package -File -Recurse | Sort-Object FullName | ForEach-Object {
        [ordered]@{ name = [IO.Path]::GetRelativePath($package, $_.FullName).Replace('\', '/'); bytes = $_.Length; sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash }
    })
    [ordered]@{ schema = 1; version = ($buildId -split '-')[0]; build_id = $buildId; source_commit = $commit; source_tree = $tree; source_clean = $true; target = 'x86_64-pc-windows-msvc'; profile = 'release'; rustflags = $env:RUSTFLAGS; rustc = (& rustc --version | Out-String).Trim(); built_utc = [DateTime]::UtcNow.ToString('o'); files = $inventory } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $package 'PACKAGE.json') -Encoding UTF8
    if ((& git status --porcelain --untracked-files=normal) -or (& git rev-parse HEAD).Trim() -ne $commit) { throw 'Source changed during packaging' }
    $zip = "$package.zip"
    Compress-Archive -Path (Join-Path $package '*') -DestinationPath $zip -CompressionLevel Optimal
    $verification = & "$PSScriptRoot/verify-package.ps1" -Zip $zip -ExtractionDirectory (Join-Path $output 'clean-extraction')
    $verification | Set-Content -LiteralPath (Join-Path $output 'extraction-verification.json') -Encoding UTF8
    $inventory += [ordered]@{ name = 'PACKAGE.json'; bytes = (Get-Item -LiteralPath (Join-Path $package 'PACKAGE.json')).Length; sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $package 'PACKAGE.json')).Hash }
    [ordered]@{ source_commit = $commit; build_id = $buildId; zip = $zip; zip_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash; files = $inventory } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $output 'receipt.json') -Encoding UTF8
    Write-Output (Join-Path $output 'receipt.json')
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:RUSTFLAGS = $previousFlags
    $env:CARGO_ENCODED_RUSTFLAGS = $previousEncodedFlags
    Pop-Location
}
