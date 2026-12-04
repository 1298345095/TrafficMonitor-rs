param(
    [Parameter(Mandatory)][string]$OutputRoot,
    [Parameter(Mandatory)][string]$TargetDirectory,
    [string]$ReadObj = 'D:/LLVM/bin/llvm-readobj.exe',
    [string]$PdbUtil = 'D:/LLVM/bin/llvm-pdbutil.exe',
    [switch]$SelfContained
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/package-build-id.ps1"
$sourceRoot = Split-Path $PSScriptRoot -Parent
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh package output directory' }
if (-not [IO.Path]::IsPathRooted($OutputRoot) -or -not [IO.Path]::IsPathRooted($TargetDirectory)) { throw 'Output and target directories must be absolute' }
Push-Location $sourceRoot
$previousTarget = $env:CARGO_TARGET_DIR
$previousBuildId = $env:TRAFFICMONITOR_PACKAGE_BUILD_ID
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
    & cargo metadata --locked --offline --no-deps --format-version 1 1> (Join-Path $output 'cargo-metadata.json') 2> (Join-Path $output 'metadata.log')
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify the root Cargo package; inspect metadata.log' }
    $metadata = Get-Content -LiteralPath (Join-Path $output 'cargo-metadata.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $productPackages = @{}
    foreach ($role in @('desktop','service','core')) {
        $manifest = [IO.Path]::GetFullPath((Join-Path $sourceRoot "crates/$role/Cargo.toml"))
        $matches = @($metadata.packages | Where-Object { [IO.Path]::GetFullPath($_.manifest_path) -eq $manifest })
        if ($matches.Count -ne 1) { throw "Expected one $role workspace package" }
        $productPackages[$role] = $matches[0]
    }
    $identityPackage = $productPackages['core']
    if (@($productPackages.Values | Where-Object { $_.version -cne $identityPackage.version }).Count) { throw 'Product workspace versions differ' }
    # Both feature builds receive one identity, independent of their build-script clocks.
    $env:TRAFFICMONITOR_PACKAGE_BUILD_ID = "$($identityPackage.version)-$($commit.Substring(0,12))-$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
    $commonArguments = @('build', '--locked', '--offline', '--release', '--target', 'x86_64-pc-windows-msvc', '--message-format=json')
    $desktopArguments = $commonArguments + @('--package', $productPackages['desktop'].name, '--bin', 'TrafficMonitor-rs')
    if ($SelfContained) { $desktopArguments += @('--features', 'self-contained') }
    & cargo @desktopArguments 1> (Join-Path $output 'desktop-build.jsonl') 2> (Join-Path $output 'desktop-build.log')
    if ($LASTEXITCODE -ne 0) { throw "Desktop release build failed: inspect $output/desktop-build.log" }
    $serviceArguments = $commonArguments + @('--package', $productPackages['service'].name, '--bin', 'traffic-monitor-service')
    & cargo @serviceArguments 1> (Join-Path $output 'service-build.jsonl') 2> (Join-Path $output 'service-build.log')
    if ($LASTEXITCODE -ne 0) { throw "Service release build failed: inspect $output/service-build.log" }
    & cargo @commonArguments --package traffic-monitor-taskbar-layout --lib 1> (Join-Path $output 'taskbar-layout-build.jsonl') 2> (Join-Path $output 'taskbar-layout-build.log')
    if ($LASTEXITCODE -ne 0) { throw "Taskbar layout DLL build failed: inspect $output/taskbar-layout-build.log" }
    $release = Join-Path $TargetDirectory 'x86_64-pc-windows-msvc/release'
    $productExecutables = @('TrafficMonitor-rs.exe','traffic-monitor-service.exe') | ForEach-Object { Join-Path $release $_ }
    $cargoMessages = @((Join-Path $output 'desktop-build.jsonl'), (Join-Path $output 'service-build.jsonl'))
    $buildId = Get-PackageBuildId -CargoMessages $cargoMessages -PackageId $identityPackage.id -PackageVersion $identityPackage.version -Commit $commit -Executables $productExecutables
    if ($buildId -cne $env:TRAFFICMONITOR_PACKAGE_BUILD_ID) { throw 'Compiler identity differs from this package invocation' }
    $deployment = if ($SelfContained) { 'self-contained' } else { 'framework-dependent' }
    $suffix = if ($SelfContained) { '-self-contained' } else { '' }
    $package = Join-Path $output "TrafficMonitor-rs-$buildId-windows-x64$suffix"
    New-Item -ItemType Directory -Path $package | Out-Null
    Copy-Item -LiteralPath (Join-Path $release 'traffic_monitor_taskbar_layout.dll') -Destination $package
    $symbolArchives = @()
    foreach ($entry in @(@{name='TrafficMonitor-rs'; role='desktop'}, @{name='traffic-monitor-service'; role='service'})) {
        $pdbName = $entry.name.Replace('-', '_') + '.pdb'
        $archive = & "$PSScriptRoot/archive-symbols.ps1" -Executable (Join-Path $release "$($entry.name).exe") -Pdb (Join-Path $release $pdbName) -BuildId $buildId -Role $entry.role -DestinationRoot (Join-Path $output 'symbols') -ReadObj $ReadObj -PdbUtil $PdbUtil
        Copy-Item -LiteralPath (Join-Path $archive "$($entry.name).exe") -Destination $package
        $symbolArchives += [ordered]@{ role = $entry.role; path = $archive; manifest_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $archive 'manifest.json')).Hash }
        # Retain each executable's direct DLL imports alongside the build receipt.
        & $ReadObj --coff-imports (Join-Path $package "$($entry.name).exe") | Set-Content -LiteralPath (Join-Path $output "$($entry.role)-imports.txt") -Encoding UTF8
        if ($LASTEXITCODE -ne 0) { throw 'Cannot inspect executable dependencies' }
    }
    if ($SelfContained) {
        # Copy only the pinned helper's private runtime, never arbitrary build-cache files.
        $runtimeEntries = @(Get-Content -LiteralPath (Join-Path $sourceRoot 'tools/reactor-runtime-files.txt') | Where-Object { $_.Trim() -and -not $_.StartsWith('#') })
        foreach ($entry in $runtimeEntries) {
            $runtimePath = Join-Path $release $entry.Trim()
            if (-not (Test-Path -LiteralPath $runtimePath)) { throw "Missing staged WinUI runtime entry: $entry" }
            Copy-Item -LiteralPath $runtimePath -Destination $package -Recurse
        }
        Copy-Item -LiteralPath (Join-Path $sourceRoot 'tools/reactor-runtime-files.txt') -Destination (Join-Path $package 'RUNTIME.txt')
    }
    Copy-Item -LiteralPath (Join-Path $sourceRoot 'skins') -Destination (Join-Path $package 'skins') -Recurse
    Copy-Item -LiteralPath (Join-Path $sourceRoot 'docs/testing/zip-maintenance.md') -Destination (Join-Path $package 'README.md')
    $inventory = @(Get-ChildItem -LiteralPath $package -File -Recurse | Sort-Object FullName | ForEach-Object {
        [ordered]@{ name = [IO.Path]::GetRelativePath($package, $_.FullName).Replace('\', '/'); bytes = $_.Length; sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash }
    })
    [ordered]@{ schema = 1; version = ($buildId -split '-')[0]; build_id = $buildId; source_commit = $commit; source_tree = $tree; source_clean = $true; target = 'x86_64-pc-windows-msvc'; profile = 'release'; deployment = $deployment; symbols_bundled = $false; rustflags = $env:RUSTFLAGS; cargo_encoded_rustflags = $env:CARGO_ENCODED_RUSTFLAGS; rustc = (& rustc --version | Out-String).Trim(); built_utc = [DateTime]::UtcNow.ToString('o'); files = $inventory } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $package 'PACKAGE.json') -Encoding UTF8
    if ((& git status --porcelain --untracked-files=normal) -or (& git rev-parse HEAD).Trim() -ne $commit) { throw 'Source changed during packaging' }
    $zip = "$package.zip"
    Compress-Archive -Path (Join-Path $package '*') -DestinationPath $zip -CompressionLevel Optimal
    $verification = & "$PSScriptRoot/verify-package.ps1" -Zip $zip -ExtractionDirectory (Join-Path $output 'clean-extraction')
    $verification | Set-Content -LiteralPath (Join-Path $output 'extraction-verification.json') -Encoding UTF8
    $inventory += [ordered]@{ name = 'PACKAGE.json'; bytes = (Get-Item -LiteralPath (Join-Path $package 'PACKAGE.json')).Length; sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $package 'PACKAGE.json')).Hash }
    [ordered]@{ source_commit = $commit; build_id = $buildId; deployment = $deployment; zip = $zip; zip_sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash; symbol_archives = $symbolArchives; files = $inventory } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $output 'receipt.json') -Encoding UTF8
    Write-Output (Join-Path $output 'receipt.json')
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:TRAFFICMONITOR_PACKAGE_BUILD_ID = $previousBuildId
    Pop-Location
}
