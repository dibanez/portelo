//! WebView2 (Windows) handlers of a service webview: what WebKitGTK's
//! signals give on Linux, from WebView2's events. Microphone, camera and
//! notification permissions go through Tauri's cross-platform handler
//! (`views::permission_handler`).
//!
//! WebView2 calls these handlers on the main thread, one at a time.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use tauri::{AppHandle, Manager, Runtime, Webview};
use url::Url;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, BrowserProcessExitedEventHandler,
    ClearBrowsingDataCompletedHandler, CoTaskMemPWSTR, FaviconChangedEventHandler,
    FindMatchCountChangedEventHandler, FindStartCompletedHandler, GetFaviconCompletedHandler,
    HistoryChangedEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NotificationReceivedEventHandler, ServerCertificateErrorDetectedEventHandler,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows_core::{Interface, HSTRING, PWSTR};

use crate::{
    certificates::{CertificateInfo, CertificateProblem},
    config::ConfigStore,
    error::AppResult,
    views::{
        emit_find_result, emit_navigation, forward_shortcut, has_icon, service_id_from_label,
        store_page_favicon, ViewManager, ViewStatus, MAX_FIND_MATCHES,
    },
};

/// Removes everything the service's pages stored (cookies, storage, cache)
/// from its profile, then runs `then`.
pub fn clear_data<R: Runtime>(
    webview: &Webview<R>,
    then: impl FnOnce() + Send + 'static,
) -> AppResult<()> {
    webview.with_webview(move |platform| {
        let controller = platform.controller();
        // SAFETY: WebView2 calls on the main thread, with its own objects.
        let result = unsafe {
            controller
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_13>()?.Profile())
                .and_then(|profile| profile.cast::<ICoreWebView2Profile2>())
                .and_then(|profile| {
                    profile.ClearBrowsingDataAll(&ClearBrowsingDataCompletedHandler::create(
                        Box::new(move |result| {
                            result?;
                            then();
                            Ok(())
                        }),
                    ))
                })
        };
        if let Err(e) = result {
            log::warn!("cannot clear the data of a service: {e}");
        }
    })?;
    Ok(())
}

/// Attaches the handlers to a service webview. Failures are logged: the
/// service still works, without the feature that could not be attached.
pub fn attach<R: Runtime>(webview: &Webview<R>) {
    let app = webview.app_handle().clone();
    let Some(service_id) = service_id_from_label(webview.label()).map(str::to_string) else {
        return;
    };
    let result = webview.with_webview(move |platform| {
        let controller = platform.controller();
        if let Err(e) = unsafe { attach_to(&controller, app, service_id) } {
            log::warn!("cannot attach WebView2 handlers: {e}");
        }
    });
    if let Err(e) = result {
        log::warn!("cannot reach the WebView2 controller: {e}");
    }
}

