//! Shared TLS policy for the desktop's HTTP clients; request policies stay with each caller.
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub(crate) fn tls_config() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

#[cfg(test)]
pub(crate) mod tests;
