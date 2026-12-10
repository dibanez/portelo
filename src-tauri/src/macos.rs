//! macOS specifics: the "Go" menu with the keyboard shortcuts, and what
//! Portelo does with a service's WKWebView beyond what Tauri offers.

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Manager, Runtime, Webview,
};

use block2::RcBlock;
use objc2::{rc::Retained, runtime::AnyObject, MainThreadMarker, Message};
use objc2_foundation::{
    ns_string, NSArray, NSError, NSNumber, NSObject, NSObjectNSKeyValueCoding, NSString,
};
use objc2_web_kit::{WKFindConfiguration, WKFindResult, WKWebView};

use crate::{
    config::ConfigStore,
    error::AppResult,
    i18n::texts,
    shortcuts::Shortcut,
    views::{
        emit_find_result, emit_navigation, forward_shortcut, service_id_from_label,
        MAX_FIND_MATCHES,
    },
};

/// Runs `f` with the service's WKWebView, on the main thread.
fn with_wk_webview<R: Runtime>(
    webview: &Webview<R>,
    f: impl FnOnce(&WKWebView, MainThreadMarker) + Send + 'static,
) -> AppResult<()> {
    webview.with_webview(move |platform| {
        let view = platform.inner().cast::<WKWebView>();
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        // SAFETY: `inner` is the service's WKWebView (wry's subclass of it),
        // alive while this runs on the main thread.
        if let Some(view) = unsafe { view.as_ref() } {
            f(view, mtm);
        }
    })?;
    Ok(())
}

/// Counts the matches of a search in the page text (case-insensitive, as
/// the search itself), up to the cap the find bar shows, and clears the
/// selection so that a new search starts at the top of the page.
fn count_matches_script(query: &str) -> String {
    let query = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "(function (q) {{\
           var text = ((document.body && document.body.innerText) || '').toLowerCase();\
           var n = 0, i = 0;\
           while (n < {MAX_FIND_MATCHES} && (i = text.indexOf(q, i)) !== -1) {{ n++; i += q.length; }}\
           var selection = window.getSelection(); if (selection) selection.removeAllRanges();\
           return n;\
         }})({query}.toLowerCase())"
    )
}

/// Finds `query` in a service's page, as `views::find_in_page` describes.
/// WKWebView selects the match and scrolls to it; the count comes from the
/// page text, since WebKit does not give it.
pub fn find<R: Runtime>(
    webview: &Webview<R>,
    query: String,
    backwards: bool,
    again: bool,
) -> AppResult<()> {
    let app = webview.app_handle().clone();
    let id = service_id_from_label(webview.label())
        .unwrap_or_default()
        .to_string();
    with_wk_webview(webview, move |view, mtm| {
        if query.is_empty() {
            let clear = NSString::from_str(
                "window.getSelection() && window.getSelection().removeAllRanges()",
            );
            // SAFETY: plain script evaluation on the main thread.
            unsafe { view.evaluateJavaScript_completionHandler(&clear, None) };
            return;
        }
        let search = NSString::from_str(&query);
        // SAFETY: a new configuration, used on the main thread.
        let configuration = unsafe {
            let configuration = WKFindConfiguration::new(mtm);
            configuration.setBackwards(backwards);
            configuration.setCaseSensitive(false);
            configuration.setWraps(true);
            configuration
        };
        if again {
            find_string(view, &search, &configuration);
            return;
        }
        let view_ref: Retained<WKWebView> = view.retain();
        let count = NSString::from_str(&count_matches_script(&query));
        let handler = RcBlock::new(move |result: *mut AnyObject, _error: *mut NSError| {
            // SAFETY: the script returns a number (an NSNumber), or nothing
            // if the page refused to run it.
            let matches = unsafe { result.as_ref() }
                .and_then(|result| result.downcast_ref::<NSNumber>())
                .map(|n| n.unsignedIntValue().min(MAX_FIND_MATCHES))
                .unwrap_or(0);
            emit_find_result(&app, &id, matches);
            if matches > 0 {
                find_string(&view_ref, &search, &configuration);
            }
        });
        // SAFETY: script evaluation on the main thread; the handler runs on
        // the main thread too.
        unsafe { view.evaluateJavaScript_completionHandler(&count, Some(&handler)) };
    })
}

