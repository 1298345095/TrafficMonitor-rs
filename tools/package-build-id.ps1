function Get-PackageBuildId {
    param(
        [Parameter(Mandatory)][string[]]$CargoMessages,
        [Parameter(Mandatory)][string]$PackageId,
        [Parameter(Mandatory)][string]$PackageVersion,
        [Parameter(Mandatory)][ValidatePattern('^[a-f0-9]{40}$')][string]$Commit,
        [Parameter(Mandatory)][string[]]$Executables
    )
    $buildId = $null
    foreach ($messages in $CargoMessages) {
        $events = @(Get-Content -LiteralPath $messages -Encoding UTF8 | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
            $_.reason -ceq 'build-script-executed' -and $_.package_id -ceq $PackageId
        })
        if ($events.Count -ne 1) { throw "Expected one identity-package Cargo build-script authority in $messages" }
        $pairs = @($events[0].env | Where-Object { $_.Count -eq 2 -and $_[0] -ceq 'TRAFFICMONITOR_BUILD_ID' })
        if ($pairs.Count -ne 1 -or $pairs[0][1] -isnot [string]) { throw 'Expected one TRAFFICMONITOR_BUILD_ID environment pair' }
        $id = $pairs[0][1]
        if ($null -ne $buildId -and $id -cne $buildId) { throw 'Desktop and service compiler build identities differ' }
        $buildId = $id
    }
    $prefix = "$PackageVersion-$($Commit.Substring(0,12))-"
    if (-not $buildId.StartsWith($prefix,[StringComparison]::Ordinal) -or $buildId.Substring($prefix.Length) -notmatch '^\d{13,}$') {
        throw 'Compiler build identity differs from the expected package version/source commit'
    }
    foreach ($executable in $Executables) {
        # Latin1 is a byte-preserving view. Check the known compiler ID, never discover IDs in binary strings.
        if (-not [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($executable)).Contains($buildId)) {
            throw "Compiler build identity is absent from $executable"
        }
    }
    return $buildId
}
