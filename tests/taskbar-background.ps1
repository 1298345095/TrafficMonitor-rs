param(
    [Parameter(Mandatory)][string]$Snapshot,
    [Parameter(Mandatory)][string]$Image,
    [Parameter(Mandatory)][ValidatePattern('^[0-9A-Fa-f]{6}$')][string]$ExpectedRgb,
    [ValidateRange(0,32)][int]$Tolerance = 4
)
# Read-only replay of an actual desktop capture. GPU readback/PrintWindow is insufficient here.
# Capture the visible taskbar with graphs disabled, using physical-pixel bounds in the snapshot.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Drawing
$state = Get-Content -LiteralPath $Snapshot -Raw -Encoding utf8 | ConvertFrom-Json
$roots = @($state.windows | Where-Object Class -eq 'Shell_TrayWnd')
$views = @($state.windows | Where-Object { $_.Class -eq 'TrafficMonitorRs.Taskbar.v1' -and $_.Visible })
if ($roots.Count -ne 1 -or $views.Count -ne 1) { throw 'Expected one primary taskbar and one visible monitor' }
$rootBounds = $roots[0].Bounds
$view = $views[0].Bounds
$expected = [Convert]::ToInt32($ExpectedRgb,16)
$expectedRed = ($expected -shr 16) -band 255
$expectedGreen = ($expected -shr 8) -band 255
$expectedBlue = $expected -band 255
$bitmap = [Drawing.Bitmap]::new((Resolve-Path -LiteralPath $Image).Path)
try {
    if ($bitmap.Width -ne $rootBounds.Right-$rootBounds.Left -or $bitmap.Height -ne $rootBounds.Bottom-$rootBounds.Top) { throw 'Capture must use the physical taskbar rectangle' }
    if ($view.Left -lt $rootBounds.Left -or $view.Right -gt $rootBounds.Right -or $view.Top -lt $rootBounds.Top -or $view.Bottom -gt $rootBounds.Bottom -or $view.Right-$view.Left -le 4 -or $view.Bottom-$view.Top -le 5) { throw 'Monitor sample bounds are invalid' }
    $matched = 0
    $total = 0
    # Two empty strips inside the monitor avoid glyphs and borders in this fixture.
    for ($x=$view.Left+2; $x -lt $view.Right-2; $x++) {
        foreach ($y in @(($view.Top+2),($view.Bottom-3))) {
            $pixel = $bitmap.GetPixel($x-$rootBounds.Left,$y-$rootBounds.Top)
            $total++
            if ([Math]::Abs([int]$pixel.R-$expectedRed) -le $Tolerance -and [Math]::Abs([int]$pixel.G-$expectedGreen) -le $Tolerance -and [Math]::Abs([int]$pixel.B-$expectedBlue) -le $Tolerance) { $matched++ }
        }
    }
    $fraction = $matched/$total
    [ordered]@{expected_rgb=$ExpectedRgb;pixels=$total;matching_pixels=$matched;matching_fraction=$fraction} | ConvertTo-Json
    if ($fraction -lt 0.95) { exit 1 }
} finally { $bitmap.Dispose() }
