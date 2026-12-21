//! Navigation and new-window policy for remote service webviews.

use crate::i18n::{texts, Language};
use url::Url;

/// What to do with a top-level navigation inside a service webview.
#[derive(Debug, PartialEq, Eq)]
pub enum NavigationDecision {
    Allow,
    /// Hand the URL to the operating system (mail and phone links).
    OpenExternally,
    Deny,
}

pub fn navigation_decision(url: &Url) -> NavigationDecision {
    match url.scheme() {
        // `data:` is denied: a top-level data URL can render arbitrary content
        // (e.g. a fake sign-in form) without any origin to show the user.
        "http" | "https" | "about" | "blob" => NavigationDecision::Allow,
        "mailto" | "tel" => NavigationDecision::OpenExternally,
        _ => NavigationDecision::Deny,
    }
}

/// Stricter policy for sign-in popups: only real web origins (plus the
/// initial `about:blank`), so the window title can always name the origin.
pub fn popup_navigation_decision(url: &Url) -> NavigationDecision {
    match url.scheme() {
        "http" | "https" | "about" => NavigationDecision::Allow,
        "mailto" | "tel" => NavigationDecision::OpenExternally,
        _ => NavigationDecision::Deny,
    }
}

/// Title for a popup window: always names a real origin, so a page cannot
/// pass itself off as a Portelo or identity-provider dialog.
///
/// For http(s) pages it is "host — page title". Any other URL (the initial
/// `about:blank`, which the opener can fill with arbitrary markup and title)
/// ignores the page title and names the service that opened the popup.
pub fn popup_title(
    url: Option<&Url>,
    page_title: Option<&str>,
    opener_host: &str,
    language: Language,
) -> String {
    let text = texts(language);
    match url {
        Some(u) if matches!(u.scheme(), "http" | "https") => {
            let host = u.host_str().unwrap_or_default();
            let insecure = if u.scheme() == "https" {
                ""
            } else {
                text.not_secure
            };
            let origin = if insecure.is_empty() {
                host.to_string()
            } else {
                format!("{host} ({insecure})")
            };
            match page_title.map(str::trim).filter(|t| !t.is_empty()) {
                Some(title) => format!("{origin} — {title}"),
                None => origin,
            }
        }
        _ => format!("{} {opener_host}", text.popup_of),
    }
}

/// What to do when a service page asks for a new window (`target=_blank`,
/// `window.open`).
#[derive(Debug, PartialEq, Eq)]
pub enum NewWindowDecision {
    /// Open a Portelo popup window that shares the service profile. Used for
    /// sign-in flows that depend on `window.opener`.
    PopupWithSession,
    /// Open the URL in the system browser.
    SystemBrowser,
    OpenExternally,
    Deny,
}

/// Identity providers whose sign-in popups must keep the opener relationship
/// and the service session.
const AUTH_POPUP_HOSTS: &[&str] = &[
    "accounts.google.com",
    "login.microsoftonline.com",
    "login.live.com",
    "appleid.apple.com",
    "github.com",
    "gitlab.com",
    "auth.atlassian.com",
    "id.atlassian.com",
];

pub fn new_window_decision(url: &Url) -> NewWindowDecision {
    match url.scheme() {
        // `window.open("")` is commonly followed by assigning the sign-in URL.
        "about" => NewWindowDecision::PopupWithSession,
        "http" | "https" => {
            let host = url.host_str().unwrap_or_default();
            if AUTH_POPUP_HOSTS.contains(&host) {
                NewWindowDecision::PopupWithSession
            } else {
                NewWindowDecision::SystemBrowser
            }
        }
        "mailto" | "tel" => NewWindowDecision::OpenExternally,
        _ => NewWindowDecision::Deny,
    }
}

/// Whether `host` is the opener's site: the same host, or a subdomain of the
/// opener's parent domain (`files.slack.com` for `app.slack.com`).
fn same_site(host: &str, opener_host: &str) -> bool {
    if host == opener_host {
        return true;
    }
    let labels: Vec<&str> = opener_host.rsplitn(3, '.').collect();
    if labels.len() < 2 {
        return false;
    }
    let site = format!("{}.{}", labels[1], labels[0]);
    host == site || host.ends_with(&format!(".{site}"))
}