/// Network.framework, which WKWebsiteDataStore takes proxies from.
mod network_framework {
    use std::ffi::c_char;

    use objc2_foundation::NSObject;

    #[allow(non_camel_case_types)]
    pub type nw_object_t = *mut NSObject;

    #[link(name = "Network", kind = "framework")]
    extern "C" {
        pub fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> nw_object_t;
        pub fn nw_tls_create_options() -> nw_object_t;
        pub fn nw_proxy_config_create_http_connect(
            endpoint: nw_object_t,
            tls_options: nw_object_t,
        ) -> nw_object_t;
        pub fn nw_proxy_config_create_socksv5(endpoint: nw_object_t) -> nw_object_t;
        pub fn nw_proxy_config_add_excluded_domain(config: nw_object_t, domain: *const c_char);
        pub fn nw_release(object: nw_object_t);
    }
}

/// Hosts on this computer, which never go through the proxy.
const LOCAL_HOSTS: &[&str] = &["localhost", "127.0.0.1", "::1"];

/// The proxy configuration for `proxy`, or `None` if it cannot be built.
fn proxy_configuration(proxy: &str) -> Option<Retained<NSObject>> {
    use crate::network::{ProxyEndpoint, ProxyProtocol};
    use network_framework::*;
    use std::ffi::CString;

    let endpoint = ProxyEndpoint::parse(proxy)?;
    let host = CString::new(endpoint.host).ok()?;
    let port = CString::new(endpoint.port.to_string()).ok()?;
    // SAFETY: Network.framework objects are created, configured and released
    // as its C API describes; the returned configuration is owned.
    unsafe {
        let nw_endpoint = nw_endpoint_create_host(host.as_ptr(), port.as_ptr());
        if nw_endpoint.is_null() {
            return None;
        }
        let config = match endpoint.protocol {
            ProxyProtocol::Http { tls } => {
                let tls_options = if tls {
                    nw_tls_create_options()
                } else {
                    std::ptr::null_mut()
                };
                let config = nw_proxy_config_create_http_connect(nw_endpoint, tls_options);
                if !tls_options.is_null() {
                    nw_release(tls_options);
                }
                config
            }
            ProxyProtocol::Socks5 => nw_proxy_config_create_socksv5(nw_endpoint),
            ProxyProtocol::Socks4 => std::ptr::null_mut(),
        };
        nw_release(nw_endpoint);
        if config.is_null() {
            return None;
        }
        for host in LOCAL_HOSTS {
            if let Ok(host) = CString::new(*host) {
                nw_proxy_config_add_excluded_domain(config, host.as_ptr());
            }
        }
        Retained::from_raw(config)
    }
}

/// Sets the proxy of the service's data store (shared with its popups) and
/// the user agent of its webview. `None` means the system proxy and the
/// engine's own user agent.
pub fn apply_network<R: Runtime>(
    webview: &Webview<R>,
    proxy: Option<String>,
    user_agent: Option<String>,
) -> AppResult<()> {
    with_wk_webview(webview, move |view, _| {
        let configurations: Retained<NSArray<NSObject>> =
            match proxy.as_deref().map(|p| (p, proxy_configuration(p))) {
                Some((_, Some(config))) => NSArray::from_retained_slice(&[config]),
                Some((proxy, None)) => {
                    log::warn!("cannot use the proxy {proxy}");
                    NSArray::new()
                }
                None => NSArray::new(),
            };
        let agent = user_agent.as_deref().map(NSString::from_str);
        // SAFETY: both are documented, settable properties (the data store's
        // `proxyConfigurations` since macOS 14), set on the main thread.
        unsafe {
            view.setCustomUserAgent(agent.as_deref());
            view.configuration()
                .websiteDataStore()
                .setValue_forKey(Some(&configurations), ns_string!("proxyConfigurations"));
        }
    })
}

fn find_string(view: &WKWebView, search: &NSString, configuration: &WKFindConfiguration) {
    let done = RcBlock::new(|_result: std::ptr::NonNull<WKFindResult>| {});
    // SAFETY: called on the main thread with live objects.
    unsafe {
        view.findString_withConfiguration_completionHandler(search, Some(configuration), &done)
    };
}

