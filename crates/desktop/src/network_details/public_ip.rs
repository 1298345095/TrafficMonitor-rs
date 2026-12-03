use std::{
    io,
    net::IpAddr,
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

pub const PUBLIC_IPV4_SOURCE: &str = "https://v4.yinghualuo.cn/bejson";
pub const PUBLIC_IPV6_SOURCE: &str = "https://v6.yinghualuo.cn/bejson";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicIp {
    pub address: IpAddr,
    pub location: Option<String>,
}
impl PublicIp {
    /// Decode the fixed Lite provider's response. Addresses are parsed before display.
    /// # Errors
    /// Rejects invalid JSON, a missing/invalid IP, or the wrong address family.
    pub fn from_response(body: &str, ipv6: bool) -> Result<Self, String> {
        let json: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
        let address: IpAddr = json
            .get("ip")
            .and_then(serde_json::Value::as_str)
            .ok_or(crate::localization::text(
                "ui.the_source_returned_no_ip_address",
            ))?
            .parse()
            .map_err(|_| {
                crate::localization::text("ui.the_source_returned_an_invalid_ip_address")
            })?;
        if address.is_ipv6() != ipv6 {
            return Err(crate::localization::text(
                "ui.the_source_returned_the_wrong_ip_address_family",
            )
            .into());
        }
        let location = json
            .get("location")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        Ok(Self { address, location })
    }
    #[must_use]
    pub fn display_text(&self) -> String {
        self.location.as_ref().map_or_else(
            || self.address.to_string(),
            |location| format!("{} ({location})", self.address),
        )
    }
}

pub type PublicIpResults = [Result<PublicIp, String>; 2];

/// An explicit, bounded lookup using the system route, independently of the local details worker.
pub struct PublicIpLookup {
    result: Receiver<PublicIpResults>,
}
impl PublicIpLookup {
    /// # Errors
    /// Returns a thread creation error. Dropping this handle never waits for HTTP.
    pub fn start() -> io::Result<Self> {
        let (sender, result) = mpsc::channel();
        thread::Builder::new()
            .name("public-ip".into())
            .spawn(move || {
                let result = [
                    fetch(PUBLIC_IPV4_SOURCE, false),
                    fetch(PUBLIC_IPV6_SOURCE, true),
                ];
                let _ = sender.send(result);
            })?;
        Ok(Self { result })
    }
    #[must_use]
    pub fn poll(&self) -> Option<PublicIpResults> {
        self.result.try_recv().ok()
    }
}

fn fetch(source: &str, ipv6: bool) -> Result<PublicIp, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(crate::http_client::tls_config())
        .timeout_global(Some(Duration::from_secs(5)))
        .max_redirects(0)
        .build()
        .into();
    let body = agent
        .get(source)
        .header(
            "User-Agent",
            concat!("TrafficMonitor-rs/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(16 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    PublicIp::from_response(&body, ipv6)
}
