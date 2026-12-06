//! Navigation and new-window policy for remote service webviews.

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

/// Title for a popup window: always shows the origin it is displaying, so a
/// page cannot pass itself off as a Portelo or provider dialog.
pub fn popup_title(url: Option<&Url>, page_title: Option<&str>) -> String {
    let origin = match url {
        Some(u) if matches!(u.scheme(), "http" | "https") => {
            let host = u.host_str().unwrap_or_default();
            let lock = if u.scheme() == "https" {
                ""
            } else {
                " (no seguro)"
            };
            format!("{host}{lock}")
        }
        _ => "Ventana emergente".to_string(),
    };
    match page_title.map(str::trim).filter(|t| !t.is_empty()) {
        Some(title) => format!("{origin} — {title}"),
        None => origin,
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

#[cfg(test)]
mod tests {
    use super::*;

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
                Some("Portelo · Inicio de sesión")
            ),
            "evil.example — Portelo · Inicio de sesión"
        );
        assert_eq!(
            popup_title(Some(&url("http://intranet.lan/")), None),
            "intranet.lan (no seguro)"
        );
        assert_eq!(
            popup_title(Some(&url("about:blank")), None),
            "Ventana emergente"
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
}
