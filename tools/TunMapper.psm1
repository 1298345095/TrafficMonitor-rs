#Requires -Version 7.2
# Offline import is inert. Native/controller queries exist only in Invoke-TunMapperLive.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Assert-Tun($Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
}

function ConvertTo-TunEndpoint([string]$Text) {
    # The prepared Linux peer supports one explicit IPv4 family only.
    $parts = $Text.Split(':')
    Assert-Tun ($parts.Count -eq 2) 'explicit IPv4 endpoint required'
    $address = [System.Net.IPAddress]::Parse($parts[0])
    $port = [uint16]::Parse($parts[1])
    $bytes = $address.GetAddressBytes()
    Assert-Tun ($bytes.Length -eq 4 -and $bytes[0] -ne 0 -and $bytes[0] -ne 127 -and
        $bytes[0] -lt 224 -and $port -ne 0) 'nonloopback unicast endpoint required'
    Assert-Tun ($Text -ceq "$address`:$port") 'canonical endpoint required'
    return @{ address = "$address"; port = $port; text = $Text }
}

function Assert-TunIdentity($Expected, $Observed) {
    Assert-Tun ([uint32]$Expected.pid -gt 0 -and [uint64]$Expected.birth_filetime -gt 0 -and
        $Expected.path -is [string] -and $Expected.path.Length -gt 0 -and
        $Expected.sha256 -cmatch '^[0-9A-Fa-f]{64}$') 'explicit pinned identity required'
    Assert-Tun ([uint32]$Expected.pid -eq [uint32]$Observed.pid -and
        [uint64]$Expected.birth_filetime -eq [uint64]$Observed.birth_filetime -and
        $Expected.path -ieq $Observed.path -and $Expected.sha256 -ieq $Observed.sha256 -and
        $Observed.alive -eq $true) 'native process identity mismatch'
}

function Assert-TunReady($Expected, $Ready, [long]$NowUnixMs) {
    $fields = @('run_token', 'client_pid', 'client_birth_filetime', 'protocol', 'local', 'remote', 'deadline_unix_ms')
    Assert-Tun ($Ready.Count -eq $fields.Count -and @($fields | Where-Object { -not $Ready.Contains($_) }).Count -eq 0) 'ConnectionReady fields mismatch'
    Assert-Tun ($Expected.run_token -cmatch '^[0-9A-Fa-f]{32}$' -and
        $Ready.run_token -ceq $Expected.run_token -and $Ready.protocol -ceq 'Tcp' -and
        [uint32]$Ready.client_pid -eq [uint32]$Expected.client.pid -and
        [uint64]$Ready.client_birth_filetime -eq [uint64]$Expected.client.birth_filetime -and
        $Ready.remote -ceq $Expected.peer) 'ConnectionReady identity/endpoint mismatch'
    $null = ConvertTo-TunEndpoint $Ready.local
    $peer = ConvertTo-TunEndpoint $Expected.peer
    Assert-Tun ($peer.port -ge 1024) 'explicit nonprivileged peer port required'
    Assert-Tun ($NowUnixMs -lt [long]$Ready.deadline_unix_ms) 'unchanged mapping cutoff expired'
}

function ConvertTo-TunPipeName([string]$Path) {
    Assert-Tun ($Path -cmatch '^\\\\\.\\pipe\\[^\\/\x00-\x1F]+$') 'explicit local named pipe required'
    return $Path.Substring(9)
}

function Get-TunControllerEndpoint($Evidence, [uint32]$CorePid) {
    if ($Evidence.Contains('controller_endpoint')) {
        $endpoint = $Evidence.controller_endpoint
        Assert-Tun ($endpoint.Contains('transport') -and $endpoint.Contains('server_pid') -and
            [uint32]$endpoint.server_pid -eq $CorePid) 'controller transport/server identity mismatch'
        if ($endpoint.transport -ceq 'named_pipe') {
            $null = ConvertTo-TunPipeName $endpoint.path
        } elseif ($endpoint.transport -ceq 'http') {
            Assert-Tun ($endpoint.origin -cmatch '^http://127\.0\.0\.1:[0-9]+/$') 'explicit loopback controller origin required'
        } else { throw 'unknown controller transport' }
        return $endpoint
    }
    # Preserve existing offline fixtures and their original native listener fence.
    Assert-Tun ($Evidence.controller_listener.pid -eq $CorePid -and
        $Evidence.controller_listener.state -ceq 'Listen' -and
        $Evidence.controller_listener.origin -cmatch '^http://127\.0\.0\.1:[0-9]+/$') 'controller origin must be bound to selected native core'
    return @{ transport = 'http'; server_pid = $CorePid; origin = $Evidence.controller_listener.origin }
}

