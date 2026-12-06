use url::Url;

use crate::error::{AppError, AppResult};

pub const MAX_URL_LEN: usize = 2048;
pub const MAX_NAME_LEN: usize = 60;

/// Ports that browser engines refuse to load ("bad ports" in the Fetch
/// standard). WebKitGTK blocks them silently, without a load error, so they
/// are rejected up front.
const BLOCKED_PORTS: &[u16] = &[
    1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102,
    103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465,
    512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993,
    995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668,
    6669, 6679, 6697, 10080,
];

/// Normalizes and validates a service URL typed by the user.
///
/// Accepts only `http` and `https` URLs with a host and without embedded
/// credentials. When the scheme is missing, `https://` is assumed, except for
/// loopback hosts where `http://` is the more likely intent.
pub fn normalize_service_url(input: &str) -> AppResult<Url> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AppError::UrlEmpty);
    }
    if trimmed.len() > MAX_URL_LEN {
        return Err(AppError::UrlTooLong(MAX_URL_LEN));
    }

    let candidate = if has_explicit_scheme(trimmed) {
        trimmed.to_string()
    } else if is_loopback_prefix(trimmed) {
        format!("http://{trimmed}")
    } else {
        format!("https://{trimmed}")
    };

    let url = Url::parse(&candidate).map_err(|e| AppError::UrlInvalid(e.to_string()))?;
    match url.scheme() {
        "http" | "https" => {}
        other => return Err(AppError::UrlScheme(other.to_string())),
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(AppError::UrlNoHost);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::UrlCredentials);
    }
    if let Some(port) = url.port().filter(|p| BLOCKED_PORTS.contains(p)) {
        return Err(AppError::UrlBlockedPort(port));
    }
    Ok(url)
}

/// Returns true when the input starts with `scheme:` and the part after the
/// colon is not a port number (so `localhost:3000` is not a scheme).
fn has_explicit_scheme(input: &str) -> bool {
    if input.contains("://") {
        return true;
    }
    let Some((scheme, rest)) = input.split_once(':') else {
        return false;
    };
    let valid_scheme = scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let looks_like_port = rest.chars().next().is_some_and(|c| c.is_ascii_digit());
    valid_scheme && !looks_like_port
}

fn is_loopback_prefix(input: &str) -> bool {
    let authority = input.split(['/', '?', '#']).next().unwrap_or_default();
    let host = if authority.starts_with('[') {
        authority.split_inclusive(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    }
    .to_ascii_lowercase();
    host == "localhost"
        || host.ends_with(".localhost")
        || host.starts_with("127.")
        || host == "[::1]"
}

/// Validates a workspace or service name and returns it trimmed.
pub fn normalize_name(input: &str) -> AppResult<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AppError::NameEmpty);
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err(AppError::NameTooLong(MAX_NAME_LEN));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_and_http() {
        assert_eq!(
            normalize_service_url("https://web.telegram.org/a/")
                .unwrap()
                .as_str(),
            "https://web.telegram.org/a/"
        );
        assert_eq!(
            normalize_service_url("http://grafana.lan:3000")
                .unwrap()
                .as_str(),
            "http://grafana.lan:3000/"
        );
    }

    #[test]
    fn adds_default_scheme() {
        assert_eq!(
            normalize_service_url("  app.slack.com ").unwrap().as_str(),
            "https://app.slack.com/"
        );
        assert_eq!(
            normalize_service_url("localhost:3000/d/abc")
                .unwrap()
                .as_str(),
            "http://localhost:3000/d/abc"
        );
        assert_eq!(
            normalize_service_url("127.0.0.1:8080").unwrap().as_str(),
            "http://127.0.0.1:8080/"
        );
    }

    #[test]
    fn rejects_other_schemes() {
        for input in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,hi",
            "ftp://example.com",
            "tauri://localhost",
        ] {
            assert!(
                matches!(normalize_service_url(input), Err(AppError::UrlScheme(_))),
                "{input} should be rejected"
            );
        }
    }

    #[test]
    fn rejects_empty_credentials_and_garbage() {
        assert!(matches!(
            normalize_service_url("   "),
            Err(AppError::UrlEmpty)
        ));
        assert!(matches!(
            normalize_service_url("https://user:pw@example.com"),
            Err(AppError::UrlCredentials)
        ));
        assert!(matches!(
            normalize_service_url("https://exa mple.com"),
            Err(AppError::UrlInvalid(_))
        ));
        assert!(matches!(
            normalize_service_url("http://127.0.0.1:9/"),
            Err(AppError::UrlBlockedPort(9))
        ));
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        assert!(matches!(
            normalize_service_url(&long),
            Err(AppError::UrlTooLong(_))
        ));
    }

    #[test]
    fn validates_names() {
        assert_eq!(normalize_name("  Work ").unwrap(), "Work");
        assert!(matches!(normalize_name(" "), Err(AppError::NameEmpty)));
        assert!(matches!(
            normalize_name(&"x".repeat(MAX_NAME_LEN + 1)),
            Err(AppError::NameTooLong(_))
        ));
    }

    #[test]
    fn handles_ipv6_and_local_names() {
        assert_eq!(
            normalize_service_url("[::1]:8080").unwrap().as_str(),
            "http://[::1]:8080/"
        );
        assert_eq!(
            normalize_service_url("app.localhost:5173")
                .unwrap()
                .as_str(),
            "http://app.localhost:5173/"
        );
        assert_eq!(
            normalize_service_url("https://[2001:db8::1]/")
                .unwrap()
                .as_str(),
            "https://[2001:db8::1]/"
        );
        // Only loopback names default to http.
        assert_eq!(
            normalize_service_url("grafana.lan:3000").unwrap().as_str(),
            "https://grafana.lan:3000/"
        );
    }

    #[test]
    fn treats_host_and_port_as_an_address_not_a_scheme() {
        assert_eq!(
            normalize_service_url("example.com:8443/path")
                .unwrap()
                .as_str(),
            "https://example.com:8443/path"
        );
        assert!(matches!(
            normalize_service_url("mailto:me@example.com"),
            Err(AppError::UrlScheme(_))
        ));
    }

    #[test]
    fn checks_every_blocked_port_but_allows_web_ports() {
        for port in BLOCKED_PORTS {
            assert!(
                matches!(
                    normalize_service_url(&format!("http://example.com:{port}")),
                    Err(AppError::UrlBlockedPort(p)) if p == *port
                ),
                "{port}"
            );
        }
        for port in [80, 443, 3000, 8080, 8443, 9443] {
            assert!(normalize_service_url(&format!("http://example.com:{port}")).is_ok());
        }
    }

    #[test]
    fn accepts_urls_up_to_the_limit() {
        let base = "https://example.com/";
        let exact = format!("{base}{}", "a".repeat(MAX_URL_LEN - base.len()));
        assert!(normalize_service_url(&exact).is_ok());
        assert!(matches!(
            normalize_service_url("https://"),
            Err(AppError::UrlInvalid(_) | AppError::UrlNoHost)
        ));
    }

    #[test]
    fn counts_name_length_in_characters() {
        let accented = "ñ".repeat(MAX_NAME_LEN);
        assert_eq!(normalize_name(&accented).unwrap(), accented);
        assert!(matches!(
            normalize_name(&"ñ".repeat(MAX_NAME_LEN + 1)),
            Err(AppError::NameTooLong(_))
        ));
    }
}