/// Where the first http(s) page of a popup opened blank should load.
///
/// Some services (Slack among them) open links with `window.open()` and then
/// set the location of the blank window. Such a link belongs in the system
/// browser, like a `target=_blank` link; only sign-in pages and the
/// service's own pages stay in the popup.
pub fn blank_popup_decision(url: &Url, opener_host: &str) -> NewWindowDecision {
    match url.scheme() {
        "http" | "https" => {
            let host = url.host_str().unwrap_or_default();
            if AUTH_POPUP_HOSTS.contains(&host) || same_site(host, opener_host) {
                NewWindowDecision::PopupWithSession
            } else {
                NewWindowDecision::SystemBrowser
            }
        }
        _ => NewWindowDecision::PopupWithSession,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_popup_sends_links_to_the_system_browser() {
        let opener = "app.slack.com";
        for link in [
            "https://example.com/article",
            "https://slack-redir.net/link?url=https%3A%2F%2Fexample.com",
            "http://news.example.org/",
            "https://notslack.com/",
        ] {
            assert_eq!(
                blank_popup_decision(&url(link), opener),
                NewWindowDecision::SystemBrowser,
                "{link}"
            );
        }
        for page in [
            "https://accounts.google.com/o/oauth2",
            "https://app.slack.com/huddle",
            "https://files.slack.com/files-pri/x",
            "https://slack.com/oauth",
            "about:blank",
        ] {
            assert_eq!(
                blank_popup_decision(&url(page), opener),
                NewWindowDecision::PopupWithSession,
                "{page}"
            );
        }
    }

    #[test]
    fn same_site_needs_a_parent_domain() {
        assert!(same_site("localhost", "localhost"));
        assert!(!same_site("example.com", "localhost"));
        assert!(same_site("mail.google.com", "mail.google.com"));
        assert!(same_site("google.com", "mail.google.com"));
        assert!(!same_site("evilgoogle.com", "mail.google.com"));
    }

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn navigation_policy() {
        assert_eq!(
            navigation_decision(&url("https://app.slack.com/")),
            NavigationDecision::Allow
        );
        assert_eq!(
            navigation_decision(&url("mailto:a@b.c")),
            NavigationDecision::OpenExternally
        );
        assert_eq!(
            navigation_decision(&url("file:///etc/passwd")),
            NavigationDecision::Deny
        );
        assert_eq!(
            navigation_decision(&url("slack://open")),
            NavigationDecision::Deny
        );
        assert_eq!(
            navigation_decision(&url("data:text/html,<form>")),
            NavigationDecision::Deny
        );
    }

    #[test]
    fn popup_policy_and_title() {
        assert_eq!(
            popup_navigation_decision(&url("https://evil.example/login")),
            NavigationDecision::Allow
        );
        assert_eq!(
            popup_navigation_decision(&url("blob:https://a.b/x")),
            NavigationDecision::Deny
        );
        assert_eq!(
            popup_navigation_decision(&url("data:text/html,x")),
            NavigationDecision::Deny
        );
        assert_eq!(
            popup_title(
                Some(&url("https://evil.example/login")),
                Some("Portelo · Inicio de sesión"),
                "app.slack.com",
                Language::Es
            ),
            "evil.example — Portelo · Inicio de sesión"
        );
        assert_eq!(
            popup_title(
                Some(&url("http://intranet.lan/")),
                None,
                "app.slack.com",
                Language::Es
            ),
            "intranet.lan (no seguro)"
        );
        // Content written into about:blank by the opener must not set the title.
        assert_eq!(
            popup_title(
                Some(&url("about:blank")),
                Some("Google · Iniciar sesión"),
                "app.slack.com",
                Language::Es
            ),
            "Ventana emergente de app.slack.com"
        );
    }

    #[test]
    fn new_window_policy() {
        assert_eq!(
            new_window_decision(&url("https://accounts.google.com/o/oauth2")),
            NewWindowDecision::PopupWithSession
        );
        assert_eq!(
            new_window_decision(&url("about:blank")),
            NewWindowDecision::PopupWithSession
        );
        assert_eq!(
            new_window_decision(&url("https://example.com/article")),
            NewWindowDecision::SystemBrowser
        );
        assert_eq!(
            new_window_decision(&url("javascript:alert(1)")),
            NewWindowDecision::Deny
        );
    }

    #[test]
    fn every_identity_provider_opens_a_session_popup() {
        for host in AUTH_POPUP_HOSTS {
            assert_eq!(
                new_window_decision(&url(&format!("https://{host}/login"))),
                NewWindowDecision::PopupWithSession,
                "{host}"
            );
        }
    }

    #[test]
    fn lookalike_hosts_go_to_the_system_browser() {
        for lookalike in [
            "https://accounts.google.com.evil.example/",
            "https://evil-accounts.google.com.example/",
            "https://login.microsoftonline.com.attacker.io/",
            "https://githubusercontent.com/",
        ] {
            assert_eq!(
                new_window_decision(&url(lookalike)),
                NewWindowDecision::SystemBrowser,
                "{lookalike}"
            );
        }
    }

    #[test]
    fn mail_and_phone_links_open_externally_everywhere() {
        for link in ["mailto:a@b.c", "tel:+34600000000"] {
            assert_eq!(
                navigation_decision(&url(link)),
                NavigationDecision::OpenExternally
            );
            assert_eq!(
                popup_navigation_decision(&url(link)),
                NavigationDecision::OpenExternally
            );
            assert_eq!(
                new_window_decision(&url(link)),
                NewWindowDecision::OpenExternally
            );
        }
    }

    #[test]
    fn denies_dangerous_schemes_for_new_windows() {
        for link in [
            "file:///etc/passwd",
            "data:text/html,x",
            "blob:https://a.b/x",
            "tg://resolve",
        ] {
            assert_eq!(
                new_window_decision(&url(link)),
                NewWindowDecision::Deny,
                "{link}"
            );
        }
    }

    #[test]
    fn popup_titles_ignore_blank_page_titles() {
        assert_eq!(
            popup_title(
                Some(&url("https://login.example/")),
                Some("   "),
                "x",
                Language::Es
            ),
            "login.example"
        );
        assert_eq!(
            popup_title(None, Some("Fake"), "app.slack.com", Language::Es),
            "Ventana emergente de app.slack.com"
        );
        assert_eq!(
            popup_title(
                Some(&url("blob:https://a.b/x")),
                Some("Fake"),
                "app.slack.com",
                Language::Es
            ),
            "Ventana emergente de app.slack.com"
        );
    }
}