function New-TunMapping($Expected, $Ready, $Evidence, [long]$NowUnixMs) {
    # Pure join: input objects only, no file/process/network/clock operations.
    Assert-TunReady $Expected $Ready $NowUnixMs
    Assert-TunIdentity $Expected.client $Evidence.client
    Assert-TunIdentity $Expected.core $Evidence.core
    Assert-Tun ($Expected.client.pid -ne $Expected.core.pid) 'client/core must be distinct processes'
    $controllerEndpoint = Get-TunControllerEndpoint $Evidence $Expected.core.pid
    Assert-Tun ($Evidence.native_complete -eq $true -and $Evidence.controller_complete -eq $true) 'incomplete evidence cannot establish uniqueness'
    Assert-Tun (@($Evidence.client_sockets).Count -eq 1) 'unique client socket required'
    $inner = $Evidence.client_sockets[0]
    Assert-Tun ($inner.local -ceq $Ready.local -and $inner.remote -ceq $Ready.remote -and
        $inner.state -ceq 'Established' -and $inner.pid -eq $Ready.client_pid) 'client socket mismatch'
    $rows = @(Select-TunIngress $Evidence.connections $Ready)
    Assert-Tun ($rows.Count -eq 1) 'unique exact controller inner tuple required'
    $row = $rows[0]
    Assert-Tun ($row.id -is [string] -and $row.id.Length -gt 0 -and $row.id.Length -le 128 -and
        $row.metadata.network -ceq 'tcp' -and $row.metadata.type -ceq 'Tun' -and
        @($row.chains).Count -eq 1 -and $row.chains[0] -ceq 'DIRECT') 'exact Tun TCP DIRECT ingress required; unknown/shared paths rejected'
    Assert-Tun (@($Evidence.core_sockets).Count -eq 1) 'unique established core outer socket required; no sniffing prelude permitted'
    $outer = $Evidence.core_sockets[0]
    $null = ConvertTo-TunEndpoint $outer.local
    Assert-Tun ($outer.pid -eq $Expected.core.pid -and $outer.state -ceq 'Established' -and
        $outer.remote -ceq $Expected.peer -and $outer.local -cne $Ready.local) 'core outer socket mismatch'
    $peerReady = $Evidence.peer_ready
    $accepted = $Evidence.peer_accepted
    foreach ($event in @($peerReady, $accepted)) {
        Assert-Tun ($event.platform -ceq 'linux' -and [long]$event.pid -gt 0 -and
            $null -eq $event.birth_filetime -and $event.run_token -ceq $Expected.run_token -and
            $event.local -ceq $Expected.peer -and $event.token_verified -eq $false -and
            $event.content_verified -eq $false -and $event.capture_verified -eq $false -and
            $event.tun_verified -eq $false -and [long]$event.deadline_remaining_ms -gt 0 -and
            [long]$event.deadline_remaining_ms -le 45000) 'provisional Linux peer record mismatch'
    }
    Assert-Tun ($peerReady.event -ceq 'ready' -and $accepted.event -ceq 'accepted' -and
        $peerReady.pid -eq $accepted.pid -and $accepted.remote -ceq $outer.local -and
        [long]$accepted.deadline_remaining_ms -le [long]$peerReady.deadline_remaining_ms) 'peer accepted socket/identity mismatch; NAT/rewrite is unproved'
    return [ordered]@{
        schema = 'tun-mapper-prearm-v1'; connection_ready = $Ready
        evidence_kind = 'unverified-input-join'
        observed_at_unix_ms = $NowUnixMs; client = $Evidence.client; core = $Evidence.core
        controller_endpoint = $controllerEndpoint
        inner = $inner; outer = $outer
        ingress = [ordered]@{ id = $row.id; type = 'Tun'; network = 'tcp'; chains = @('DIRECT') }
        peer_ready = $peerReady; peer_accepted = $accepted
        token_verified = $false; content_verified = $false; capture_verified = $false; tun_verified = $false
        limitation = 'Pre-Arm join only. Independently require final same-socket Linux token/content receipt and source/service comparison.'
    }
}

