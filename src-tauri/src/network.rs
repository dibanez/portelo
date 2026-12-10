//! Per-service network settings: the proxy its pages go through and the
//! user agent they announce.

use url::Url;

use crate::error::{AppError, AppResult};

pub const MAX_USER_AGENT_LEN: usize = 512;

/// Proxy schemes understood by GIO (WebKitGTK) and Chromium (WebView2).
#[cfg(not(target_os = "macos"))]
const PROXY_SCHEMES: &[&str] = &["http", "https", "socks", "socks4", "socks4a", "socks5"];
/// Network.framework (WKWebView) has no SOCKS4.
#[cfg(target_os = "macos")]
const PROXY_SCHEMES: &[&str] = &["http", "https", "socks", "socks5"];

/// How the engine reaches a proxy. WebKitGTK takes the address as it is.
#[cfg_attr(target_os = "linux", allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyProtocol {
    /// HTTP CONNECT, over plain TCP or (`https://`) over TLS.
    Http {
        tls: bool,
    },
    Socks4,
    Socks5,
}

/// A proxy address taken apart, as WebView2 and WKWebView need it.
#[cfg_attr(target_os = "linux", allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyEndpoint {
    pub protocol: ProxyProtocol,
    /// Host name or IP address, without brackets.
    pub host: String,
    pub port: u16,
}

#[cfg_attr(target_os = "linux", allow(dead_code))]
impl ProxyEndpoint {
    /// Parses an address `normalize_proxy` accepted. GIO's `socks` (SOCKS5,
    /// falling back to SOCKS4) is taken as SOCKS5.
    pub fn parse(proxy: &str) -> Option<Self> {
        let url = Url::parse(proxy).ok()?;
        let protocol = match url.scheme() {
            "http" => ProxyProtocol::Http { tls: false },
            "https" => ProxyProtocol::Http { tls: true },
            "socks4" | "socks4a" => ProxyProtocol::Socks4,
            "socks" | "socks5" => ProxyProtocol::Socks5,
            _ => return None,
        };
        let host = match url.host()? {
            url::Host::Domain(domain) => domain.to_string(),
            url::Host::Ipv4(ip) => ip.to_string(),
            url::Host::Ipv6(ip) => ip.to_string(),
        };
        Some(Self {
            protocol,
            host,
            port: url.port_or_known_default()?,
        })
    }

    /// The value of Chromium's `--proxy-server` switch.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn chromium_proxy_server(&self) -> String {
        let scheme = match self.protocol {
            ProxyProtocol::Http { tls: false } => "http",
            ProxyProtocol::Http { tls: true } => "https",
            ProxyProtocol::Socks4 => "socks4",
            ProxyProtocol::Socks5 => "socks5",
        };
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        format!("{scheme}://{host}:{}", self.port)
    }
}

/// Hosts that never go through the proxy: a proxy elsewhere cannot reach
/// services on this computer.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const PROXY_IGNORED_HOSTS: &[&str] = &["localhost", "127.0.0.0/8", "::1"];

/// Validates a proxy address typed by the user and returns it as
/// `scheme://host:port`; an empty input means "the system proxy" (`None`).
/// Without a scheme, `http://` is assumed.
pub fn normalize_proxy(input: &str) -> AppResult<Option<String>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let invalid = |reason: &str| AppError::ProxyInvalid(reason.to_string());
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };
    let url = Url::parse(&candidate).map_err(|e| invalid(&e.to_string()))?;
    let scheme = url.scheme().to_ascii_lowercase();
    if !PROXY_SCHEMES.contains(&scheme.as_str()) {
        return Err(invalid("unsupported scheme"));
    }
    let host = url
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| invalid("missing host"))?;
    // Credentials would be stored in plain text in the configuration.
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid("credentials are not supported"));
    }
    if !matches!(url.path(), "" | "/") || url.query().is_some() || url.fragment().is_some() {
        return Err(invalid("a proxy address has no path"));
    }
    let port = url
        .port_or_known_default()
        .ok_or_else(|| invalid("missing port"))?;
    Ok(Some(format!("{scheme}://{host}:{port}")))
}

/// Validates a custom user agent; an empty input means the engine's own.
pub fn normalize_user_agent(input: &str) -> AppResult<Option<String>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > MAX_USER_AGENT_LEN {
        return Err(AppError::UserAgentInvalid);
    }
    // It travels in an HTTP header: printable ASCII only.
    if !trimmed.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return Err(AppError::UserAgentInvalid);
    }
    Ok(Some(trimmed.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_proxies() {
        let ok = |input: &str| normalize_proxy(input).unwrap();
        assert_eq!(ok(""), None);
        assert_eq!(ok("  "), None);
        assert_eq!(
            ok("socks5://127.0.0.1:1080"),
            Some("socks5://127.0.0.1:1080".into())
        );
        assert_eq!(ok("proxy.lan:3128"), Some("http://proxy.lan:3128".into()));
        assert_eq!(ok("http://proxy.lan"), Some("http://proxy.lan:80".into()));
        assert_eq!(
            ok("HTTPS://Proxy.LAN/"),
            Some("https://proxy.lan:443".into())
        );
        assert_eq!(
            ok("socks5://[::1]:9050"),
            Some("socks5://[::1]:9050".into())
        );
    }

    #[test]
    fn rejects_bad_proxies() {
        for input in [
            "ftp://proxy.lan:21",
            "socks5://proxy.lan",
            "http://user:secret@proxy.lan:3128",
            "http://proxy.lan:3128/path",
            "http://proxy.lan:3128/?a=1",
            "http://:3128",
            "javascript:alert(1)",
        ] {
            let err = normalize_proxy(input).unwrap_err();
            assert_eq!(err.code(), "proxy_invalid", "{input}");
        }
    }

    #[test]
    fn takes_proxies_apart() {
        let endpoint = |proxy: &str| ProxyEndpoint::parse(proxy).unwrap();
        assert_eq!(
            endpoint("https://proxy.lan:443"),
            ProxyEndpoint {
                protocol: ProxyProtocol::Http { tls: true },
                host: "proxy.lan".into(),
                port: 443
            }
        );
        assert_eq!(endpoint("socks://[::1]:9050").host, "::1");
        assert_eq!(
            endpoint("socks://[::1]:9050").chromium_proxy_server(),
            "socks5://[::1]:9050"
        );
        assert_eq!(
            endpoint("socks4a://10.0.0.1:1080").chromium_proxy_server(),
            "socks4://10.0.0.1:1080"
        );
        assert_eq!(
            endpoint("http://proxy.lan:3128").chromium_proxy_server(),
            "http://proxy.lan:3128"
        );
        assert_eq!(ProxyEndpoint::parse("ftp://proxy.lan:21"), None);
    }

    #[test]
    fn validates_user_agents() {
        assert_eq!(normalize_user_agent(" ").unwrap(), None);
        assert_eq!(
            normalize_user_agent(" Mozilla/5.0 (X11; Linux x86_64) ").unwrap(),
            Some("Mozilla/5.0 (X11; Linux x86_64)".into())
        );
        assert!(normalize_user_agent("bad\r\nHeader: injected").is_err());
        assert!(normalize_user_agent("acentuación").is_err());
        assert!(normalize_user_agent(&"a".repeat(MAX_USER_AGENT_LEN + 1)).is_err());
        assert!(normalize_user_agent(&"a".repeat(MAX_USER_AGENT_LEN)).is_ok());
    }
}