/// Tells the interface whether the service can go back and forward.
pub fn emit_navigation_state<R: Runtime>(webview: &Webview<R>) {
    let app = webview.app_handle().clone();
    let Some(id) = service_id_from_label(webview.label()).map(str::to_string) else {
        return;
    };
    let result = webview.with_webview(move |platform| {
        let view = platform.inner().cast::<objc2::runtime::AnyObject>();
        if view.is_null() {
            return;
        }
        // SAFETY: `inner` is the service's WKWebView, alive while this runs
        // on the main thread; both are plain BOOL properties.
        let (back, forward): (bool, bool) = unsafe {
            let view = &*view;
            (
                objc2::msg_send![view, canGoBack],
                objc2::msg_send![view, canGoForward],
            )
        };
        emit_navigation(&app, &id, back, forward);
    });
    if let Err(e) = result {
        log::warn!("cannot read the history of service: {e}");
    }
}

const GO_MENU_PREFIX: &str = "go:";

/// Adds the "Go" menu, with Portelo's keyboard shortcuts, to the standard
/// macOS menu bar. Menu shortcuts work wherever the focus is, so they also
/// reach Portelo while a service page has it.
pub fn install_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    app.set_menu(build_menu(app)?)?;
    app.on_menu_event(|app, event| {
        let Some(action) = event.id().as_ref().strip_prefix(GO_MENU_PREFIX) else {
            return;
        };
        if let Some(shortcut) = Shortcut::from_action(action) {
            forward_shortcut(app, shortcut);
        }
    });
    Ok(())
}

/// Rebuilds the menu bar in the current language.
#[cfg_attr(test, allow(dead_code))]
pub fn refresh_menu<R: Runtime>(app: &AppHandle<R>) {
    match build_menu(app) {
        Ok(menu) => {
            if let Err(e) = app.set_menu(menu) {
                log::warn!("cannot update the menu bar: {e}");
            }
        }
        Err(e) => log::warn!("cannot build the menu bar: {e}"),
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let language = app.state::<ConfigStore>().snapshot().language();
    let text = &texts(language).menu;
    let menu = Menu::default(app)?;
    let go = Submenu::new(app, text.go, true)?;
    for (index, (shortcut, accelerator)) in
        crate::shortcuts::menu_shortcuts().into_iter().enumerate()
    {
        // Workspaces start a group of their own.
        if index > 0
            && matches!(
                shortcut,
                Shortcut::Workspace(1) | Shortcut::NextService | Shortcut::ZoomIn
            )
        {
            go.append(&PredefinedMenuItem::separator(app)?)?;
        }
        let label = match shortcut {
            Shortcut::Workspace(n) => format!("{} {n}", text.workspace),
            Shortcut::NextService => text.next_service.to_string(),
            Shortcut::PreviousService => text.previous_service.to_string(),
            Shortcut::Reload => text.reload.to_string(),
            Shortcut::Find => text.find.to_string(),
            Shortcut::QuickSwitch => text.quick_switch.to_string(),
            Shortcut::ZoomIn => text.zoom_in.to_string(),
            Shortcut::ZoomOut => text.zoom_out.to_string(),
            Shortcut::ZoomReset => text.zoom_reset.to_string(),
            Shortcut::Back => text.back.to_string(),
            Shortcut::Forward => text.forward.to_string(),
        };
        let item = MenuItem::with_id(
            app,
            format!("{GO_MENU_PREFIX}{}", shortcut.action()),
            label,
            true,
            Some(accelerator.as_str()),
        )?;
        go.append(&item)?;
    }
    // After File, Edit and View; before Window and Help.
    let position = menu.items()?.len().saturating_sub(2);
    menu.insert(&go, position)?;
    Ok(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_script_quotes_the_query() {
        let script = count_matches_script("it's \"x\"\n");
        assert!(script.ends_with(r#"})("it's \"x\"\n".toLowerCase())"#));
        assert!(script.contains(&format!("n < {MAX_FIND_MATCHES}")));
    }
}