function ConvertTo-TunBytes($Value) {
    return ,([System.Text.UTF8Encoding]::new($false).GetBytes(($Value | ConvertTo-Json -Depth 16 -Compress)))
}

function Select-TunIngress($Connections, $Ready) {
    $local = ConvertTo-TunEndpoint $Ready.local
    $remote = ConvertTo-TunEndpoint $Ready.remote
    return @($Connections | Where-Object {
        $_.metadata.sourceIP -ceq $local.address -and [string]$_.metadata.sourcePort -ceq [string]$local.port -and
        $_.metadata.destinationIP -ceq $remote.address -and [string]$_.metadata.destinationPort -ceq [string]$remote.port
    })
}

function Publish-TunMapping($Receipt, [string]$ReceiptPath, [string]$ReplyPath, [scriptblock]$Clock) {
    # Both outputs are create-new. Receipt is durable before its SHA256 is referenced.
    $receiptFull = [System.IO.Path]::GetFullPath($ReceiptPath)
    $replyFull = [System.IO.Path]::GetFullPath($ReplyPath)
    Assert-Tun ($receiptFull -ine $replyFull -and -not [System.IO.File]::Exists($receiptFull) -and
        -not [System.IO.File]::Exists($replyFull)) 'distinct unused output paths required'
    $bytes = ConvertTo-TunBytes $Receipt
    $hash = [Convert]::ToHexString([System.Security.Cryptography.SHA256]::HashData($bytes))
    $reply = [ordered]@{
        connection_ready = $Receipt.connection_ready; mapping_receipt_sha256 = $hash
        targets = @([ordered]@{ pid = $Receipt.core.pid; birth_filetime = $Receipt.core.birth_filetime
            protocol = 'Tcp'; local = $Receipt.outer.local; remote = $Receipt.outer.remote; mapping_receipt_sha256 = $hash })
    }
    $replyBytes = ConvertTo-TunBytes $reply
    Assert-Tun ($replyBytes.Length -le 4096) 'existing 4KiB reply cap exceeded'
    Assert-Tun ((& $Clock) -lt [long]$Receipt.connection_ready.deadline_unix_ms) 'unchanged mapping cutoff expired'
    $receiptStream = [System.IO.File]::Open($receiptFull, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write, [System.IO.FileShare]::Read)
    try { $receiptStream.Write($bytes); $receiptStream.Flush($true) } finally { $receiptStream.Dispose() }
    # Same-directory rename prevents the fixture from reading a partial JSON file.
    $temporary = "$replyFull.$([Guid]::NewGuid().ToString('N')).tmp"
    try {
        $stream = [System.IO.File]::Open($temporary, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write, [System.IO.FileShare]::None)
        try { $stream.Write($replyBytes); $stream.Flush($true) } finally { $stream.Dispose() }
        Assert-Tun ((& $Clock) -lt [long]$Receipt.connection_ready.deadline_unix_ms) 'unchanged mapping cutoff expired before publication'
        [System.IO.File]::Move($temporary, $replyFull, $false)
    } finally {
        if ([System.IO.File]::Exists($temporary)) { [System.IO.File]::Delete($temporary) }
    }
    return @{ mapping_receipt_sha256 = $hash; reply_bytes = $replyBytes.Length; tun_verified = $false }
}

