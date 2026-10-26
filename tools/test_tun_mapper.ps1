#Requires -Version 7.2
param([Parameter(Mandatory)][string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
# These tripwires reject accidental live adapter dispatch during offline tests.
function global:Get-NetTCPConnection { throw 'OFFLINE: native socket adapter forbidden' }
function global:Get-FileHash { throw 'OFFLINE: native image adapter forbidden' }
Import-Module (Join-Path $PSScriptRoot 'TunMapper.psm1') -Force
if ('TunMapperNative' -as [type]) { throw 'import initialized native adapter' }
$null = New-Item -ItemType Directory -Path $OutputDirectory
$script:passed = 0
function Check([bool]$Condition, [string]$Name) {
    if (-not $Condition) { throw "FAIL: $Name" }
    $script:passed++
    Write-Output "PASS: $Name"
}
function Fixture {
    $client = @{ pid = 42; birth_filetime = 133700000000000123L; path = 'C:\fixture\tun_fixture.exe'; sha256 = 'a' * 64 }
    $core = @{ pid = 73; birth_filetime = 133700000000000457L; path = 'C:\core\verge-mihomo.exe'; sha256 = 'b' * 64 }
    $ready = @{ run_token = '0123456789abcdef0123456789abcdef'; client_pid = 42
        client_birth_filetime = $client.birth_filetime; protocol = 'Tcp'; local = '192.0.2.1:5000'
        remote = '192.0.2.2:39145'; deadline_unix_ms = 45000 }
    $peer = @{ platform = 'linux'; pid = 99; birth_filetime = $null; run_token = $ready.run_token
        local = $ready.remote; token_verified = $false; content_verified = $false
        capture_verified = $false; tun_verified = $false; deadline_remaining_ms = 40000; event = 'ready' }
    $accepted = $peer.Clone(); $accepted.event = 'accepted'; $accepted.remote = '192.0.2.1:6000'; $accepted.deadline_remaining_ms = 39000
    $clientObserved = $client.Clone(); $clientObserved.alive = $true
    $coreObserved = $core.Clone(); $coreObserved.alive = $true
    return @{ expected = @{ run_token = $ready.run_token; peer = $ready.remote; client = $client; core = $core }
        ready = $ready; now_unix_ms = 44000
        evidence = @{ client = $clientObserved; core = $coreObserved; native_complete = $true; controller_complete = $true
            controller_listener = @{ pid = 73; state = 'Listen'; origin = 'http://127.0.0.1:9097/' }
            client_sockets = @(@{ pid = 42; local = $ready.local; remote = $ready.remote; state = 'Established' })
            core_sockets = @(@{ pid = 73; local = '192.0.2.1:6000'; remote = $ready.remote; state = 'Established' })
            connections = @(@{ id = 'fixture-only-id'; chains = @('DIRECT'); metadata = @{
                sourceIP = '192.0.2.1'; sourcePort = '5000'; destinationIP = '192.0.2.2'; destinationPort = '39145'; network = 'tcp'; type = 'Tun' } })
            peer_ready = $peer; peer_accepted = $accepted }
    }
}
function Join-Fixture($Fixture) {
    New-TunMapping $Fixture.expected $Fixture.ready $Fixture.evidence $Fixture.now_unix_ms
}
function Reject([string]$Name, [scriptblock]$Mutate) {
    $fixture = Fixture
    & $Mutate $fixture
    $rejected = $false
    try { $null = Join-Fixture $fixture } catch { $rejected = $true }
    Check $rejected $Name
}

$receipt = Join-Fixture (Fixture)
Check ($receipt.tun_verified -eq $false -and $receipt.token_verified -eq $false -and $receipt.content_verified -eq $false) 'successful join remains provisional'
$withUnrelated = Fixture
$unrelated = $withUnrelated.evidence.connections[0].Clone()
$unrelated.metadata = $unrelated.metadata.Clone(); $unrelated.metadata.sourcePort = '9999'; $unrelated.id = 'UNRELATED-MUST-NOT-PERSIST'
$withUnrelated.evidence.connections += $unrelated
Check (((Join-Fixture $withUnrelated) | ConvertTo-Json -Depth 16 -Compress) -cnotmatch 'UNRELATED-MUST-NOT-PERSIST') 'unrelated controller flows never enter receipt'
Reject 'wrong ready client birth' { param($f) $f.ready.client_birth_filetime++ }
Reject 'wrong native client birth' { param($f) $f.evidence.client.birth_filetime++ }
Reject 'wrong native core birth' { param($f) $f.evidence.core.birth_filetime++ }
Reject 'wrong core PID' { param($f) $f.evidence.core.pid++ }
Reject 'wrong core image hash' { param($f) $f.evidence.core.sha256 = 'c' * 64 }
Reject 'controller owned by another process' { param($f) $f.evidence.controller_listener.pid = 74 }
Reject 'non-loopback controller origin' { param($f) $f.evidence.controller_listener.origin = 'http://192.0.2.2:9097/' }
Reject 'exited pinned core' { param($f) $f.evidence.core.alive = $false }
Reject 'wrong client socket' { param($f) $f.evidence.client_sockets[0].local = '192.0.2.1:4999' }
Reject 'wrong native outer socket' { param($f) $f.evidence.core_sockets[0].remote = '192.0.2.3:39145' }
Reject 'outer echoes inner socket' { param($f) $f.evidence.core_sockets[0].local = $f.ready.local }
Reject 'ambiguous native outer sockets' { param($f) $f.evidence.core_sockets += $f.evidence.core_sockets[0].Clone() }
Reject 'no outer socket before payload/sniffing' { param($f) $f.evidence.core_sockets = @() }
Reject 'non-Tun ingress' { param($f) $f.evidence.connections[0].metadata.type = 'Mixed' }
Reject 'no Tun ingress' { param($f) $f.evidence.connections = @() }
Reject 'ambiguous exact controller rows' { param($f) $f.evidence.connections += $f.evidence.connections[0].Clone() }
Reject 'wrong controller source port' { param($f) $f.evidence.connections[0].metadata.sourcePort = '5001' }
Reject 'unknown/shared outbound chain' { param($f) $f.evidence.connections[0].chains = @('proxy', 'DIRECT') }
Reject 'incomplete native snapshot' { param($f) $f.evidence.native_complete = $false }
Reject 'incomplete controller snapshot' { param($f) $f.evidence.controller_complete = $false }
Reject 'late join at original cutoff' { param($f) $f.now_unix_ms = 45000 }
Reject 'wrong ready peer' { param($f) $f.ready.remote = '192.0.2.3:39145' }
Reject 'unknown ready field' { param($f) $f.ready.extra = 1 }
Reject 'peer accepted socket mismatch' { param($f) $f.evidence.peer_accepted.remote = '192.0.2.1:6001' }
Reject 'peer PID mismatch' { param($f) $f.evidence.peer_accepted.pid++ }
Reject 'peer token mismatch' { param($f) $f.evidence.peer_accepted.run_token = 'f' * 32 }
Reject 'peer fabricated Windows birth' { param($f) $f.evidence.peer_accepted.birth_filetime = 1 }
Reject 'peer premature content proof' { param($f) $f.evidence.peer_accepted.content_verified = $true }
Reject 'peer deadline renewed' { param($f) $f.evidence.peer_accepted.deadline_remaining_ms = 44000 }

$receiptPath = Join-Path $OutputDirectory 'receipt.json'
$replyPath = Join-Path $OutputDirectory 'reply.json'
$publication = Publish-TunMapping $receipt $receiptPath $replyPath { 44000 }
$reply = Read-TunJson $replyPath
$receiptBytes = [System.IO.File]::ReadAllBytes($receiptPath)
$actualHash = [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($receiptBytes))
Check ($reply.Count -eq 3 -and $reply.Contains('connection_ready') -and $reply.Contains('mapping_receipt_sha256') -and $reply.Contains('targets')) 'existing DeferredMapping top-level schema'
Check ($reply.targets.Count -eq 1 -and $reply.targets[0].Count -eq 6 -and $reply.targets[0].protocol -ceq 'Tcp' -and $reply.targets[0].pid -eq 73 -and $reply.targets[0].local -ceq '192.0.2.1:6000') 'single exact outer FixtureTarget schema'
Check ($reply.mapping_receipt_sha256 -ceq $actualHash -and $reply.targets[0].mapping_receipt_sha256 -ceq $actualHash) 'reply and target reference actual durable receipt SHA256'
Check ($reply.connection_ready.client_birth_filetime -eq 133700000000000123L -and $reply.targets[0].birth_filetime -eq 133700000000000457L) 'native FILETIME precision survives JSON above 2^53'
Check ($publication.reply_bytes -le 4096 -and [System.IO.File]::ReadAllBytes($replyPath).Length -eq $publication.reply_bytes) 'reply respects unchanged 4KiB cap'
$rejected = $false
try { $null = Publish-TunMapping $receipt $receiptPath $replyPath { 44000 } } catch { $rejected = $true }
Check $rejected 'publication refuses existing files'
Check ([Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData([System.IO.File]::ReadAllBytes($receiptPath))) -ceq $actualHash) 'existing receipt preserved'
$script:clockReads = 0
$lateReceipt = Join-Path $OutputDirectory 'late-receipt.json'
$lateReply = Join-Path $OutputDirectory 'late-reply.json'
$rejected = $false
try { $null = Publish-TunMapping $receipt $lateReceipt $lateReply { $script:clockReads++; if ($script:clockReads -eq 1) { 44000 } else { 45000 } } } catch { $rejected = $true }
Check ($rejected -and -not [System.IO.File]::Exists($lateReply) -and [System.IO.File]::Exists($lateReceipt)) 'late publication leaves evidence and no reply'
Check (@([System.IO.Directory]::GetFiles($OutputDirectory, '*.tmp')).Count -eq 0) 'temporary publication file cleaned on failure'
$oversized = Join-Fixture (Fixture)
$oversized.connection_ready.run_token = 'f' * 4096
$rejected = $false
try { $null = Publish-TunMapping $oversized (Join-Path $OutputDirectory 'oversized-receipt.json') (Join-Path $OutputDirectory 'oversized-reply.json') { 44000 } } catch { $rejected = $true }
Check ($rejected -and -not [System.IO.File]::Exists((Join-Path $OutputDirectory 'oversized-reply.json'))) 'oversized reply cannot be published'
$fixturePath = Join-Path $OutputDirectory 'synthetic-input.json'
Fixture | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $fixturePath -Encoding UTF8
$cliOutput = & (Join-Path $PSScriptRoot 'tun_mapper.ps1') -Mode Validate -InputPath $fixturePath -ReceiptPath (Join-Path $OutputDirectory 'cli-receipt.json') -ReplyPath (Join-Path $OutputDirectory 'cli-reply.json')
Check (($cliOutput | ConvertFrom-Json).tun_verified -eq $false -and -not ('TunMapperNative' -as [type])) 'Validate executable does not initialize or call live adapters'
# Compile the embedded P/Invoke declarations without invoking any native method.
$module = Get-Module TunMapper
& $module { Initialize-TunNative }
Check ($null -ne ('TunMapperNative' -as [type])) 'native declarations compile without queries'
# Named-pipe transport checks are pure/compile-only; no named pipe or HTTP connection.
& $module { Initialize-TunPipeTransport }
Check ($null -ne ('TunMapperPipeTransport' -as [type])) 'named-pipe HTTP adapter compiles without native calls'
$pipePath = '\\.\pipe\fixture-controller-only'
$pipeFixture = Fixture
$pipeFixture.evidence.controller_endpoint = @{ transport = 'named_pipe'; path = $pipePath; server_pid = 73 }
$pipeReceipt = Join-Fixture $pipeFixture
Check ($pipeReceipt.controller_endpoint.transport -ceq 'named_pipe' -and $pipeReceipt.controller_endpoint.server_pid -eq 73 -and
    $pipeReceipt.controller_endpoint.path -ceq $pipePath -and $pipeReceipt.tun_verified -eq $false) 'named-pipe receipt binds explicit endpoint and selected native core'
Reject 'wrong named-pipe server PID' { param($f) $f.evidence.controller_endpoint = @{ transport = 'named_pipe'; path = '\\.\pipe\fixture'; server_pid = 74 } }
Reject 'remote named pipe rejected' { param($f) $f.evidence.controller_endpoint = @{ transport = 'named_pipe'; path = '\\remote\pipe\fixture'; server_pid = 73 } }
Reject 'nested/rewritten pipe path rejected' { param($f) $f.evidence.controller_endpoint = @{ transport = 'named_pipe'; path = '\\.\pipe\sub\fixture'; server_pid = 73 } }
Reject 'empty pipe name rejected' { param($f) $f.evidence.controller_endpoint = @{ transport = 'named_pipe'; path = '\\.\pipe\'; server_pid = 73 } }
Reject 'missing explicit controller transport rejected' { param($f) $f.evidence.controller_endpoint = @{ path = '\\.\pipe\fixture'; server_pid = 73 } }
Reject 'unknown explicit controller transport rejected' { param($f) $f.evidence.controller_endpoint = @{ transport = 'other'; path = '\\.\pipe\fixture'; server_pid = 73 } }
Reject 'named-pipe transport cannot bypass TCP Tun guard' { param($f) $f.evidence.controller_endpoint = @{ transport = 'named_pipe'; path = '\\.\pipe\fixture'; server_pid = 73 }; $f.evidence.connections[0].metadata.type = 'Mixed' }
Reject 'missing Tun type cannot pass named-pipe join' { param($f) $f.evidence.controller_endpoint = @{ transport = 'named_pipe'; path = '\\.\pipe\fixture'; server_pid = 73 }; $f.evidence.connections[0].metadata.Remove('type') }
$rejected = $false
try { [TunMapperPipeTransport]::RequireServer(73, 74) } catch { $rejected = $true }
Check $rejected 'same adapter pure server check rejects wrong connected server'
[TunMapperPipeTransport]::RequireServer(73, 73)
Check $true 'same adapter pure server check accepts selected core PID'
$transport = [TunMapperPipeTransport]::new('fixture-controller-only', 73)
Check ($transport.ServerPid -eq 0 -and -not $transport.Handler.UseProxy -and -not $transport.Handler.AllowAutoRedirect -and
    $null -ne $transport.Handler.ConnectCallback) 'handler creation is inert and installs explicit no-proxy/no-redirect callback'
$transport.Handler.Dispose()
$rejected = $false
try { $null = & $module { ConvertTo-TunPipeName '\\remote\pipe\fixture' } } catch { $rejected = $true }
Check $rejected 'live path parser rejects nonlocal pipe before adapter creation'
Remove-Item Function:/Get-NetTCPConnection, Function:/Get-FileHash
Write-Output "RESULT: $script:passed checks passed; offline only; no native/controller/SSH/listener/transfer/service action"
