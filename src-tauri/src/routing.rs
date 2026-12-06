//! Link routing: a link that would leave a service for the system browser
//! opens in another service of Portelo when it points to that service's site.

use serde::Serialize;
use url::Url;

use crate::config::AppConfig;

/// Asks the UI to show `service_id` at `url`.
pub const ROUTE_EVENT: &str = "open-in-service";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoutePayload {
    pub service_id: String,
    pub url: String,
}

/// The site a URL belongs to for routing: scheme, host without a leading
/// `www.`, and port. Only http and https URLs have one.
fn site(url: &Url) -> Option<(String, String, u16)> {
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    Some((url.scheme().to_string(), host, url.port_or_known_default()?))
}

/// Whether `url` is on the same site as the service URL `service_url`.
pub fn same_site(url: &Url, service_url: &str) -> bool {
    match (
        site(url),
        Url::parse(service_url).ok().as_ref().and_then(site),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Service that should open a link clicked in `source_id`, if any: an enabled
/// service other than the source whose address is on the link's site,
/// preferring one in the source's workspace, then the first in order.
pub fn route_target(config: &AppConfig, source_id: &str, url: &Url) -> Option<String> {
    if !config.route_links {
        return None;
    }
    let source_workspace = config
        .services
        .iter()
        .find(|s| s.id == source_id)
        .map(|s| s.workspace_id.as_str());
    let candidates: Vec<_> = config
        .services
        .iter()
        .filter(|s| s.id != source_id && !s.disabled && same_site(url, &s.url))
        .collect();
    candidates
        .iter()
        .find(|s| Some(s.workspace_id.as_str()) == source_workspace)
        .or_else(|| candidates.first())
        .map(|s| s.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Service;

    fn service(id: &str, workspace: &str, url: &str) -> Service {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "url": url, "workspaceId": workspace
        }))
        .unwrap()
    }

    fn config(services: Vec<Service>) -> AppConfig {
        AppConfig {
            services,
            ..AppConfig::default()
        }
    }

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn compares_sites() {
        assert!(same_site(
            &url("https://jira.example.com/browse/X-1"),
            "https://jira.example.com/"
        ));
        assert!(same_site(
            &url("https://www.notion.so/page"),
            "https://notion.so/"
        ));
        assert!(!same_site(
            &url("http://jira.example.com/"),
            "https://jira.example.com/"
        ));
        assert!(!same_site(
            &url("https://jira.example.com:8443/"),
            "https://jira.example.com/"
        ));
        assert!(!same_site(
            &url("https://evil-jira.example.com/"),
            "https://jira.example.com/"
        ));
        assert!(!same_site(
            &url("mailto:a@example.com"),
            "https://example.com/"
        ));
        assert!(!same_site(&url("https://example.com/"), "not a url"));
    }

    #[test]
    fn picks_the_service_that_owns_the_site() {
        let mut off = service("off", "w1", "https://jira.example.com/");
        off.disabled = true;
        let c = config(vec![
            service("slack", "w1", "https://app.slack.com/"),
            service("jira-home", "w2", "https://jira.example.com/"),
            off,
            service("jira-work", "w1", "https://jira.example.com/"),
        ]);
        let link = url("https://jira.example.com/browse/X-1");
        // Same workspace first, never a disabled one.
        assert_eq!(
            route_target(&c, "slack", &link).as_deref(),
            Some("jira-work")
        );
        // From another workspace, the first in order.
        assert_eq!(
            route_target(&c, "unknown", &link).as_deref(),
            Some("jira-home")
        );
        // A link to the source's own site is not routed to itself.
        assert_eq!(
            route_target(&c, "slack", &url("https://app.slack.com/x")),
            None
        );
        assert_eq!(
            route_target(&c, "slack", &url("https://other.example/")),
            None
        );

        let c = AppConfig {
            route_links: false,
            ..c
        };
        assert_eq!(route_target(&c, "slack", &link), None);
    }
}