function Read-TunText([string]$Path, [int]$Limit = 4096) {
    $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
    try {
        $bytes = [byte[]]::new($Limit + 1)
        $size = 0
        while ($size -lt $bytes.Length) {
            $count = $stream.Read($bytes, $size, $bytes.Length - $size)
            if ($count -eq 0) { break }
            $size += $count
        }
        Assert-Tun ($size -le $Limit) 'bounded JSON input exceeded'
        return [System.Text.UTF8Encoding]::new($false, $true).GetString($bytes, 0, $size)
    } finally { $stream.Dispose() }
}

function Read-TunJson([string]$Path, [int]$Limit = 4096) {
    return (Read-TunText $Path $Limit) | ConvertFrom-Json -AsHashtable -Depth 32
}

function Initialize-TunNative {
    if ('TunMapperNative' -as [type]) { return }
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;
public static class TunMapperNative {
    [StructLayout(LayoutKind.Sequential)] struct FT { public uint Low, High; }
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern SafeProcessHandle OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern uint WaitForSingleObject(SafeProcessHandle p, uint milliseconds);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool GetProcessTimes(SafeProcessHandle p, out FT c, out FT e, out FT k, out FT u);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool QueryFullProcessImageName(SafeProcessHandle p, uint flags, StringBuilder s, ref uint n);
    public static SafeProcessHandle Pin(uint pid) {
        // QUERY_LIMITED_INFORMATION | SYNCHRONIZE; no mutation/debug access.
        var p = OpenProcess(0x00101000, false, pid);
        if (p.IsInvalid) { p.Dispose(); throw new System.ComponentModel.Win32Exception(); }
        return p;
    }
    public static bool Alive(SafeProcessHandle p) {
        uint result = WaitForSingleObject(p, 0);
        if (result == 0xFFFFFFFF) throw new System.ComponentModel.Win32Exception();
        return result == 258;
    }
    public static ulong Birth(SafeProcessHandle p) {
        FT c,e,k,u;
        if (!GetProcessTimes(p, out c, out e, out k, out u)) throw new System.ComponentModel.Win32Exception();
        return ((ulong)c.High << 32) | c.Low;
    }
    public static string Image(SafeProcessHandle p) {
        var s = new StringBuilder(32768); uint n = (uint)s.Capacity;
        if (!QueryFullProcessImageName(p, 0, s, ref n)) throw new System.ComponentModel.Win32Exception();
        return s.ToString();
    }
}
'@
}

function Get-TunPinnedIdentity($Handle, [uint32]$Owner) {
    $path = [TunMapperNative]::Image($Handle)
    return @{ pid = $Owner; birth_filetime = [TunMapperNative]::Birth($Handle)
        path = $path; sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash; alive = [TunMapperNative]::Alive($Handle) }
}

function Get-TunSockets([uint32]$Owner, [string]$Peer, [string]$Local = '') {
    $endpoint = ConvertTo-TunEndpoint $Peer
    # Native cmdlet enumeration is complete-or-error. No Rust global row/byte cap.
    # Keep only this PID/destination in memory; never log a raw table or its errors.
    $rows = @(Get-NetTCPConnection -OwningProcess $Owner -RemoteAddress $endpoint.address -RemotePort $endpoint.port -State Established -ErrorAction Stop)
    return @($rows | ForEach-Object {
        $localText = "$($_.LocalAddress):$($_.LocalPort)"
        if ($Local -eq '' -or $Local -ceq $localText) {
            @{ pid = $_.OwningProcess; local = $localText; remote = $Peer; state = 'Established' }
        }
    })
}

