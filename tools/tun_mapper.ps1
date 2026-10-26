#Requires -Version 7.2
<# Offline preparation. Live mode requires a separately authorized one-shot window. #>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Validate', 'Live')][string]$Mode,
    [Parameter(Mandatory)][string]$InputPath,
    [Parameter(Mandatory)][string]$ReceiptPath,
    [Parameter(Mandatory)][string]$ReplyPath,
    [string]$ReadyPath,
    [string]$PeerEventsPath,
    [uri]$Controller,
    [string]$ControllerPipe,
    [securestring]$ControllerSecret
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Import-Module (Join-Path $PSScriptRoot 'TunMapper.psm1') -Force
$inputData = Read-TunJson $InputPath 65536
if ($Mode -ceq 'Validate') {
    # All observations and time come from the synthetic input, never from the OS.
    $receipt = New-TunMapping $inputData.expected $inputData.ready $inputData.evidence $inputData.now_unix_ms
    $receipt.evidence_kind = 'offline-fixture'
    Publish-TunMapping $receipt $ReceiptPath $ReplyPath { $inputData.now_unix_ms } | ConvertTo-Json -Compress
} else {
    if (-not $ReadyPath -or -not $PeerEventsPath -or (($null -ne $Controller) -eq ($ControllerPipe -ne '')) -or $null -eq $ControllerSecret) {
        throw 'Live requires explicit ready/events paths, one controller origin or local pipe, and caller-supplied in-memory SecureString'
    }
    Invoke-TunMapperLive $inputData $ReadyPath $PeerEventsPath $Controller $ControllerSecret $ReceiptPath $ReplyPath $ControllerPipe | ConvertTo-Json -Compress
}
