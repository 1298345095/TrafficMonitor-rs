# One-shot pre-Arm mapping coordinator

`tools/tun_mapper.ps1` prepares the missing join for the frozen Windows `tun_fixture` and `tools/tun_peer.py`. This is **offline preparation**, not a completed TUN case. No live mode, controller/native query, receiver, SSH, transfer, service or settings action is authorized by this document. The existing [Linux peer contract](tun-linux-peer.md) and original 45-second attempt remain authoritative.

PowerShell 7.2+ and its bundled .NET runtime cover JSON, SHA256, safe native process handles, bounded HTTP and same-directory file publication. Windows' existing NetTCPIP cmdlet supplies scoped TCP rows. No package, dependency, product/helper/service change or Rust rebuild is needed. The existing Rust `ConnectionSnapshot::query` applies global process/row/byte limits before this fixture's filtering; a truncated snapshot cannot establish unique outer ownership. This tool instead queries the selected PID, destination and Established state using `Get-NetTCPConnection`, and stops on any query error, missing row or multiple rows. Only one IPv4 TCP DIRECT case is supported, matching the prepared Linux receiver.

## Offline invocation

```powershell
$ErrorActionPreference = 'Stop'
& ./tools/test_tun_mapper.ps1 -OutputDirectory '<new external proof directory>'
& ./tools/tun_mapper.ps1 -Mode Validate -InputPath '<synthetic-input.json>' `
    -ReceiptPath '<new offline receipt.json>' -ReplyPath '<new offline reply.json>'
```

The focused test writes a complete synthetic input example into its output directory. Validate reads only supplied JSON and local output files; it does not initialize P/Invoke, inspect processes/sockets, query clocks/controllers, discover credentials or make a network request. The pure join accepts observations/time as values. Its provisional receipt is marked `evidence_kind=offline-fixture` by Validate, with `token_verified`, `content_verified`, `capture_verified` and `tun_verified` all false. Keep synthetic replies separate from any later live attempt. Tests compile native declarations without calling them and install tripwires for accidental native dispatch.

## Later live caller contract — do not execute during preparation

The caller must obtain separate, concrete authorization for the CVR/network state and restoration, controller-wide metadata observation, native identity/socket observation, receiver/transfer, and service/UAC scope. It must supply an explicit controller origin, in-memory secret and fresh distinct paths. The coordinator does not launch client/peer/service, discover controller configuration/tokens, change settings/routes, invoke SSH or clean up foreign processes. Start it in an already running authorized PowerShell session once the helper's complete ready file and the peer's complete ready/accepted lines exist, with time remaining. There is one observation, no polling, retry, deadline renewal or payload prelude. If sniffing delays tracker/outer creation until payload, the attempt stops before Arm.

Live `InputPath` contains only the explicit expectation object (the `expected` member of the synthetic example): `run_token`, numeric `peer`, and `client`/`core` identities, each with `pid`, exact numeric `birth_filetime`, absolute Win32 `path` and artifact `sha256`. The client PID/birth must also equal this attempt's exact `ConnectionReady`; paths/names/controller IDs never substitute for native PID/birth. Expected identities are obtained by the later authorized caller; the mapper never guesses a process by name. The SHA256 identifies the image file at the native path, not a dump or hash of loaded process memory.

`ReadyPath` is the unchanged helper ready file. `PeerEventsPath` is bounded stdout containing exactly this attempt's `ready` and `accepted` JSON lines from the reviewed Linux receiver, in that order. The receiver's final record is deliberately absent at this seam. Remote remaining durations are checked for positive, non-renewed values; Linux and Windows clock origins are not compared.

The later caller can pass the secret without a command-line string or persisted field:

```powershell
# Template only; concrete paths, identities, endpoint and authority must be fixed first.
$ErrorActionPreference = 'Stop'
$controllerSecret = Read-Host 'Approved controller secret (empty if none)' -AsSecureString
& ./tools/tun_mapper.ps1 -Mode Live -InputPath $expectedIdentityPath `
    -ReadyPath $newReady -PeerEventsPath $peerStdout -ReceiptPath $newMappingReceipt `
    -ReplyPath $newReply -Controller $approvedLoopbackOrigin -ControllerSecret $controllerSecret
```

The controller origin is an explicit `http://127.0.0.1:<port>/`. Before the request, the selected pinned core must own its unique listening socket at that port (127.0.0.1 or wildcard binding). The request disables proxies/redirects, performs only GET `/connections`, buffers at most 4MiB within the remaining Windows cutoff, keeps authentication only in memory, and immediately discards unrelated connections. The official API returns a whole snapshot; no server-side fixture filter is claimed. Nothing prints or persists that snapshot, raw HTTP errors, secret or unrelated rows. Request/response objects and process handles are disposed; managed HTTP header/string memory cannot promise deterministic erasure. Do not enable PowerShell tracing/transcription while entering credentials.

Before/after observation, retained process handles supply native creation FILETIME and full image path; artifact hashes and liveness are checked against both selected identities. The join requires exactly one native client socket matching ready, one exact inner controller row of `network=tcp`, `type=Tun`, and a sole `DIRECT` chain, plus exactly one established selected-core socket to the exclusive receiver endpoint. Multiple/unknown/shared chains are unproved. The Linux peer's provisional records must agree on Linux PID/token/bind, contain null Windows birth and false verification flags; accepted endpoints must reverse the core's native full outer tuple. NAT/rewrite, missing sockets, duplicate rows and incomplete inputs stop without a reply.

The receipt records only the selected identities, exact inner/outer tuples, controller listener, selected connection ID/type/chain and peer witnesses. It explicitly remains `live-prearm-observation`, **not token/content/TUN acceptance**. Receipt create-new/write/flush precedes publication of its SHA256 reference; a create-new temporary reply is flushed and renamed in the reply directory without overwrite after another cutoff check. The existing `DeferredMapping` contains exactly the unchanged ready object, that receipt hash, and one core `FixtureTarget` bearing the same hash; its UTF-8 length must be at most 4096 bytes. Publication failure preserves an already written receipt and removes only its own temporary file. The frozen helper still checks its own original monotonic cutoff and exact ready equality; a final filesystem scheduling race cannot extend that cutoff.

After transfer, an independent comparison must bind the final Linux same-socket PID/token/content receipt to these provisional witnesses, then compare source buckets and service intervals under the existing rules. This tool neither performs that acceptance nor sets `tun_verified=true`. No AC, status, count or dependency change follows from successful offline tests or a published pre-Arm mapping.

## API evidence

Context7 was consulted first for PowerShell/.NET. The concrete native signatures were checked against official Microsoft docs: [OpenProcess rights](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess), [WaitForSingleObject with zero timeout](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject), [GetProcessTimes and FILETIME](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes), [QueryFullProcessImageNameW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew), [SafeHandle guidance](https://github.com/dotnet/docs/blob/main/docs/standard/native-interop/best-practices.md), [Get-NetTCPConnection filters](https://github.com/microsoftdocs/windows-powershell-docs/blob/main/docset/winserver2025-ps/NetTCPIP/Get-NetTCPConnection.md), [HTTP buffering](https://github.com/dotnet/docs/blob/main/docs/fundamentals/networking/http/httpclient-migrate-from-httpwebrequest.md), and [File.Move no-overwrite overload](https://learn.microsoft.com/en-us/dotnet/api/system.io.file.move). This documentation lookup did not exercise any live adapter.
