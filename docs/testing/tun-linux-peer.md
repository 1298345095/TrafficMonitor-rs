# One-shot Linux peer preparation

`tools/tun_peer.py` is a Python 3.11 standard-library receiver for the fixed `tun_fixture` TCP protocol. This is source preparation. SSH to the user's Linux device is currently authorized **read-only only**: do not upload or execute this receiver, open its listener, or transfer the fixture without specific later authorization. LAN availability at `192.168.1.45` does not establish TUN traversal. No local Clash/token/config/route changes are part of this tool.

Use a newly reviewed Windows client from the same source as this receipt extension. The frozen `baeaa5c` Windows client cannot consume an honest Linux receipt because it requires a numeric Windows birth value. New clients accept legacy Windows receipts without a platform field and with their real nonzero FILETIME. New Windows receipts remain readable by the old client. Linux receipts contain `platform="linux"`, the actual peer-local PID and `birth_filetime=null`; that PID is never a Windows capture target. Unknown platforms, zero PIDs, missing/zero Windows birth, or any numeric Linux Windows-birth surrogate are rejected.

## Future paired invocation

The following templates describe a later approved single run; they were not executed against the Linux device. Select one explicit nonprivileged port and a fresh 32-character ASCII hex token. `$newReport`, `$newReady` and `$newReply` must be distinct unused local Windows file paths. Receiver launch/capture through SSH must be separately coordinated; there is no automated remote execution or file-write helper here.

On the approved Linux peer, using its reviewed local/script-stdin delivery method:

```text
python3 -B -u tools/tun_peer.py 192.168.1.45 <approved-port> <fresh-32hex-token> --deferred-client
```

On Windows, using the reviewed matching helper and explicit product service PID:

```powershell
$ErrorActionPreference = 'Stop'
& $fixture client $authorizedPeer $freshRunToken automatic $knownServicePid $newReport --deferred-mapping $newReady $newReply
```

`$authorizedPeer` is the approved `192.168.1.45:port`, with the same token as the receiver. The script refuses non-Linux execution before creating any socket. It writes no files, binds only an explicit nonloopback IPv4 unicast address, accepts one connection, closes its listener and exits after that connection or a failure. Runtime stdout consists only of bounded JSON `ready`, `accepted` and `final` records; capture them to new local coordinator files if that operation is authorized. `--help` uses ordinary argparse help output.

`ready` means the listener is bound; `accepted` includes actual same-socket local/remote endpoints. Both explicitly set `token_verified=false` and `content_verified=false`: the configured token has not yet been checked on TCP. The successful `final` record follows exact handshake/upload verification and the same socket's download/receipt sends. It is a transport witness, with `capture_verified=false` and `tun_verified=false`. Synthetic unit fixtures do not constitute a live Linux identity observation.

## Bounds and provenance

One monotonic 45-second peer deadline starts before bind and is never renewed. Deferred mode permits only the first handshake byte to wait for the remaining deadline; subsequent reads/writes use at most three seconds and the remaining original budget. Without `--deferred-client`, even the first byte has the ordinary three-second limit. Python explicitly sets accepted-socket mode/timeouts. EOF, bad token/framing/content, timeout or zero-progress send fails the sole attempt; no second connection or retry follows. Remote clock origins are not compared: stdout carries only observed `deadline_remaining_ms`.

The existing binary protocol is unchanged: `TMTUN001`, 32 **ASCII** token bytes (not 16 decoded hex bytes), little-endian upload/download sizes 4096/2048, 512-byte chunks with direction/index/length headers, exact frozen payload bytes, and a length-prefixed UTF-8 receipt capped at 2048 bytes. Upload wire size is 4200 bytes; download is 2076 chunk bytes plus four length bytes and the actual receipt bytes. Out-of-band JSON is not a TCP prelude. Python uses `socket`, `struct`, `time` and `json`; Rust uses the existing Serde dependencies. These cover the concrete capabilities, with only the fixed compatibility framing and bounds kept in local code; no dependency or general protocol framework was added.

Before Arm, a separately authorized coordinator still must prove the exact Windows client PID/native birth/inner tuple, actual unique `Tun` ingress, and an isolated native Windows core PID/birth/full outer tuple bound to this peer and run. A normal LAN route may bypass TUN. Controller IDs, DIRECT chains, peer endpoint proximity or similar totals do not replace that proof. Controller-wide metadata reads need explicit permission. The [prepared mapper](tun-mapper.md) provides a pure offline join and an explicit, unexecuted live adapter; it never discovers controller configuration or tokens. If sniffing prevents a zero-payload connection from producing an outer socket before mapping, time out before Arm without prelude, route edits, broader collection or retry. Existing one-Arm, four-target, 4KiB reply-read and source evidence caps remain unchanged.

## Local checks

```text
cargo test --locked --offline --example tun_fixture
python -B -X utf8 -m unittest discover -s tools -p test_tun_peer.py -v
```

Rust checks legacy/new Windows/Linux receipts, contradictory identity fields, the fixed wire transcript and worked byte samples, plus the pre-existing bounded Windows loopback protocol regression. Python checks only in-memory transcript/socket/clock fixtures, including synthetic Linux CLI events and refusal of a real non-Linux launch before bind. The static transcript was frozen before the Python receiver implementation from the reviewed `baeaa5c` protocol, with independently worked byte samples for byte order, ASCII token use and modulo-251 payload wrap. No Python receiver, remote listener, actual Linux transfer or TUN test is implied by these checks. Ticket 10 AC3 remains open pending physical provenance evidence.
