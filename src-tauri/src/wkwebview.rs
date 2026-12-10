//! WKWebView (macOS) handlers of a service webview: what WebKitGTK's
//! signals give on Linux, from WebKit's delegates and from scripts in the
//! page. wry owns the webview's delegates; Portelo puts its own navigation
//! delegate in front of wry's and passes it everything else.
//!
//! WebKit calls all of this on the main thread.

use std::ffi::c_void;

use block2::RcBlock;
use objc2::{
    define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel},
    DefinedClass, Encoding, MainThreadMarker, MainThreadOnly, Message, RefEncode,
};
use objc2_foundation::{
    ns_string, NSArray, NSError, NSNumber, NSObject, NSObjectNSKeyValueCoding, NSString,
    NSURLAuthenticationChallenge, NSURLCredential, NSURLErrorCancelled,
    NSURLSessionAuthChallengeDisposition,
};
use objc2_web_kit::{
    WKFindConfiguration, WKFindResult, WKNavigation, WKNavigationDelegate, WKWebView,
};
use tauri::{AppHandle, Manager, Runtime, Webview};
use url::Url;

use crate::{
    certificates::{CertificateInfo, CertificateProblem},
    config::ConfigStore,
    error::AppResult,
    views::{
        emit_find_result, emit_navigation, service_id_from_label, ViewManager, ViewStatus,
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

/// Puts Portelo's navigation delegate in front of wry's, for load failures
/// and certificates.
pub fn attach<R: Runtime>(webview: &Webview<R>) {
    let app = webview.app_handle().clone();
    let Some(service_id) = service_id_from_label(webview.label()).map(str::to_string) else {
        return;
    };
    let result = with_wk_webview(webview, move |view, mtm| {
        // SAFETY: reading and setting the delegate on the main thread.
        let original = unsafe { view.navigationDelegate() };
        let delegate = NavigationDelegate::new(mtm, original.as_deref(), app, service_id);
        // SAFETY: `navigationDelegate` is a weak property: the webview keeps
        // the delegate alive (and releases it with itself) as an associated
        // object.
        unsafe {
            view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            objc2::ffi::objc_setAssociatedObject(
                (view as *const WKWebView).cast_mut().cast(),
                std::ptr::addr_of!(DELEGATE_KEY).cast(),
                Retained::as_ptr(&delegate).cast_mut().cast(),
                objc2::ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            );
        }
    });
    if let Err(e) = result {
        log::warn!("cannot attach the navigation delegate: {e}");
    }
}

/// WebKit's answer to an authentication challenge.
type ChallengeHandler =
    block2::DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>;

/// Key of the associated object that keeps a webview's delegate alive.
static DELEGATE_KEY: u8 = 0;

/// Whether the service trusts a certificate: (host, fingerprint).
type TrustCheck = dyn Fn(&str, &str) -> bool;

/// What the delegate reports to Portelo.
struct NavigationIvars {
    /// wry's delegate, which keeps handling everything else.
    original: Option<Weak<ProtocolObject<dyn WKNavigationDelegate>>>,
    /// Whether the service trusts a certificate.
    trusts: Box<TrustCheck>,
    /// A page failed to load.
    failed: Box<dyn Fn(Failure)>,
}

/// A load failure of the main frame.
struct Failure {
    url: String,
    detail: String,
    /// The certificate the server presented, when it was rejected.
    certificate: Option<Vec<u8>>,
    /// Why the system rejected it (a Security framework error code).
    trust_error: Option<isize>,
    /// `true` when the failure is a rejected certificate.
    tls: bool,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PorteloNavigationDelegate"]
    #[ivars = NavigationIvars]
    struct NavigationDelegate;

    impl NavigationDelegate {
        /// What wry's delegate answers is answered too, by forwarding.
        #[unsafe(method(respondsToSelector:))]
        fn responds_to_selector(&self, selector: Sel) -> bool {
            // SAFETY: asks the superclass, as the method's own implementation.
            let own: bool = unsafe { msg_send![super(self), respondsToSelector: selector] };
            own || self
                .original()
                .is_some_and(|original| original.respondsToSelector(selector))
        }

        #[unsafe(method(forwardingTargetForSelector:))]
        fn forwarding_target(&self, _selector: Sel) -> *mut AnyObject {
            // wry keeps its delegate alive for as long as the webview.
            self.original()
                .map_or(std::ptr::null_mut(), |original| {
                    Retained::as_ptr(&original).cast_mut().cast()
                })
        }
    }

    unsafe impl NSObjectProtocol for NavigationDelegate {}

    unsafe impl WKNavigationDelegate for NavigationDelegate {
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn did_fail_provisional_navigation(
            &self,
            webview: &WKWebView,
            _navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.report_failure(webview, error);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn did_fail_navigation(
            &self,
            webview: &WKWebView,
            _navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.report_failure(webview, error);
        }

        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        fn did_receive_authentication_challenge(
            &self,
            webview: &WKWebView,
            challenge: &NSURLAuthenticationChallenge,
            handler: &ChallengeHandler,
        ) {
            self.answer_challenge(webview, challenge, handler);
        }
    }
);

impl NavigationDelegate {
    fn new<R: Runtime>(
        mtm: MainThreadMarker,
        original: Option<&ProtocolObject<dyn WKNavigationDelegate>>,
        app: AppHandle<R>,
        service_id: String,
    ) -> Retained<Self> {
        let (trust_app, trust_id) = (app.clone(), service_id.clone());
        let trusts = move |host: &str, fingerprint: &str| {
            trust_app
                .state::<ConfigStore>()
                .snapshot()
                .service(&trust_id)
                .is_ok_and(|service| service.trusts_certificate(host, fingerprint))
        };
        let failed = move |failure: Failure| report(&app, &service_id, failure);
        let this = Self::alloc(mtm).set_ivars(NavigationIvars {
            original: original.map(Weak::from),
            trusts: Box::new(trusts),
            failed: Box::new(failed),
        });
        // SAFETY: NSObject's designated initializer.
        unsafe { msg_send![super(this), init] }
    }

    fn original(&self) -> Option<Retained<ProtocolObject<dyn WKNavigationDelegate>>> {
        self.ivars().original.as_ref().and_then(Weak::load)
    }

    fn report_failure(&self, webview: &WKWebView, error: &NSError) {
        let domain = error.domain().to_string();
        let code = error.code();
        // Cancelled loads (another navigation, a download, a denied
        // navigation) are not failures the user needs to see.
        let cancelled = (domain == "NSURLErrorDomain" && code == NSURLErrorCancelled)
            || (domain == "WebKitErrorDomain" && matches!(code, 101 | 102));
        if cancelled {
            return;
        }
        let info = error.userInfo();
        let failing_url = info
            .objectForKey(ns_string!("NSErrorFailingURLStringKey"))
            .and_then(|url| url.downcast::<NSString>().ok())
            .map(|url| url.to_string())
            // SAFETY: a plain property read on the main thread.
            .or_else(|| {
                unsafe { webview.URL() }
                    .and_then(|url| url.absoluteString())
                    .map(|url| url.to_string())
            })
            .unwrap_or_default();
        // NSURLErrorSecureConnectionFailed and the certificate errors that
        // follow it (-1200 to -1206).
        let tls = domain == "NSURLErrorDomain" && (-1206..=-1200).contains(&code);
        let detail = error.localizedDescription().to_string();
        let trust = tls
            .then(|| info.objectForKey(ns_string!("NSURLErrorFailingURLPeerTrustErrorKey")))
            .flatten();
        let Some(trust) = trust else {
            (self.ivars().failed)(Failure {
                url: failing_url,
                detail,
                certificate: None,
                trust_error: None,
                tls,
            });
            return;
        };
        // The system's verdict tells a revoked certificate, which is never
        // trusted, from the others.
        let delegate = self.retain();
        let trust_pointer: *const SecTrust = Retained::as_ptr(&trust).cast();
        evaluate_trust(trust_pointer, move |trust_error| {
            let _keep_alive = &trust;
            (delegate.ivars().failed)(Failure {
                url: failing_url.clone(),
                detail: detail.clone(),
                certificate: leaf_certificate(trust_pointer),
                trust_error,
                tls,
            });
        });
    }

    /// A server certificate the service trusts is accepted; everything else
    /// gets WebKit's own handling (which rejects untrusted certificates), or
    /// wry's if it has an answer.
    fn answer_challenge(
        &self,
        webview: &WKWebView,
        challenge: &NSURLAuthenticationChallenge,
        handler: &ChallengeHandler,
    ) {
        let space = challenge.protectionSpace();
        let method = space.authenticationMethod();
        if &*method.to_string() == "NSURLAuthenticationMethodServerTrust" {
            // SAFETY: the server trust of a server trust challenge.
            let trust: *mut SecTrust = unsafe { msg_send![&*space, serverTrust] };
            // As `certificates::host_of` names it: IPv6 without brackets.
            let host = space
                .host()
                .to_string()
                .trim_matches(['[', ']'])
                .to_ascii_lowercase();
            let trusted = !trust.is_null()
                && leaf_certificate(trust).is_some_and(|der| {
                    (self.ivars().trusts)(&host, &crate::certificates::fingerprint(&der))
                });
            if trusted {
                // Even a certificate the user trusts is refused once revoked.
                let (space, handler) = (space.clone(), handler.copy());
                evaluate_trust(trust, move |trust_error| {
                    if trust_error == Some(ERR_SEC_CERTIFICATE_REVOKED) {
                        log::warn!("the trusted certificate of {host} is revoked");
                        handler.call((
                            NSURLSessionAuthChallengeDisposition::PerformDefaultHandling,
                            std::ptr::null_mut(),
                        ));
                        return;
                    }
                    log::info!("trusted certificate of {host}");
                    // SAFETY: a credential for the server's own trust object,
                    // kept alive by its protection space.
                    let trust: *mut SecTrust = unsafe { msg_send![&*space, serverTrust] };
                    let credential: Retained<NSURLCredential> = unsafe {
                        msg_send![objc2::class!(NSURLCredential), credentialForTrust: trust]
                    };
                    handler.call((
                        NSURLSessionAuthChallengeDisposition::UseCredential,
                        Retained::as_ptr(&credential).cast_mut(),
                    ));
                });
                return;
            }
        } else if let Some(original) = self.original() {
            let selector =
                objc2::sel!(webView:didReceiveAuthenticationChallenge:completionHandler:);
            if original.respondsToSelector(selector) {
                // SAFETY: wry's delegate implements the method, with this
                // signature.
                unsafe {
                    original.webView_didReceiveAuthenticationChallenge_completionHandler(
                        webview, challenge, handler,
                    )
                };
                return;
            }
        }
        handler.call((
            NSURLSessionAuthChallengeDisposition::PerformDefaultHandling,
            std::ptr::null_mut(),
        ));
    }
}

/// Shows Portelo's error card for a failed load.
fn report<R: Runtime>(app: &AppHandle<R>, service_id: &str, failure: Failure) {
    log::info!("service {service_id} failed to load: {}", failure.detail);
    let certificate = failure.certificate.as_deref().and_then(|der| {
        let config = app.state::<ConfigStore>().snapshot();
        certificate_info(
            &failure.url,
            der,
            failure.trust_error,
            config.service(service_id).ok(),
        )
    });
    let status = ViewStatus::Failed {
        code: if failure.tls {
            "tls_error"
        } else {
            "load_failed"
        }
        .to_string(),
        detail: failure.detail,
        url: failure.url,
        certificate: certificate.map(Box::new),
    };
    app.state::<ViewManager>()
        .set_status(app, service_id, status);
}

/// What the user needs to decide about a certificate WebKit rejected.
fn certificate_info(
    url: &str,
    der: &[u8],
    trust_error: Option<isize>,
    service: Option<&crate::config::Service>,
) -> Option<CertificateInfo> {
    let host = crate::certificates::host_of(&Url::parse(url).ok()?)?;
    let fingerprint = crate::certificates::fingerprint(der);
    let summary = crate::certificates::summarize(der);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    let mut problems = summary
        .as_ref()
        .map(|summary| summary.problems(&host, now, true))
        .unwrap_or_else(|| vec![CertificateProblem::Other]);
    if let Some(problem) = trust_error.and_then(trust_problem) {
        if !problems.contains(&problem) {
            problems.retain(|p| *p != CertificateProblem::Other);
            problems.push(problem);
        }
    }
    Some(CertificateInfo {
        changed: service.is_some_and(|s| s.trusts_other_certificate(&host, &fingerprint)),
        subject: summary.as_ref().and_then(|s| s.subject.clone()),
        issuer: summary.as_ref().and_then(|s| s.issuer.clone()),
        expires: summary
            .as_ref()
            .and_then(|s| s.not_after)
            .and_then(|end| crate::certificates::iso_date(end as f64)),
        problems,
        host,
        fingerprint,
    })
}

/// Security.framework's trust object (`SecTrustRef`).
#[repr(C)]
struct SecTrust {
    _private: [u8; 0],
}

// SAFETY: `SecTrustRef` is a pointer to the opaque `struct __SecTrust`.
unsafe impl RefEncode for SecTrust {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__SecTrust", &[]));
}

#[link(name = "Security", kind = "framework")]
extern "C" {
    fn SecTrustCopyCertificateChain(trust: *const SecTrust) -> *const c_void;
    fn SecCertificateCopyData(certificate: *const c_void) -> *const c_void;
    fn SecTrustEvaluateAsyncWithError(
        trust: *const SecTrust,
        queue: *const c_void,
        result: &block2::DynBlock<dyn Fn(*mut SecTrust, objc2::runtime::Bool, *const c_void)>,
    ) -> i32;
}

extern "C" {
    /// The main dispatch queue (`dispatch_get_main_queue()`).
    static _dispatch_main_q: c_void;
}

/// Security framework error codes (`SecBase.h`).
const ERR_SEC_CERTIFICATE_REVOKED: isize = -67820;
const ERR_SEC_HOST_NAME_MISMATCH: isize = -67602;
const ERR_SEC_CERTIFICATE_EXPIRED: isize = -67818;
const ERR_SEC_CERTIFICATE_NOT_VALID_YET: isize = -67819;
const ERR_SEC_NOT_TRUSTED: isize = -67843;

/// What a trust evaluation error says about the certificate.
fn trust_problem(code: isize) -> Option<CertificateProblem> {
    Some(match code {
        ERR_SEC_CERTIFICATE_REVOKED => CertificateProblem::Revoked,
        ERR_SEC_HOST_NAME_MISMATCH => CertificateProblem::OtherName,
        ERR_SEC_CERTIFICATE_EXPIRED => CertificateProblem::Expired,
        ERR_SEC_CERTIFICATE_NOT_VALID_YET => CertificateProblem::NotYetValid,
        ERR_SEC_NOT_TRUSTED => CertificateProblem::UnknownAuthority,
        _ => return None,
    })
}

/// Evaluates a server trust away from the main thread (it may check
/// revocation over the network) and calls `then` on the main thread with
/// the error code: `None` if the system trusts the certificate. Call it on
/// the main thread; `trust` must stay alive until `then` runs.
fn evaluate_trust(trust: *const SecTrust, then: impl Fn(Option<isize>) + 'static) {
    let block = RcBlock::new(
        move |_trust: *mut SecTrust, trusted: objc2::runtime::Bool, error: *const c_void| {
            let code = (!trusted.as_bool()).then(|| {
                if error.is_null() {
                    ERR_SEC_NOT_TRUSTED
                } else {
                    // SAFETY: the error of a failed evaluation is a CFError.
                    unsafe { CFErrorGetCode(error) }
                }
            });
            then(code);
        },
    );
    // SAFETY: called on the main thread, answering on the main queue.
    let status = unsafe {
        SecTrustEvaluateAsyncWithError(trust, std::ptr::addr_of!(_dispatch_main_q), &block)
    };
    if status != 0 {
        log::warn!("cannot evaluate a server certificate: error {status}");
        block.call((
            std::ptr::null_mut(),
            objc2::runtime::Bool::NO,
            std::ptr::null(),
        ));
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
    fn CFDataGetLength(data: *const c_void) -> isize;
    fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
    fn CFRelease(object: *const c_void);
    fn CFErrorGetCode(error: *const c_void) -> isize;
}

/// The DER bytes of the server's own certificate in a trust object.
fn leaf_certificate(trust: *const SecTrust) -> Option<Vec<u8>> {
    // SAFETY: Core Foundation objects created ("Copy") here are released
    // here; the certificate in the chain is only borrowed from it.
    unsafe {
        let chain = SecTrustCopyCertificateChain(trust);
        if chain.is_null() {
            return None;
        }
        let der = (CFArrayGetCount(chain) > 0)
            .then(|| SecCertificateCopyData(CFArrayGetValueAtIndex(chain, 0)))
            .filter(|data| !data.is_null())
            .map(|data| {
                let bytes = std::slice::from_raw_parts(
                    CFDataGetBytePtr(data),
                    CFDataGetLength(data).max(0) as usize,
                )
                .to_vec();
                CFRelease(data);
                bytes
            });
        CFRelease(chain);
        der
    }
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
