param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$OutputRoot
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (Test-Path -LiteralPath $OutputRoot) { throw 'Use a fresh output root' }
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$image = (Resolve-Path -LiteralPath $Executable).Path
$process = Start-Process -FilePath $image -ArgumentList '--private-taskbar-probe' -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $OutputRoot 'stdout.log') -RedirectStandardError (Join-Path $OutputRoot 'stderr.log')
try {
    if (-not $process.WaitForExit(8000)) {
        $process.Kill(); $process.WaitForExit()
        throw 'Owned private-desktop probe exceeded eight seconds'
    }
    $code = $process.ExitCode
    [ordered]@{executable=$image;sha256=(Get-FileHash -LiteralPath $image -Algorithm SHA256).Hash;exit_code=$code;input_desktop_switched=$false} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputRoot 'result.json') -Encoding UTF8
    if ($code -ne 0) { throw "Private layered taskbar child probe failed: exit=$code; see $OutputRoot" }
    Write-Output "PASS: private acceptance executable layered child; $OutputRoot"
} finally { $process.Dispose() }