unsafe fn attach_to<R: Runtime>(
    controller: &ICoreWebView2Controller,
    app: AppHandle<R>,
    service_id: String,
) -> windows_core::Result<()> {
    let core = controller.CoreWebView2()?;
    let mut token = 0i64;

    // The page being loaded in the main frame: a load failure or a
    // certificate error is only shown for it, not for a frame or a resource.
    let pending = Rc::new(RefCell::new(String::new()));
    {
        let pending = pending.clone();
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    *pending.borrow_mut() = take_string(|s| args.Uri(s));
                }
                Ok(())
            })),
            &mut token,
        )?;
    }

    // Load failures show Portelo's error card instead of WebView2's page.
    {
        let (app, id, pending) = (app.clone(), service_id.clone(), pending.clone());
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut success = windows_core::BOOL::default();
                args.IsSuccess(&mut success)?;
                if success.as_bool() {
                    return Ok(());
                }
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                args.WebErrorStatus(&mut status)?;
                // Cancelled loads (another navigation, a download, a denied
                // navigation) are not failures, and certificate errors were
                // shown by the handler below.
                if is_cancelled(status) || certificate_problems(status).is_some() {
                    return Ok(());
                }
                let url = pending.borrow().clone();
                if url.is_empty() || url.starts_with("about:") {
                    return Ok(());
                }
                log::info!("service {id} failed to load: WebView2 error {}", status.0);
                let failure = ViewStatus::Failed {
                    code: "load_failed".to_string(),
                    detail: error_name(status).to_string(),
                    url,
                    certificate: None,
                };
                app.state::<ViewManager>().set_status(&app, &id, failure);
                Ok(())
            })),
            &mut token,
        )?;
    }

    // Certificates: a certificate the user trusts for this service is let
    // through; any other one shows Portelo's error card.
    if let Ok(core14) = core.cast::<ICoreWebView2_14>() {
        let (app, id, pending) = (app.clone(), service_id.clone(), pending.clone());
        core14.add_ServerCertificateErrorDetected(
            &ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let uri = take_string(|s| args.RequestUri(s));
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                args.ErrorStatus(&mut status)?;
                let config = app.state::<ConfigStore>().snapshot();
                let service = config.service(&id).ok();
                let info = certificate_info(&uri, &args.ServerCertificate()?, status, service);
                if let (Some(info), Some(service)) = (&info, service) {
                    if info.can_be_trusted()
                        && service.trusts_certificate(&info.host, &info.fingerprint)
                    {
                        log::info!("service {id}: trusted certificate of {}", info.host);
                        // Remembered by WebView2 until Portelo restarts.
                        args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW)?;
                        return Ok(());
                    }
                }
                args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                if *pending.borrow() != uri {
                    log::info!("service {id}: blocked a resource with a rejected certificate");
                    return Ok(());
                }
                let failure = ViewStatus::Failed {
                    code: "tls_error".to_string(),
                    detail: error_name(status).to_string(),
                    url: uri,
                    certificate: info.map(Box::new),
                };
                app.state::<ViewManager>().set_status(&app, &id, failure);
                Ok(())
            })),
            &mut token,
        )?;
    }

    // Back and forward availability, for the toolbar buttons.
    {
        let (app, id) = (app.clone(), service_id.clone());
        core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(core) = sender else { return Ok(()) };
                let (mut back, mut forward) =
                    (windows_core::BOOL::default(), windows_core::BOOL::default());
                core.CanGoBack(&mut back)?;
                core.CanGoForward(&mut forward)?;
                emit_navigation(&app, &id, back.as_bool(), forward.as_bool());
                Ok(())
            })),
            &mut token,
        )?;
    }

    // Silenced services (or "do not disturb", their workspace's hours or a
    // pomodoro) show no notifications.
    if let Ok(core24) = core.cast::<ICoreWebView2_24>() {
        let (app, id) = (app.clone(), service_id.clone());
        core24.add_NotificationReceived(
            &NotificationReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                if crate::quiet::silenced(&app, &id) {
                    log::debug!("notification of service {id} silenced");
                    // Handled without showing anything.
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    }

    // Find in page: the match count, for the find bar.
    if let Ok(find) = core.cast::<ICoreWebView2_28>().and_then(|core| core.Find()) {
        let (app, id) = (app.clone(), service_id.clone());
        find.add_MatchCountChanged(
            &FindMatchCountChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(find) = sender {
                    emit_find_result(&app, &id, match_count(&find));
                }
                Ok(())
            })),
            &mut token,
        )?;
    }

    // The favicon the page loads, kept when the service has no icon yet.
    if let Ok(core15) = core.cast::<ICoreWebView2_15>() {
        let (app, id) = (app.clone(), service_id.clone());
        core15.add_FaviconChanged(
            &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                if has_icon(&app, &id) {
                    return Ok(());
                }
                let Some(core15) = sender.and_then(|core| core.cast::<ICoreWebView2_15>().ok())
                else {
                    return Ok(());
                };
                let (app, id) = (app.clone(), id.clone());
                core15.GetFavicon(
                    COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                    &GetFaviconCompletedHandler::create(Box::new(move |result, stream| {
                        result?;
                        if let Some(png) = stream.and_then(|stream| read_stream(&stream)) {
                            if !png.is_empty() && !has_icon(&app, &id) {
                                store_page_favicon(&app, &id, &png);
                            }
                        }
                        Ok(())
                    })),
                )
            })),
            &mut token,
        )?;
    }

    // Portelo shortcuts take precedence over the page's own.
    {
        let app = app.clone();
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                args.KeyEventKind(&mut kind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }
                let mut key = 0u32;
                args.VirtualKey(&mut key)?;
                let Some(name) = crate::shortcuts::windows_key_name(key) else {
                    return Ok(());
                };
                let pressed = |vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| {
                    GetKeyState(i32::from(vk.0)) < 0
                };
                if let Some(shortcut) = crate::shortcuts::shortcut_for(
                    name,
                    pressed(VK_CONTROL),
                    pressed(VK_SHIFT),
                    pressed(VK_MENU),
                ) {
                    forward_shortcut(&app, shortcut);
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

/// Mutes or unmutes the sound of a service's pages.
pub fn set_audio_muted<R: Runtime>(webview: &Webview<R>, muted: bool) -> AppResult<()> {
    webview.with_webview(move |platform| {
        let result = unsafe {
            platform
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_8>())
                .and_then(|core8| core8.SetIsMuted(muted))
        };
        if let Err(e) = result {
            log::warn!("cannot mute the service: {e}");
        }
    })?;
    Ok(())
}

/// Finds `query` in a service's page, as `views::find_in_page` describes.
/// WebView2 highlights every match and scrolls to the active one; its own
/// find bar stays hidden.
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
    webview.with_webview(move |platform| {
        let result =
            unsafe { find_in(&platform.controller(), &query, backwards, again, &app, &id) };
        if let Err(e) = result {
            // Runtimes older than 1.0.2849 have no find API.
            log::warn!("cannot find in the page of service {id}: {e}");
            if !query.is_empty() {
                emit_find_result(&app, &id, 0);
            }
        }
    })?;
    Ok(())
}

