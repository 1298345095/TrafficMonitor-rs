# Desktop HTTP and TLS

ureq 3.5.2 uses `native-tls-no-default`, `gzip`, and `socks-proxy` with default
features disabled. `http_client::tls_config()` selects `NativeTls` and
`RootCerts::PlatformVerifier` for release checks, public-IP queries, and geolocation
downloads. The custom bounded SOCKS transport chains into `NativeTlsConnector`.
Each caller retains its own deadlines, proxy behavior, redirect limits, and body
limits. Windows uses Schannel and Windows certificate stores; no OpenSSL DLL is
required on that target.

`native-tls` alone would still include Mozilla roots. `native-tls-no-default`
requires an explicit root policy; it does not infer the platform roots. The
ureq `platform-verifier` feature is for the Rustls adapter and is unnecessary for
NativeTls. `rustls-pki-types` remains a shared certificate/key value dependency;
it does not contain the Rustls TLS engine. Cargo.lock also records native-tls's
OpenSSL dependencies for other platforms; they are absent from the Windows
normal dependency graph.

Trust now follows Windows settings, including enterprise roots. Protocols,
ciphers, certificate-chain and revocation behavior can vary with the Windows
version and policy. The prior bundled Mozilla trust anchors and Rustls engine
were updated with the application; Schannel and platform trust are maintained by
Windows. No production path disables certificate or hostname verification.

## Local regression coverage

```sh
cargo test --package TrafficMonitor-rs --lib http_client::tests -- --test-threads=1
cargo test --package TrafficMonitor-rs --lib geolocation::update::transport::tests -- --test-threads=1
cargo test --package TrafficMonitor-rs --test updates --test update_proxy --test geolocation_updates --test geolocation_updates_network --test network_details -- --test-threads=1
```

The local TLS server uses the public certificate/key under `tests/fixtures/tls/`.
Positive local tests add this root only to that test agent and verify actual
HTTPS/GZIP transfer. The production Windows-root policy must reject that
self-signed certificate. A locally trusted root must still reject the wrong
hostname. A stalled handshake must remain a ureq timeout within the configured
global deadline. No test adds roots to a Windows certificate store.

The deadline regression covers a blocked TLS transport read. Windows performs
certificate-chain construction and policy checks synchronously; ureq's transport
timeout does not provide a hard interruption of that Windows-internal work.
Its latency can also depend on certificate caches and system policy.

The SOCKS tests check the greeting/authentication/connect deadlines and verify
that the HTTPS path sends a TLS ClientHello through the bounded transport.
Fixture accepts are bounded so an early client failure cannot hang the suite
indefinitely in accept/join.

## Opt-in Windows-root HTTPS smoke

```sh
cargo test --package TrafficMonitor-rs --lib http_client::tests::system_roots_can_reach_public_https -- --ignored --exact --nocapture --test-threads=1
```

This requests the Microsoft homepage using the production TLS policy and the
machine's current network/proxy environment. Any HTTP response demonstrates a
completed, verified TLS exchange; HTTP error statuses are allowed for this smoke
test. It is ignored in default runs because it needs public network access.

## Size comparison

Compare the desktop executable with the frozen pre-migration package from commit
`f98e396`, using the same Rust compiler, x64 MSVC target, release profile and
dynamic CRT. Keep frozen executables, measurements, and build logs outside the
shared target cache. Do not compare PDB sizes as application distribution size.
The service crate has no ureq dependency and is not the target of this optimization.

Measured on 2026-12-02 with rustc 1.100.1, release `debug = 2`, `strip = "none"`,
unchanged Rust flags and dynamic MSVC CRT:

| Desktop EXE | Bytes |
| --- | ---: |
| Rustls baseline, `f98e396` | 12,537,856 |
| NativeTls candidate | 11,100,672 |
| Reduction | 1,437,184 (1.371 MiB, 11.46%) |

LLVM section inspection shows `.text` shrinking from 8,454,632 to 7,482,296 bytes
and `.rdata` from 3,511,394 to 3,082,306 bytes, with the same resource section.
The candidate imports system `secur32.dll`/`crypt32.dll`, keeps the dynamic MSVC
CRT, and imports no OpenSSL DLL. The Windows normal dependency graph contains no
Rustls engine, ring, webpki root bundle, or OpenSSL.

Acceptance: 661 workspace tests passed, 9 were ignored by default; the opt-in
Windows-root HTTPS smoke separately returned HTTP 200 from Microsoft. Strict
workspace/all-target Clippy and formatting checks passed. The existing
HTTP/CONNECT/SOCKS, download/redirect and update regressions were included.

References: [ureq TLS configuration](https://docs.rs/ureq/3.5.2/ureq/tls/index.html),
[native-tls](https://docs.rs/native-tls/0.2.18/native_tls/),
[Schannel](https://docs.rs/schannel/0.1.30/schannel/).
