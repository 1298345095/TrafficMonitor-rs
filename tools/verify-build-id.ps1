param([Parameter(Mandatory)][string]$OutputRoot)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh fixture directory' }
$sourceRoot = Split-Path $PSScriptRoot -Parent
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$fixture = (Resolve-Path -LiteralPath $OutputRoot).Path
New-Item -ItemType Directory -Path (Join-Path $fixture 'src'), (Join-Path $fixture 'examples'), (Join-Path $fixture 'docs'), (Join-Path $fixture 'tests') | Out-Null
Copy-Item -LiteralPath (Join-Path $sourceRoot 'build.rs'), (Join-Path $sourceRoot 'app.manifest') -Destination $fixture
@'
[package]
name = "TrafficMonitor-rs"
version = "0.1.0"
edition = "2024"
'@ | Set-Content -LiteralPath (Join-Path $fixture 'Cargo.toml') -Encoding UTF8
'fn main() { println!("{} {}", env!("TRAFFICMONITOR_BUILD_ID"), include_str!("../docs/help.txt")); }' | Set-Content -LiteralPath (Join-Path $fixture 'src/main.rs') -Encoding UTF8
'fn main() { println!("{} probe-v1", env!("TRAFFICMONITOR_BUILD_ID")); }' | Set-Content -LiteralPath (Join-Path $fixture 'examples/probe.rs') -Encoding UTF8
'help-v1' | Set-Content -LiteralPath (Join-Path $fixture 'docs/help.txt') -Encoding UTF8
'project-info' | Set-Content -LiteralPath (Join-Path $fixture 'docs/project.txt') -Encoding UTF8
'target/' | Set-Content -LiteralPath (Join-Path $fixture '.gitignore') -Encoding UTF8
'#[test] fn fixture() {}' | Set-Content -LiteralPath (Join-Path $fixture 'tests/fixture.rs') -Encoding UTF8
function Invoke-Git([string[]]$GitArguments) {
    & git -C $fixture @GitArguments | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Fixture Git command failed: $GitArguments" }
}
function Build-Id {
    & cargo build --manifest-path (Join-Path $fixture 'Cargo.toml') --examples --bins 2>&1 | Out-File -FilePath (Join-Path $fixture 'build.log') -Append -Encoding UTF8
    if ($LASTEXITCODE -ne 0) { throw 'Fixture build failed; inspect build.log' }
    return ((& (Join-Path $fixture 'target/debug/TrafficMonitor-rs.exe')) -split ' ')[0]
}
function Assert-Revision([string]$Id) {
    $revision = (& git -C $fixture rev-parse --short=12 HEAD).Trim()
    if (-not $Id.Contains("-$revision-")) { throw "Embedded build ID stale: $Id; actual HEAD=$revision" }
}
Invoke-Git @('init', '-q')
Invoke-Git @('add', 'Cargo.toml', 'build.rs', 'app.manifest', 'src', 'examples', 'docs', 'tests', '.gitignore')
Invoke-Git @('-c', 'user.name=Build provenance test', '-c', 'user.email=build-test@invalid', 'commit', '-qm', 'fixture')
$worktree = Join-Path $fixture 'worktree'
Invoke-Git @('worktree', 'add', '-q', '-b', 'provenance', $worktree)
$fixture = $worktree
Push-Location $fixture
try {
    $initial = Build-Id
    Assert-Revision $initial
    $headFile = (& git rev-parse --git-path HEAD).Trim()
    $headBefore = (Get-FileHash -Algorithm SHA256 -LiteralPath $headFile).Hash
    Invoke-Git @('-c', 'user.name=Build provenance test', '-c', 'user.email=build-test@invalid', 'commit', '--allow-empty', '-qm', 'advance branch ref without touching source or HEAD file')
    $refChanged = Build-Id
    $headAfter = (Get-FileHash -Algorithm SHA256 -LiteralPath $headFile).Hash
    if ($headBefore -ne $headAfter) { throw 'Fixture did not reproduce an unchanged worktree HEAD file' }
    Assert-Revision $refChanged
    if ($initial -eq $refChanged) { throw 'Branch ref advance reused the build ID' }
    $stable = Build-Id
    if ($stable -ne $refChanged) { throw 'Unchanged inputs spuriously regenerate the build ID' }
    'fn main() { println!("{} probe-v2", env!("TRAFFICMONITOR_BUILD_ID")); }' | Set-Content -LiteralPath (Join-Path $fixture 'examples/probe.rs') -Encoding UTF8
    $exampleChanged = Build-Id
    if ($exampleChanged -eq $stable) { throw 'Changed example reused the build ID' }
    'help-v2' | Set-Content -LiteralPath (Join-Path $fixture 'docs/help.txt') -Encoding UTF8
    $embeddedChanged = Build-Id
    if ($embeddedChanged -eq $exampleChanged) { throw 'Changed embedded document reused the build ID' }
    [ordered]@{ fixture=$fixture; initial=$initial; branch_ref_changed=$refChanged; unchanged=$stable; example_changed=$exampleChanged; embedded_document_changed=$embeddedChanged; worktree_head_file_unchanged=($headBefore -eq $headAfter); cleaned_between_builds=$false } |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $fixture 'results.json') -Encoding UTF8
    Write-Output (Join-Path $fixture 'results.json')
} finally { Pop-Location }