unsafe fn find_in<R: Runtime>(
    controller: &ICoreWebView2Controller,
    query: &str,
    backwards: bool,
    again: bool,
    app: &AppHandle<R>,
    id: &str,
) -> windows_core::Result<()> {
    let core = controller.CoreWebView2()?;
    let find = core.cast::<ICoreWebView2_28>()?.Find()?;
    if query.is_empty() {
        return find.Stop();
    }
    if again {
        return if backwards {
            find.FindPrevious()
        } else {
            find.FindNext()
        };
    }
    let options = core
        .cast::<ICoreWebView2_2>()?
        .Environment()?
        .cast::<ICoreWebView2Environment15>()?
        .CreateFindOptions()?;
    options.SetFindTerm(&HSTRING::from(query))?;
    options.SetIsCaseSensitive(false)?;
    options.SetShouldMatchWord(false)?;
    options.SetShouldHighlightAllMatches(true)?;
    options.SetSuppressDefaultFindDialog(true)?;
    let (started, app, id) = (find.clone(), app.clone(), id.to_string());
    find.Start(
        &options,
        &FindStartCompletedHandler::create(Box::new(move |result| {
            result?;
            // A new search starts at the first match; going backwards
            // starts at the last one, as on Linux.
            if backwards {
                started.FindPrevious()?;
            }
            // The count event only fires when the count changes.
            emit_find_result(&app, &id, match_count(&started));
            Ok(())
        })),
    )
}

/// Matches of the current search, capped as on Linux.
unsafe fn match_count(find: &ICoreWebView2Find) -> u32 {
    let mut count = 0i32;
    let _ = find.MatchCount(&mut count);
    u32::try_from(count).unwrap_or(0).min(MAX_FIND_MATCHES)
}

/// How long to wait for the browser process to end before going on anyway.
const BROWSER_EXIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Runs `then` on the main thread once the browser process of the webview's
/// profile has ended, which happens after its last webview is closed: only
/// then can the profile start again with other browser arguments. Call it
/// before closing the webview. Should the end not be reported, `then` runs
/// after a few seconds anyway.
pub fn when_browser_exits<R: Runtime>(webview: &Webview<R>, then: impl FnOnce() + Send + 'static) {
    type Pending = std::sync::Arc<std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>>;
    static NEXT_WATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let watch = NEXT_WATCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Runs on the main thread, where the environment is kept.
    let pending: Pending = std::sync::Arc::new(std::sync::Mutex::new(Some(Box::new(move || {
        stop_watching(watch);
        then();
    }))));
    let run = |pending: &Pending| {
        let then = pending.lock().ok().and_then(|mut then| then.take());
        if let Some(then) = then {
            then();
        }
    };

    let (on_exit, exit_app) = (pending.clone(), webview.app_handle().clone());
    let registered = webview.with_webview(move |platform| {
        let result = unsafe {
            platform
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_2>()?.Environment())
                .and_then(|environment| environment.cast::<ICoreWebView2Environment5>())
                .and_then(|environment| {
                    let mut token = 0i64;
                    environment.add_BrowserProcessExited(
                        &BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
                            // Not from inside WebView2's own event.
                            let on_exit = on_exit.clone();
                            let _ = exit_app.run_on_main_thread(move || run(&on_exit));
                            Ok(())
                        })),
                        &mut token,
                    )?;
                    // wry lets go of the environment with the webview: keep
                    // it, or the event never comes.
                    WATCHED.with(|watched| {
                        watched.borrow_mut().insert(watch, (environment, token));
                    });
                    Ok(())
                })
        };
        if let Err(e) = result {
            log::warn!("cannot follow the WebView2 browser process: {e}");
        }
    });
    if let Err(e) = registered {
        log::warn!("cannot reach the WebView2 controller: {e}");
    }

    let app = webview.app_handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(BROWSER_EXIT_TIMEOUT);
        let _ = app.run_on_main_thread(move || run(&pending));
    });
}

