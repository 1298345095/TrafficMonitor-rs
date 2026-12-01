# Process TCP/UDP and IPv4/IPv6 acceptance

Ticket 10 extends the ticket-09 ETW path. Ordinary offline tests do not prove that a Windows version emits every enabled protocol/family combination. Run actual capture only in the coordinated candidate-service session; the implementation phase does not install/start a service or launch ETW.

## Accounting and selection

The accounting unit is the classic TCP/UDP provider's `PID` and `size` on Send/Recv events. The accepted opcodes are 10/11 for IPv4 and 26/27 for IPv6, under the exact TcpIp/UdpIp provider GUIDs. Retransmit, Copy, Connect, Accept, Disconnect and Fail are not additional byte observations. `size` is retained exactly; application payload equality is an observation to report, not a premise.

These are socket transport bytes per process. An application-to-proxy transport and that proxy's outer transport have different process/socket identities and remain separate. Summing them does not measure physical NIC traffic; host history continues to use NIC counter deltas.

The service queries the same interface LUID/default-route enumeration used by basic monitoring. Automatic selects that route, Specific selects the supplied connected LUID (including a TUN or loopback interface), and All selects all connected non-loopback interfaces. Selection belongs to the pipe connection. A change preserves the lease, discards the prior/crossing interval, and waits for a fresh complete sequence. An interface/address/default-route change discards the crossing interval; ETW counters are event deltas, so no cumulative counter is subtracted or replayed.

The shared controller clears rates as soon as the choice changes, drains an outstanding old reply without publishing it, then selects on the established pipe. If that pipe fails before fresh data arrives, the replacement connection retains the changed-choice boundary. Initial unchanged Automatic continues to accept the next complete interval.

Classic network events do not contain an interface LUID. Both TDH address properties are checked against current interface addresses. One unique matching interface is accepted unless an endpoint also belongs to another connected TUN's on-link prefix. Unknown addresses, multiple matching connected interfaces, or that TUN fake-IP ambiguity prevent complete rates, rather than producing a complete zero. A remote fake-IP prefix cannot establish the event's actual route or interface. TUN names never suppress an otherwise unambiguous socket transfer.

When an otherwise valid nonzero interval rejects only UDP multicast receives with definite endpoints, its state is Partial: the ingress interface is not guessed from routing or shared link-local prefixes. Rankings show only that interval's attributed traffic and explicitly label this limitation; retained processes without a current observation are omitted. Taskbar process items mark measured lower bounds with `≥`. Complete-rate views, connection snapshots, details accumulation and history admission still require Available. Prior capture gaps, event/buffer losses, unresolved unicast and unavailable selected interfaces remain Interrupted/unavailable. Partial rankings obey the same progress timeout and never replay old rates. Build and update the desktop and service together for this additional wire state; changing only the desktop leaves an older service's attribution verdict unchanged. Strict transport acceptance below still requires all-Available intervals.

