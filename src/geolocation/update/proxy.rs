//! The saved raw URI keeps curl's HTTP/SOCKS5 defaults instead of client-library defaults.
use std::io;
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid HTTP/SOCKS5 proxy URI")
}
fn decode(value: &str) -> io::Result<String> {
    let mut bytes = Vec::new();
    let mut input = value.as_bytes().iter().copied();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = input
                .next()
                .and_then(|v| char::from(v).to_digit(16))
                .ok_or_else(invalid)?;
            let low = input
                .next()
                .and_then(|v| char::from(v).to_digit(16))
                .ok_or_else(invalid)?;
            bytes.push(u8::try_from(high * 16 + low).map_err(|_| invalid())?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).map_err(|_| invalid())
}
pub(super) struct Configuration {
    pub proxy: Option<ureq::Proxy>,
    pub socks_credentials: Option<(String, String)>,
}
pub(super) fn configuration(raw: &str) -> io::Result<Configuration> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Configuration {
            proxy: None,
            socks_credentials: None,
        });
    }
    let (scheme, rest) = raw.split_once("://").unwrap_or(("http", raw));
    let scheme = scheme.to_ascii_lowercase();
    let protocol = match scheme.as_str() {
        "http" => ureq::ProxyProtocol::Http,
        "socks5" | "socks5h" => ureq::ProxyProtocol::Socks5,
        _ => return Err(invalid()),
    };
    let parsed = ureq::Proxy::new(&format!(
        "{}://{rest}",
        if scheme == "socks5h" {
            "socks5"
        } else {
            &scheme
        }
    ))
    .map_err(|_| invalid())?;
    let authority = parsed.uri().authority().ok_or_else(invalid)?;
    if authority.port().is_some() && authority.port_u16().is_none() {
        return Err(invalid());
    }
    let mut builder = ureq::Proxy::builder(protocol)
        .host(parsed.host())
        .port(authority.port_u16().unwrap_or(1080))
        .resolve_target(scheme == "socks5");
    let mut socks_credentials = None;
    if let Some((userinfo, _)) = authority.as_str().rsplit_once('@') {
        let (username, password) = userinfo.split_once(':').unwrap_or((userinfo, ""));
        let username = decode(username)?;
        let password = decode(password)?;
        if protocol == ureq::ProxyProtocol::Socks5 {
            if username.len() > 255 || password.len() > 255 {
                return Err(invalid());
            }
            socks_credentials = Some((username, password));
        } else {
            builder = builder.username(&username).password(&password);
        }
    }
    Ok(Configuration {
        proxy: Some(builder.build().map_err(|_| invalid())?),
        socks_credentials,
    })
}