thread_local! {
    /// The environments `when_browser_exits` waits on, with their handler
    /// tokens (main thread).
    static WATCHED: RefCell<HashMap<u64, (ICoreWebView2Environment5, i64)>> =
        RefCell::new(HashMap::new());
}

/// Lets go of an environment `when_browser_exits` was waiting on.
fn stop_watching(watch: u64) {
    let watched = WATCHED.with(|watched| watched.borrow_mut().remove(&watch));
    if let Some((environment, token)) = watched {
        // SAFETY: the handler this call added, on the main thread.
        let _ = unsafe { environment.remove_BrowserProcessExited(token) };
    }
}

/// Goes back or forward in a service's history.
pub fn history_step<R: Runtime>(webview: &Webview<R>, forward: bool) -> AppResult<()> {
    webview.with_webview(move |platform| {
        let result = unsafe {
            platform.controller().CoreWebView2().and_then(|core| {
                if forward {
                    core.GoForward()
                } else {
                    core.GoBack()
                }
            })
        };
        if let Err(e) = result {
            log::warn!("cannot move in the service history: {e}");
        }
    })?;
    Ok(())
}

/// Reads a whole stream (a favicon: a few kilobytes), up to a sane limit.
unsafe fn read_stream(stream: &windows::Win32::System::Com::IStream) -> Option<Vec<u8>> {
    const LIMIT: usize = 4 * 1024 * 1024;
    let mut data = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let mut read = 0u32;
        stream
            .Read(
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                Some(&mut read),
            )
            .ok()
            .ok()?;
        if read == 0 {
            return Some(data);
        }
        data.extend_from_slice(&chunk[..read as usize]);
        if data.len() > LIMIT {
            return None;
        }
    }
}

/// Reads a string WebView2 allocates, freeing it.
unsafe fn take_string(read: impl FnOnce(*mut PWSTR) -> windows_core::Result<()>) -> String {
    let mut value = PWSTR::null();
    if read(&mut value).is_err() {
        return String::new();
    }
    CoTaskMemPWSTR::from(value).to_string()
}

fn is_cancelled(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> bool {
    status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
}

/// Why WebView2 rejected a certificate; `None` if the error is not about the
/// server's certificate.
fn certificate_problems(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> Option<CertificateProblem> {
    match status {
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT => {
            Some(CertificateProblem::OtherName)
        }
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED => {
            Some(CertificateProblem::Expired)
        }
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED => {
            Some(CertificateProblem::Revoked)
        }
        // Mostly an authority Windows does not know (self-signed, private CA).
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => {
            Some(CertificateProblem::UnknownAuthority)
        }
        _ => None,
    }
}

fn error_name(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> &'static str {
    match status {
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "host name not resolved",
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT => "cannot connect",
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE => "server unreachable",
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "timeout",
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "connection reset",
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "disconnected",
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED => "redirect failed",
        s if s == COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE => {
            "invalid server response"
        }
        s if certificate_problems(s).is_some() => "certificate rejected",
        _ => "load failed",
    }
}

/// What the user needs to decide about a certificate WebView2 rejected.
unsafe fn certificate_info(
    uri: &str,
    certificate: &ICoreWebView2Certificate,
    status: COREWEBVIEW2_WEB_ERROR_STATUS,
    service: Option<&crate::config::Service>,
) -> Option<CertificateInfo> {
    let host = crate::certificates::host_of(&Url::parse(uri).ok()?)?;
    let pem = take_string(|s| certificate.ToPemEncoding(s));
    let fingerprint = crate::certificates::fingerprint(&crate::certificates::pem_to_der(&pem)?);
    let mut problems: Vec<CertificateProblem> = certificate_problems(status).into_iter().collect();
    let (mut valid_from, mut valid_to) = (0f64, 0f64);
    let _ = certificate.ValidFrom(&mut valid_from);
    let _ = certificate.ValidTo(&mut valid_to);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or_default();
    // WebView2 reports a certificate that is not valid yet as expired.
    if valid_from > now && problems.contains(&CertificateProblem::Expired) {
        problems = vec![CertificateProblem::NotYetValid];
    }
    let non_empty = |s: String| (!s.is_empty()).then_some(s);
    Some(CertificateInfo {
        changed: service.is_some_and(|s| s.trusts_other_certificate(&host, &fingerprint)),
        subject: non_empty(take_string(|s| certificate.Subject(s))),
        issuer: non_empty(take_string(|s| certificate.Issuer(s))),
        expires: crate::certificates::iso_date(valid_to),
        problems,
        host,
        fingerprint,
    })
}