Schema references: [UdpIp provider and enabling flag](https://learn.microsoft.com/en-us/windows/win32/etw/udpip), [UDP IPv4](https://learn.microsoft.com/en-us/windows/win32/etw/udpip-typegroup1), [UDP IPv6](https://learn.microsoft.com/en-us/windows/win32/etw/udpip-typegroup2), [TCP IPv6 Send](https://learn.microsoft.com/en-us/windows/win32/etw/tcpip-sendipv6). Context7's Microsoft Krabs material was checked for kernel-provider/property parsing; the Microsoft MOF references supply the specific classic schemas.

The reference at `E:/RIIR/ProcessNetMonitor`, pinned clean commit `45e192bad3ee275c5986f3a3194b2a8230a226a8`, uses a virtual-adapter address blacklist (`plugin/src/etw_capture.cpp:674-676`, `878-925`, `1023-1075`). It removes a packet if either endpoint belongs to a virtual IPv4 subnet and retains unknown addresses. Its comment assumes the same bytes also appear on the physical side, but that is not a transferable proof for distinct PIDs, sockets, protocols or user network choices. The Rust policy keeps such distinct transports; only independently identified non-accounting ETW event kinds are excluded. Actual TUN duplicate behavior remains an acceptance item until packet provenance and real service output have been compared.

## Repeatable local transport fixtures (no ETW)

Build `cargo build --offline --example network_acceptance`. Run each of these at ordinary permission with an absolute, separate report path:

```text
network_acceptance.exe --fixture-only --output <tcp-ipv4.json>
network_acceptance.exe --fixture-only --udp --output <udp-ipv4.json>
network_acceptance.exe --fixture-only --ipv6 --output <tcp-ipv6.json>
network_acceptance.exe --fixture-only --udp --ipv6 --output <udp-ipv6.json>
```

Each creates an independent, hidden peer process, transfers 65,536 upload and 32,768 download application bytes with validated content, and cleans up only that peer. The reports say `transport_passed=true`, `capture_verified=false`. They do not query SCM, connect to the product pipe or start ETW.

## Coordinated real service verification

After the independent candidate package review and explicitly coordinated service install/start, run the same four commands without `--fixture-only`. The helper explicitly selects the connected loopback LUID; All and normal automatic routing intentionally exclude loopback. It reports both endpoint PIDs, protocol/address family, selected LUID, each unique session/sequence, raw flow/process bytes and measured rates. It checks nonzero asymmetric directions, opposite-endpoint agreement, actual known process births, Available intervals, explicit stop, Idle, and disconnect release. It does not install, elevate or alter SCM. Run one helper at a time with other product collection leases released.

Build the validation helper from the same clean integrated source and static-CRT flags as the reviewed product candidate. Keep it outside the product ZIP and record its source/build identity and SHA-256 beside the package receipt. The fixture-only executable from implementation is not a frozen service-acceptance candidate.

For a separately coordinated attribution diagnosis, add `--attribution-diagnostics` to a real-service helper command. This requests evidence on each snapshot response; it does not enable a service log, alter selection, or relax the all-Available verdict. The opt-in response retains up to 32 rejected aggregate flow rows with PID/process birth/name, protocol, endpoints, upload/download bytes and the exact classifier reason: `NoExactConnectedAddress`, `MultipleExactInterfaces`, or `TunnelPrefixConflict`. Its topology is the stored address table used for that same session/sequence/selection, not a subsequent query. It is limited to 32 interfaces and 32 addresses per interface; names are limited to 256 characters. Explicit omitted-flow/interface/address/name counts identify incomplete evidence. Do not claim that a truncated topology can fully replay classification. `unattributed_events` counts rejected aggregate rows, rather than packets or bytes.

Diagnostic rows remain outside the accepted process/flow totals. The helper preserves this global evidence before narrowing accepted rows to its two fixture PIDs; an unknown row can belong to another protocol, family, or process. Ordinary desktop requests omit the field entirely. The wire opt-in is snapshot command 3 with byte 5 equal to 1 and all later bytes zero; unsupported flag bits are rejected. Build the service/helper together: the frozen `33f7997d` package does not support this opt-in. These new diagnostics do not retroactively explain or validate its failed UDP/IPv4 and TCP/IPv6 windows.

**Sensitive developer evidence:** the opt-in section can contain unrelated process names, socket endpoints and local interface addresses. Save raw reports only to an explicit external evidence directory, review/redact before sharing, and do not commit personal flows. The service retains only the current bounded interval; diagnostics add no packet history or automatic per-sample disk logging. A diagnostic run still requires the coordinated runtime authorization described above; implementing the flag does not authorize a new service/UI/ETW run.

Loopback capture proves ownership and directions for those paths only. For each failed or unavailable combination, preserve its error/result and report that combination as unverified; do not replace its data with zero or infer acceptance from a decoder test.

## TUN, routing and transition acceptance (still required)

Use an already reviewed candidate and a controlled non-loopback endpoint under the coordinated runtime plan. Record the OS/build, existing TUN configuration, interface LUIDs/addresses, route, workload PID/process birth, proxy PID/process birth, protocol/family, both endpoints, known application byte counts and the service intervals. Do not change system routes or TUN configuration without that coordination.

Compare Automatic, Specific physical, Specific TUN and All. Include a unique TUN-only workload while an unrelated physical connection is up, distinct endpoints owned by the same PID on both paths, and an application PID plus separate proxy PID. Distinct transports must survive. A suspected duplicate requires source event/provenance evidence; a similar byte count, PID or enabled physical adapter alone is not sufficient. When provenance is insufficient, report the limitation and leave acceptance open. Do not call all-process socket totals physical byte counts.

During controlled route/interface/address changes, verify an Interrupted/Sampling boundary followed by fresh data, no reuse of the old sequence, and no counter-reset spike. Verify the current network choice reaches the shared desktop controller and service with one desktop lease, regardless of which consumer window is open. Preserve ordinary UI/status/log evidence separately from the transport helper report.