function Initialize-TunPipeTransport {
    if ('TunMapperPipeTransport' -as [type]) { return }
    Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.IO.Pipes;
using System.Net.Http;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Win32.SafeHandles;
public sealed class TunMapperPipeTransport {
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool GetNamedPipeServerProcessId(SafePipeHandle pipe, out uint pid);
    public SocketsHttpHandler Handler { get; }
    public uint ServerPid { get; private set; }
    int attempts;
    public static void RequireServer(uint expected, uint actual) {
        if (expected == 0 || actual != expected) throw new IOException("controller pipe server identity mismatch");
    }
    public TunMapperPipeTransport(string localName, uint corePid) {
        if (String.IsNullOrWhiteSpace(localName) || localName.IndexOfAny(new[] {'\\', '/'}) >= 0)
            throw new ArgumentException("local pipe name required");
        Handler = new SocketsHttpHandler { UseProxy = false, AllowAutoRedirect = false };
        Handler.ConnectCallback = async (context, cancellation) => {
            if (Interlocked.Exchange(ref attempts, 1) != 0) throw new IOException("controller reconnect forbidden");
            var pipe = new NamedPipeClientStream(".", localName, PipeDirection.InOut, PipeOptions.Asynchronous);
            try {
                await pipe.ConnectAsync(cancellation).ConfigureAwait(false);
                uint actual;
                if (!GetNamedPipeServerProcessId(pipe.SafePipeHandle, out actual))
                    throw new System.ComponentModel.Win32Exception();
                RequireServer(corePid, actual);
                ServerPid = actual;
                return (Stream)pipe;
            } catch { pipe.Dispose(); throw; }
        };
    }
}
'@
}

function Invoke-TunControllerRequest([uri]$Controller, [string]$ControllerPipe,
    [securestring]$ControllerSecret, [uint32]$CorePid, [long]$Cutoff,
    [ValidateSet('connections', 'version', 'configs', 'proxies/GLOBAL')][string]$Resource = 'connections') {
    # Internal scoped preflight seam; user CLI only requests connections.
    Assert-Tun (($null -ne $Controller) -xor ($ControllerPipe -ne '')) 'select exactly one explicit controller transport'
    $pipeTransport = $null
    if ($ControllerPipe -ne '') {
        $name = ConvertTo-TunPipeName $ControllerPipe
        Initialize-TunPipeTransport
        $pipeTransport = [TunMapperPipeTransport]::new($name, $CorePid)
        $handler = $pipeTransport.Handler
        # HTTP authority is a label only. ConnectCallback supplies the verified pipe stream.
        $origin = [uri]'http://tun-controller.invalid/'
    } else {
        Assert-Tun ($Controller.Scheme -ceq 'http' -and $Controller.Host -ceq '127.0.0.1' -and
            $Controller.AbsolutePath -ceq '/' -and $Controller.UserInfo -eq '' -and
            $Controller.Query -eq '' -and $Controller.Fragment -eq '') 'explicit loopback HTTP controller origin required'
        $handler = [System.Net.Http.HttpClientHandler]::new()
        $handler.UseProxy = $false; $handler.AllowAutoRedirect = $false
        $origin = $Controller
    }
    $client = [System.Net.Http.HttpClient]::new($handler)
    $request = [System.Net.Http.HttpRequestMessage]::new([System.Net.Http.HttpMethod]::Get, [uri]::new($origin, $Resource))
    $bstr = [IntPtr]::Zero
    try {
        $bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($ControllerSecret)
        $secret = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
        if ($secret.Length -gt 0) { $request.Headers.Authorization = [System.Net.Http.Headers.AuthenticationHeaderValue]::new('Bearer', $secret) }
        $remaining = $Cutoff - [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        Assert-Tun ($remaining -gt 0) 'unchanged mapping cutoff expired'
        $client.Timeout = [TimeSpan]::FromMilliseconds($remaining)
        $client.MaxResponseContentBufferSize = 4MB
        $response = $client.SendAsync($request).GetAwaiter().GetResult()
        try {
            Assert-Tun ($response.IsSuccessStatusCode) 'controller request failed'
            $data = $response.Content.ReadAsStringAsync().GetAwaiter().GetResult() | ConvertFrom-Json -AsHashtable -Depth 32
            $endpoint = if ($null -ne $pipeTransport) {
                [TunMapperPipeTransport]::RequireServer($CorePid, $pipeTransport.ServerPid)
                @{ transport = 'named_pipe'; path = $ControllerPipe; server_pid = $pipeTransport.ServerPid }
            } else { @{ transport = 'http'; origin = $Controller.AbsoluteUri; server_pid = $CorePid } }
            return @{ data = $data; controller_endpoint = $endpoint }
        } finally { $response.Dispose() }
    } catch { throw 'controller snapshot unavailable; no response or authentication data retained' }
    finally {
        $secret = $null
        if ($bstr -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr) }
        $request.Dispose(); $client.Dispose()
    }
}

