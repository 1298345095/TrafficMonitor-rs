# Ticket 40 — narrow Standards closure

**PASS — both original P2 findings are closed; no new actionable finding in the reviewed delta.**

Fixed comparison: `5440fe626247c73ddfcd1a7e70045c765c689632..c15ce9f0d8d39ca93601d2a16dfbdcd028805da9`.

The final rename gate now increments a committed-install revision. `poll` consumes that revision independently of cancellable progress epochs, so an enabled-preserving settings save cannot discard an already committed cache invalidation. Cancellation still shares the replacement gate; slow I/O and parsing remain outside it.

The SOCKS path bypasses the fixed dependency's scoped-thread connector. Its private Connector reuses the pinned ureq 3.1.3 `TcpConnector` associated output and `TransportAdapter`; each handshake read/write receives the remaining absolute deadline. Checked the fixed dependency implementations: TCP uses bounded connect/read/write operations, adapter writes transmit immediately, and flush is a no-op. There is no custom Transport, detached/scoped connection thread, dependency upgrade or new shared worker.

The returned transport is chained into the official RustlsConnector with the original target details, preserving HTTPS name/certificate handling. Local versus proxy DNS uses the saved setting. SOCKS credentials are separately decoded and length-bounded rather than reconstructed as URI userinfo, preserving colon characters; errors/Debug avoid credential contents. HTTP/direct paths retain the default connector and explicit proxy behavior. Socket and buffer ownership stays within the worker and drops on error. The existing UI/RefCell owner lifetimes are unchanged; the initialization error uses the locale template with provider text as data.

Read the new targeted fixtures as code: committed notification, silent handshake phases, authentication/DNS and TLS ClientHello assertions address the changed boundaries without claiming a complete certificate-chain or live-source result.

Original report preserved; Spec closure remains separate. Static inspection only—no code/tests/build/network/native/UI/Shell/service operation. Gate results were not inferred; real download-source reachability remains unverified.
