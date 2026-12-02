param(
    [Parameter(Mandatory)][string]$OutputRoot,
    [Parameter(Mandatory)][string]$TargetDirectory
)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh fixture directory' }
$sourceRoot = Split-Path $PSScriptRoot -Parent
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$fixture = (Resolve-Path -LiteralPath $OutputRoot).Path
$previousTarget = $env:CARGO_TARGET_DIR
$previousIdentity = $env:TRAFFICMONITOR_PACKAGE_BUILD_ID
try {
    $env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($TargetDirectory)
    $env:TRAFFICMONITOR_PACKAGE_BUILD_ID = $null
    foreach ($directory in @('crates/core/src','crates/core/examples','crates/desktop/docs','assets','test_support')) {
        New-Item -ItemType Directory -Path (Join-Path $fixture $directory) -Force | Out-Null
    }
    Copy-Item -LiteralPath (Join-Path $sourceRoot 'build_support') -Destination $fixture -Recurse
    Copy-Item -LiteralPath (Join-Path $sourceRoot 'crates/core/build.rs') -Destination (Join-Path $fixture 'crates/core/build.rs')
    @'
[workspace]
members = ["crates/core"]
resolver = "3"
'@ | Set-Content -LiteralPath (Join-Path $fixture 'Cargo.toml') -Encoding UTF8
    @'
[package]
name = "build-id-fixture"
version = "0.1.0"
edition = "2024"
'@ | Set-Content -LiteralPath (Join-Path $fixture 'crates/core/Cargo.toml') -Encoding UTF8
    'pub const ID: &str = env!("TRAFFICMONITOR_BUILD_ID");' | Set-Content -LiteralPath (Join-Path $fixture 'crates/core/src/lib.rs') -Encoding UTF8
    'fn main() { println!("{}", build_id_fixture::ID); }' | Set-Content -LiteralPath (Join-Path $fixture 'crates/core/src/main.rs') -Encoding UTF8
    'fn main() { println!("{} probe-v1", build_id_fixture::ID); }' | Set-Content -LiteralPath (Join-Path $fixture 'crates/core/examples/probe.rs') -Encoding UTF8
    'help-v1' | Set-Content -LiteralPath (Join-Path $fixture 'crates/desktop/docs/help.txt') -Encoding UTF8
    foreach ($file in @('app.rc','app.manifest','assets/.keep','test_support/.keep')) {
        'fixture resource' | Set-Content -LiteralPath (Join-Path $fixture $file) -Encoding UTF8
    }
    function Invoke-Git([string[]]$GitArguments) {
        & git -C $fixture @GitArguments | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Fixture Git command failed: $GitArguments" }
    }
    function Build-Id {
        & cargo build --offline --manifest-path (Join-Path $fixture 'Cargo.toml') --examples --bins 2>&1 | Out-File -FilePath (Join-Path $OutputRoot 'build.log') -Append -Encoding UTF8
        if ($LASTEXITCODE -ne 0) { throw 'Fixture build failed; inspect build.log' }
        return (& (Join-Path $env:CARGO_TARGET_DIR 'debug/build-id-fixture.exe')).Trim()
    }
    function Assert-Revision([string]$Id) {
        $revision = (& git -C $fixture rev-parse --short=12 HEAD).Trim()
        if (-not $Id.Contains("-$revision-")) { throw "Embedded build ID stale: $Id; actual HEAD=$revision" }
    }
    Invoke-Git @('init','-q')
    Invoke-Git @('add','Cargo.toml','crates','build_support','app.rc','app.manifest','assets','test_support')
    Invoke-Git @('-c','user.name=Build provenance test','-c','user.email=build-test@invalid','commit','-qm','fixture')
    $worktree = Join-Path $fixture 'worktree'
    Invoke-Git @('worktree','add','-q','-b','provenance',$worktree)
    $fixture = $worktree
    $initial = Build-Id
    Assert-Revision $initial
    $headFile = (& git -C $fixture rev-parse --git-path HEAD).Trim()
    $headBefore = (Get-FileHash -Algorithm SHA256 -LiteralPath $headFile).Hash
    Invoke-Git @('-c','user.name=Build provenance test','-c','user.email=build-test@invalid','commit','--allow-empty','-qm','advance branch ref')
    $refChanged = Build-Id
    Assert-Revision $refChanged
    if ($initial -eq $refChanged) { throw 'Branch ref advance reused the build ID' }
    $stable = Build-Id
    if ($stable -ne $refChanged) { throw 'Unchanged inputs spuriously regenerate the build ID' }
    'fn main() { println!("{} probe-v2", build_id_fixture::ID); }' | Set-Content -LiteralPath (Join-Path $fixture 'crates/core/examples/probe.rs') -Encoding UTF8
    $exampleChanged = Build-Id
    if ($exampleChanged -eq $stable) { throw 'Changed example reused the build ID' }
    'help-v2' | Set-Content -LiteralPath (Join-Path $fixture 'crates/desktop/docs/help.txt') -Encoding UTF8
    $desktopChanged = Build-Id
    if ($desktopChanged -eq $exampleChanged) { throw 'Changed desktop resource reused the core build ID' }
    $headAfter = (Get-FileHash -Algorithm SHA256 -LiteralPath $headFile).Hash
    if ($headBefore -ne $headAfter) { throw 'Worktree HEAD file changed; fixture did not exercise branch-ref tracking' }
    [ordered]@{initial=$initial;branch_ref_changed=$refChanged;unchanged=$stable;example_changed=$exampleChanged;desktop_resource_changed=$desktopChanged;worktree_head_file_unchanged=$true;cleaned_between_builds=$false} |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputRoot 'results.json') -Encoding UTF8
    Write-Output (Join-Path $OutputRoot 'results.json')
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:TRAFFICMONITOR_PACKAGE_BUILD_ID = $previousIdentity
}