function Invoke-TunMapperLive($Expected, [string]$ReadyPath, [string]$PeerEventsPath,
    [uri]$Controller, [securestring]$ControllerSecret, [string]$ReceiptPath, [string]$ReplyPath, [string]$ControllerPipe = '') {
    # One observation, no polling/retry, no payload/prelude, no configuration discovery.
    Assert-Tun ($IsWindows) 'live native adapter requires Windows'
    $ready = Read-TunJson $ReadyPath
    Assert-TunReady $Expected $ready ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
    Initialize-TunNative
    $client = $null; $core = $null
    try {
        $client = [TunMapperNative]::Pin([uint32]$Expected.client.pid)
        $core = [TunMapperNative]::Pin([uint32]$Expected.core.pid)
        $clientIdentity = Get-TunPinnedIdentity $client $Expected.client.pid
        $coreIdentity = Get-TunPinnedIdentity $core $Expected.core.pid
        Assert-TunIdentity $Expected.client $clientIdentity
        Assert-TunIdentity $Expected.core $coreIdentity
        $inner = @(Get-TunSockets $Expected.client.pid $Expected.peer $ready.local)
        $outer = @(Get-TunSockets $Expected.core.pid $Expected.peer)
        if ($ControllerPipe -eq '') {
            Assert-Tun ($null -ne $Controller -and $Controller.Host -ceq '127.0.0.1') 'explicit IPv4 loopback controller origin required'
            $listeners = @(Get-NetTCPConnection -OwningProcess $Expected.core.pid -LocalPort $Controller.Port -State Listen -ErrorAction Stop |
                Where-Object { $_.LocalAddress -cin @('127.0.0.1', '0.0.0.0') })
            Assert-Tun ($listeners.Count -eq 1 -and $listeners[0].OwningProcess -eq $Expected.core.pid) 'selected core must own unique controller listener'
        }
        $controllerReply = Invoke-TunControllerRequest -Controller $Controller -ControllerPipe $ControllerPipe -ControllerSecret $ControllerSecret `
            -CorePid $Expected.core.pid -Cutoff $ready.deadline_unix_ms -Resource connections
        # Immediately discard unrelated rows. Never retain or serialize the full response.
        $connections = @(Select-TunIngress $controllerReply.data.connections $ready)
        $controllerEndpoint = $controllerReply.controller_endpoint
        $controllerReply = $null
        # Receiver stdout must contain exactly ready + accepted at this pre-Arm seam.
        $peerLines = Read-TunText $PeerEventsPath
        $peerEvents = @($peerLines.Split("`n", [StringSplitOptions]::RemoveEmptyEntries) | ForEach-Object { $_ | ConvertFrom-Json -AsHashtable -Depth 16 })
        Assert-Tun ($peerEvents.Count -eq 2) 'exact ready/accepted peer events required'
        Assert-TunIdentity $Expected.client (Get-TunPinnedIdentity $client $Expected.client.pid)
        Assert-TunIdentity $Expected.core (Get-TunPinnedIdentity $core $Expected.core.pid)
        $receipt = New-TunMapping $Expected $ready @{
            client = $clientIdentity; core = $coreIdentity; native_complete = $true; controller_complete = $true
            controller_endpoint = $controllerEndpoint
            client_sockets = $inner; core_sockets = $outer; connections = $connections
            peer_ready = $peerEvents[0]; peer_accepted = $peerEvents[1]
        } ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
        $receipt.evidence_kind = 'live-prearm-observation'
        $connections = $null
        return Publish-TunMapping $receipt $ReceiptPath $ReplyPath { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
    } catch { throw 'live mapping stopped without verified TUN acceptance; preserve provisional evidence and do not retry' }
    finally {
        if ($null -ne $client) { $client.Dispose() }
        if ($null -ne $core) { $core.Dispose() }
    }
}

Export-ModuleMember -Function New-TunMapping, Publish-TunMapping, Read-TunJson, Invoke-TunMapperLive
