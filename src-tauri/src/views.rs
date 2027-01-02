//! Lifecycle of the service webviews embedded in the main window.
//!
//! Each service gets a child webview created on first use, with its own
//! persistent browsing profile. Loaded webviews are kept (hidden) when the
//! user switches services, until they are explicitly unloaded.

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::Instant,
};

use serde::{Deserialize, Serialize};
#[cfg(not(target_os = "linux"))]
use tauri::webview::{PermissionKind, PermissionResponse};
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent},
    AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, Runtime, Webview,
    WebviewBuilder, WebviewUrl,
};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::{
    certificates::CertificateInfo,
    config::ConfigStore,
    error::{AppError, AppResult},
    navigation::{
        blank_popup_decision, navigation_decision, new_window_decision, popup_navigation_decision,
        popup_title, NavigationDecision, NewWindowDecision,
    },
};

pub const MAIN_WINDOW: &str = "main";
pub const MAIN_WEBVIEW: &str = "main";
const SERVICE_LABEL_PREFIX: &str = "service-";
const POPUP_LABEL_PREFIX: &str = "popup-";
/// A service whose web process crashes again within this time after being
/// loaded again shows an error instead of loading once more.
#[cfg(target_os = "linux")]
const CRASH_RELOAD_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);
pub const STATUS_EVENT: &str = "service-status";
pub const TITLE_EVENT: &str = "service-title";
pub const ICON_EVENT: &str = "service-icon";
pub const FIND_EVENT: &str = "find-result";
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub const NOTIFICATION_EVENT: &str = "notification-clicked";
pub const NAVIGATION_EVENT: &str = "service-navigation";
/// Gives service webviews fake microphones and cameras (end-to-end tests).
#[cfg(target_os = "linux")]
const MOCK_MEDIA_ENV: &str = "PORTELO_MOCK_MEDIA";
/// Loads retried with a certificate the user trusts before giving up.
#[cfg(target_os = "linux")]
const MAX_TRUSTED_RELOADS: u32 = 3;
/// Matches counted by find in page; the UI shows "1000+" beyond it.
pub(crate) const MAX_FIND_MATCHES: u32 = 1000;

// Service pages are not Tauri pages. Tauri puts its own scripts in every
// webview: `window.isTauri` and its IPC bridge (`__TAURI_INTERNALS__`,
// `window.ipc`). Service pages need none of them, and some sites change when
// they see them: Telegram Web takes itself for its desktop app, stops using
// its service worker (which serves its emoji and media) and turns the
// browser cursor off. On Linux and macOS they are removed before the service
// loads (`attach_platform_handlers`); WebView2 cannot remove them, so Windows
// only gets the cursor back (TELEGRAM_CURSOR_FIX_JS).

/// Restores the browser-style cursor in Telegram Web on Windows.
///
/// Telegram Web detects `window.isTauri` and sets `body.is-tauri
/// { --custom-cursor: default }`. Unsetting the variable lets every rule fall
/// back to its own default (pointer, text, arrows), and the drag classes
/// (`cursor-grabbing`, `cursor-ew-resize`) keep their cursors. It runs before
/// the document is parsed and on every navigation, so there is no
/// arrow-cursor flash.
#[cfg(target_os = "windows")]
const TELEGRAM_CURSOR_FIX_JS: &str = r#"
(function () {
  function inject() {
    if (document.getElementById('portelo-cursor-fix')) return;
    var style = document.createElement('style');
    style.id = 'portelo-cursor-fix';
    style.textContent = 'html body.is-tauri:not(.cursor-grabbing):not(.cursor-ew-resize){--custom-cursor:initial}';
    var target = document.head || document.documentElement;
    if (target) {
      target.appendChild(style);
    } else {
      document.addEventListener('DOMContentLoaded', inject);
    }
  }
  inject();
})();
"#;

/// Content area rectangle in logical pixels, relative to the window.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum ViewStatus {
    Loading,
    Loaded,
    Failed {
        code: String,
        detail: String,
        url: String,
        /// The rejected certificate, for `tls_error`.
        #[serde(skip_serializing_if = "Option::is_none")]
        certificate: Option<Box<CertificateInfo>>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPayload {
    pub service_id: String,
    /// `None` means the webview is not loaded.
    pub status: Option<ViewStatus>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TitlePayload {
    service_id: String,
    title: String,
}

#[derive(Default)]
struct ViewState {
    views: HashMap<String, ViewStatus>,
    active: Option<String>,
    bounds: Option<Bounds>,
    /// A Portelo dialog is open over the content area, so webviews must hide.
    overlay_open: bool,
    /// When each loaded service stopped being the visible one.
    inactive_since: HashMap<String, Instant>,
    /// Services whose webview is closed and waits to be created again
    /// (`recreate`): showing them must not create it meanwhile.
    #[cfg(target_os = "windows")]
    recreating: std::collections::HashSet<String>,
}

impl ViewState {
    /// Changes the visible service, recording when the previous one went idle.
    fn set_active(&mut self, service_id: Option<&str>) {
        if self.active.as_deref() == service_id {
            return;
        }
        if let Some(previous) = self.active.take() {
            self.inactive_since.insert(previous, Instant::now());
        }
        if let Some(id) = service_id {
            self.inactive_since.remove(id);
        }
        self.active = service_id.map(str::to_string);
    }
}

#[derive(Default)]
pub struct ViewManager {
    state: Mutex<ViewState>,
    popup_counter: AtomicU64,
}

pub(crate) fn service_label(id: &str) -> String {
    format!("{SERVICE_LABEL_PREFIX}{id}")
}

pub(crate) fn service_id_from_label(label: &str) -> Option<&str> {
    label.strip_prefix(SERVICE_LABEL_PREFIX)
}

impl ViewManager {
    fn lock(&self) -> std::sync::MutexGuard<'_, ViewState> {
        self.state.lock().expect("view state lock poisoned")
    }

    pub fn statuses(&self) -> HashMap<String, ViewStatus> {
        self.lock().views.clone()
    }

    /// Loaded services that are not on screen, with the time they went idle.
    pub fn inactive_since(&self) -> HashMap<String, Instant> {
        let state = self.lock();
        let now = Instant::now();
        state
            .views
            .keys()
            .filter(|id| state.active.as_deref() != Some(id.as_str()))
            .map(|id| (id.clone(), *state.inactive_since.get(id).unwrap_or(&now)))
            .collect()
    }

    /// Makes `service_id` the visible service, creating its webview on first use.
    pub fn show<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        bounds: Bounds,
    ) -> AppResult<()> {
        // Nothing of a service loads while Portelo is locked.
        if app
            .try_state::<crate::lock::Lock>()
            .is_some_and(|lock| lock.is_locked())
        {
            return Err(AppError::Locked);
        }
        let store = app.state::<ConfigStore>();
        let service = store.snapshot().service(service_id)?.clone();
        if service.disabled {
            return Err(AppError::ServiceDisabled(service_id.to_string()));
        }
        let needs_webview = {
            let mut state = self.lock();
            state.set_active(Some(service_id));
            state.bounds = Some(bounds);
            let exists = app.get_webview(&service_label(service_id)).is_some();
            if !exists {
                state
                    .views
                    .insert(service_id.to_string(), ViewStatus::Loading);
            }
            // `reopen` creates the webview of a service being recreated.
            #[cfg(target_os = "windows")]
            let exists = exists || state.recreating.contains(service_id);
            !exists
        };
        if needs_webview {
            let url = Url::parse(&service.url).map_err(|e| AppError::UrlInvalid(e.to_string()))?;
            if let Err(err) = self.create_webview(app, &service, url, bounds) {
                self.lock().views.remove(service_id);
                emit_status(app, service_id, None);
                return Err(err);
            }
            emit_status(app, service_id, Some(ViewStatus::Loading));
        }
        self.sync_layout(app);
        Ok(())
    }

    pub fn set_bounds<R: Runtime>(&self, app: &AppHandle<R>, bounds: Bounds) {
        self.lock().bounds = Some(bounds);
        self.sync_layout(app);
    }

    pub fn set_overlay_open<R: Runtime>(&self, app: &AppHandle<R>, open: bool) {
        self.lock().overlay_open = open;
        self.sync_layout(app);
    }

    /// Hides every service webview, e.g. when the selected workspace is empty.
    pub fn clear_active<R: Runtime>(&self, app: &AppHandle<R>) {
        self.lock().set_active(None);
        self.sync_layout(app);
    }

    pub fn reload<R: Runtime>(&self, app: &AppHandle<R>, service_id: &str) -> AppResult<()> {
        match app.get_webview(&service_label(service_id)) {
            Some(webview) => {
                webview.reload()?;
                Ok(())
            }
            None => Err(AppError::Webview("service is not loaded".to_string())),
        }
    }

    /// Navigates back to the configured URL, recreating the webview if needed.
    pub fn retry<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        bounds: Bounds,
    ) -> AppResult<()> {
        let Some(webview) = app.get_webview(&service_label(service_id)) else {
            return self.show(app, service_id, bounds);
        };
        let service = app
            .state::<ConfigStore>()
            .snapshot()
            .service(service_id)?
            .clone();
        let url = Url::parse(&service.url).map_err(|e| AppError::UrlInvalid(e.to_string()))?;
        self.set_status(app, service_id, ViewStatus::Loading);
        {
            let mut state = self.lock();
            state.set_active(Some(service_id));
            state.bounds = Some(bounds);
        }
        webview.navigate(url)?;
        self.sync_layout(app);
        Ok(())
    }

    /// Navigates a loaded webview to a new configured URL (service edited).
    pub fn navigate_if_loaded<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        url: Url,
    ) -> AppResult<()> {
        if let Some(webview) = app.get_webview(&service_label(service_id)) {
            self.set_status(app, service_id, ViewStatus::Loading);
            webview.navigate(url)?;
            self.sync_layout(app);
        }
        Ok(())
    }

    /// Applies a zoom level to a loaded service; others get it when created.
    pub fn set_zoom<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        level: f64,
    ) -> AppResult<()> {
        if let Some(webview) = app.get_webview(&service_label(service_id)) {
            webview.set_zoom(level)?;
        }
        Ok(())
    }

    /// Mutes or unmutes the sound of a loaded service; others get it when created.
    pub fn set_audio_muted<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        muted: bool,
    ) -> AppResult<()> {
        match app.get_webview(&service_label(service_id)) {
            Some(webview) => set_audio_muted(&webview, muted),
            None => Ok(()),
        }
    }

    /// Applies a new proxy and user agent to a loaded service and reloads it;
    /// others get them when created.
    pub fn set_network<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        proxy: Option<String>,
        user_agent: Option<String>,
    ) -> AppResult<()> {
        let Some(webview) = app.get_webview(&service_label(service_id)) else {
            return Ok(());
        };
        // A page that failed to load (perhaps for lack of the proxy) is
        // loaded again; otherwise the current page reloads.
        let failed_url = match self.lock().views.get(service_id) {
            Some(ViewStatus::Failed { url, .. }) => Url::parse(url).ok(),
            _ => None,
        };
        #[cfg(target_os = "windows")]
        {
            // WebView2 takes the proxy when it starts the browser process of
            // the profile, so the view is created again once that ends.
            let _ = (proxy, user_agent);
            let url = failed_url.or_else(|| webview.url().ok());
            self.recreate(app, service_id, &webview, url)
        }
        #[cfg(not(target_os = "windows"))]
        {
            apply_network(&webview, proxy, user_agent)?;
            self.set_status(app, service_id, ViewStatus::Loading);
            match failed_url {
                Some(url) => webview.navigate(url)?,
                None => webview.reload()?,
            }
            self.sync_layout(app);
            Ok(())
        }
    }

    /// Closes a service's webview and creates it again, at `url` (or the
    /// service's address), once WebView2 has ended the profile's browser
    /// process. The service shows as loading meanwhile.
    #[cfg(target_os = "windows")]
    fn recreate<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        webview: &Webview<R>,
        url: Option<Url>,
    ) -> AppResult<()> {
        self.set_status(app, service_id, ViewStatus::Loading);
        self.lock().recreating.insert(service_id.to_string());
        crate::media::cancel_service(app, service_id);
        close_popups(app, service_id);
        let (reopen_app, id) = (app.clone(), service_id.to_string());
        crate::webview2::when_browser_exits(webview, move || {
            reopen_app
                .state::<ViewManager>()
                .reopen(&reopen_app, &id, url);
        });
        if let Err(e) = webview.close() {
            self.lock().recreating.remove(service_id);
            return Err(e.into());
        }
        Ok(())
    }

    /// Second half of `recreate`.
    #[cfg(target_os = "windows")]
    fn reopen<R: Runtime>(&self, app: &AppHandle<R>, service_id: &str, url: Option<Url>) {
        // The service may have been unloaded, deleted or shown again since.
        let bounds = {
            let mut state = self.lock();
            state.recreating.remove(service_id);
            if !state.views.contains_key(service_id) {
                return;
            }
            state.bounds
        };
        if app.get_webview(&service_label(service_id)).is_some() {
            return;
        }
        let created =
            app.state::<ConfigStore>()
                .snapshot()
                .service(service_id)
                .cloned()
                .and_then(|service| {
                    let url = match url {
                        Some(url) => url,
                        None => Url::parse(&service.url)
                            .map_err(|e| AppError::UrlInvalid(e.to_string()))?,
                    };
                    let bounds = bounds.unwrap_or(Bounds {
                        x: 0.0,
                        y: 0.0,
                        width: 1.0,
                        height: 1.0,
                    });
                    self.create_webview(app, &service, url, bounds)
                });
        if let Err(e) = created {
            log::warn!("cannot reopen service {service_id}: {e}");
            self.lock().views.remove(service_id);
            emit_status(app, service_id, None);
        }
        self.sync_layout(app);
    }

    /// The certificate a service failed to load with, and the page it was
    /// loading, while its error is on screen.
    pub fn rejected_certificate(&self, service_id: &str) -> Option<(CertificateInfo, String)> {
        match self.lock().views.get(service_id) {
            Some(ViewStatus::Failed {
                certificate: Some(certificate),
                url,
                ..
            }) => Some((certificate.as_ref().clone(), url.clone())),
            _ => None,
        }
    }

    /// Records a load failure, as the platform handlers do (tests).
    #[cfg(test)]
    pub fn record_failure(&self, service_id: &str, status: ViewStatus) {
        self.lock().views.insert(service_id.to_string(), status);
    }

    /// Finds `query` in the page of a loaded service. `again` moves to the
    /// next (or previous) match of the current search. The match count
    /// arrives as a `find-result` event; an empty query ends the search.
    pub fn find<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        query: String,
        backwards: bool,
        again: bool,
    ) -> AppResult<()> {
        let webview = loaded_webview(app, service_id)?;
        find_in_page(&webview, query, backwards, again)
    }

    /// Ends find in page and gives the keyboard focus back to the service.
    pub fn stop_find<R: Runtime>(&self, app: &AppHandle<R>, service_id: &str) -> AppResult<()> {
        let webview = loaded_webview(app, service_id)?;
        find_in_page(&webview, String::new(), false, false)?;
        webview.set_focus()?;
        Ok(())
    }

    /// Goes back (or forward) in the history of a loaded service.
    pub fn navigate_history<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        forward: bool,
    ) -> AppResult<()> {
        history_step(&loaded_webview(app, service_id)?, forward)
    }

    /// Destroys the webview to free resources. The profile stays on disk.
    /// Hides every service at once (Portelo was locked), and closes their
    /// sign-in windows; or shows the visible one again.
    pub fn apply_lock<R: Runtime>(&self, app: &AppHandle<R>, locked: bool) {
        if locked {
            let loaded: Vec<String> = self.lock().views.keys().cloned().collect();
            for id in loaded {
                close_popups(app, &id);
            }
        }
        self.sync_layout(app);
    }

    /// Applies a service's new custom CSS and JavaScript to its loaded
    /// webview, which loads its page again; an unloaded one gets them when
    /// it is created.
    pub fn apply_custom_code<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
    ) -> AppResult<()> {
        let Some(webview) = app.get_webview(&service_label(service_id)) else {
            return Ok(());
        };
        #[cfg(not(target_os = "windows"))]
        let service = app
            .state::<ConfigStore>()
            .snapshot()
            .service(service_id)?
            .clone();
        #[cfg(target_os = "linux")]
        {
            let scripts = crate::customize::scripts(&service);
            webview.with_webview(move |platform| {
                use webkit2gtk::{UserContentManagerExt, WebViewExt};
                let view = platform.inner();
                if let Some(manager) = view.user_content_manager() {
                    manager.remove_all_scripts();
                    add_custom_scripts(&manager, &scripts);
                }
                view.reload();
            })?;
        }
        #[cfg(target_os = "macos")]
        crate::wkwebview::apply_custom_code(
            &webview,
            crate::customize::scripts(&service),
            service.audio_muted,
        )?;
        #[cfg(target_os = "windows")]
        {
            // WebView2 cannot drop the scripts of `initialization_script`:
            // the webview is created again, on the page it shows.
            let url = webview.url().ok();
            self.recreate(app, service_id, &webview, url)
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.set_status(app, service_id, ViewStatus::Loading);
            Ok(())
        }
    }

    /// Clears everything a loaded service stored (cookies, storage, cache),
    /// which signs it out, and opens its address again. Its settings stay.
    pub fn clear_data<R: Runtime>(&self, app: &AppHandle<R>, service_id: &str) -> AppResult<()> {
        let Some(webview) = app.get_webview(&service_label(service_id)) else {
            return Err(AppError::ServiceNotLoaded(service_id.to_string()));
        };
        let url = Url::parse(
            &app.state::<ConfigStore>()
                .snapshot()
                .service(service_id)?
                .url,
        )
        .map_err(|e| AppError::UrlInvalid(e.to_string()))?;
        crate::media::cancel_service(app, service_id);
        close_popups(app, service_id);
        self.set_status(app, service_id, ViewStatus::Loading);
        let (app, id) = (app.clone(), service_id.to_string());
        let reopen = move || {
            log::info!("cleared the data of service {id}");
            if let Some(webview) = app.get_webview(&service_label(&id)) {
                if let Err(e) = webview.navigate(url) {
                    log::warn!("cannot reopen service {id}: {e}");
                }
            }
        };
        #[cfg(target_os = "linux")]
        webview.with_webview(move |platform| {
            use webkit2gtk::{WebViewExt, WebsiteDataManagerExtManual, WebsiteDataTypes};
            match platform.inner().website_data_manager() {
                Some(manager) => manager.clear(
                    WebsiteDataTypes::ALL,
                    gtk::glib::TimeSpan(0),
                    None::<&gtk::gio::Cancellable>,
                    move |result| {
                        if let Err(e) = result {
                            log::warn!("cannot clear the data of a service: {e}");
                        }
                        reopen();
                    },
                ),
                None => log::warn!("a service has no website data manager"),
            }
        })?;
        #[cfg(target_os = "windows")]
        crate::webview2::clear_data(&webview, reopen)?;
        #[cfg(target_os = "macos")]
        crate::wkwebview::clear_data(&webview, reopen)?;
        Ok(())
    }

    pub fn unload<R: Runtime>(&self, app: &AppHandle<R>, service_id: &str) -> AppResult<()> {
        {
            let mut state = self.lock();
            state.views.remove(service_id);
            state.inactive_since.remove(service_id);
        }
        crate::media::cancel_service(app, service_id);
        close_popups(app, service_id);
        if let Some(webview) = app.get_webview(&service_label(service_id)) {
            webview.close()?;
        }
        emit_status(app, service_id, None);
        Ok(())
    }

    pub(crate) fn set_status<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service_id: &str,
        status: ViewStatus,
    ) {
        let changed = {
            let mut state = self.lock();
            match state.views.get_mut(service_id) {
                // A finished load after a failure must not hide the error.
                Some(ViewStatus::Failed { .. }) if status == ViewStatus::Loaded => false,
                Some(current) if *current != status => {
                    *current = status.clone();
                    true
                }
                _ => false,
            }
        };
        if changed {
            emit_status(app, service_id, Some(status));
            self.sync_layout(app);
        }
    }

    /// Shows the active webview at the content bounds and hides the rest.
    fn sync_layout<R: Runtime>(&self, app: &AppHandle<R>) {
        let (visible, bounds, loaded) = {
            let state = self.lock();
            let locked = app
                .try_state::<crate::lock::Lock>()
                .is_some_and(|lock| lock.is_locked());
            let visible = state.active.clone().filter(|id| {
                !state.overlay_open
                    && !locked
                    && !matches!(state.views.get(id), Some(ViewStatus::Failed { .. }) | None)
            });
            (
                visible,
                state.bounds,
                state.views.keys().cloned().collect::<Vec<_>>(),
            )
        };

        if let (Some(id), Some(bounds)) = (&visible, bounds) {
            if let Some(webview) = app.get_webview(&service_label(id)) {
                if let Err(e) = place_webview(app, &webview, bounds).and_then(|_| webview.show()) {
                    log::warn!("cannot show service webview {id}: {e}");
                }
            }
        }
        for id in loaded.iter().filter(|id| Some(*id) != visible.as_ref()) {
            if let Some(webview) = app.get_webview(&service_label(id)) {
                if let Err(e) = webview.hide() {
                    log::warn!("cannot hide service webview {id}: {e}");
                }
            }
        }
    }

    fn create_webview<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        service: &crate::config::Service,
        url: Url,
        bounds: Bounds,
    ) -> AppResult<()> {
        let service_id = service.id.as_str();
        let window = app
            .get_window(MAIN_WINDOW)
            .ok_or_else(|| AppError::Webview("main window not found".to_string()))?;
        let profile_dir = app.state::<ConfigStore>().profile_dir(service_id);

        // Start on about:blank and navigate once the platform handlers are
        // attached; otherwise a fast failure (connection refused) can happen
        // before the load-failed handler exists.
        let blank = Url::parse("about:blank").expect("valid url");
        let builder = WebviewBuilder::new(service_label(service_id), WebviewUrl::External(blank))
            .data_directory(profile_dir)
            .on_navigation(navigation_handler(app.clone()))
            .on_new_window(new_window_handler(app.clone(), service_id.to_string()))
            .on_download(crate::downloads::handler(service_id.to_string()))
            .on_page_load(|webview, payload| {
                let Some(id) = service_id_from_label(webview.label()) else {
                    return;
                };
                if payload.url().scheme() == "about" {
                    return;
                }
                let status = match payload.event() {
                    PageLoadEvent::Started => ViewStatus::Loading,
                    PageLoadEvent::Finished => ViewStatus::Loaded,
                };
                log::debug!("service {id} page load {:?}", payload.event());
                let app = webview.app_handle();
                app.state::<ViewManager>().set_status(app, id, status);
                #[cfg(target_os = "macos")]
                {
                    crate::wkwebview::emit_navigation_state(&webview);
                    if payload.event() == PageLoadEvent::Finished {
                        crate::wkwebview::capture_favicon(&webview);
                    }
                }
            })
            .on_document_title_changed(|webview, title| {
                if let Some(id) = service_id_from_label(webview.label()) {
                    let payload = TitlePayload {
                        service_id: id.to_string(),
                        title,
                    };
                    let _ = webview.app_handle().emit_to(
                        EventTarget::webview(MAIN_WEBVIEW),
                        TITLE_EVENT,
                        payload,
                    );
                    // Pages that change their address without loading
                    // (pushState) usually change their title too.
                    #[cfg(target_os = "macos")]
                    crate::wkwebview::emit_navigation_state(&webview);
                }
            });

        // Telegram Web shows a native-app cursor when it detects Tauri, which
        // Windows cannot hide from it: put the browser cursor back.
        #[cfg(target_os = "windows")]
        let builder = if service.catalog_id.as_deref() == Some("telegram") {
            builder.initialization_script(TELEGRAM_CURSOR_FIX_JS)
        } else {
            builder
        };

        // The service's custom CSS and JavaScript (Linux and macOS add them
        // with the platform handlers).
        #[cfg(target_os = "windows")]
        let builder = crate::customize::scripts(service)
            .into_iter()
            .fold(builder, |builder, script| {
                builder.initialization_script(script)
            });

        #[cfg(not(target_os = "linux"))]
        let builder = builder.on_permission_request(permission_handler());

        // WKWebView has no data directory: macOS >= 14 isolates profiles with a
        // persistent data store identified by the service UUID instead.
        #[cfg(target_os = "macos")]
        let builder = match uuid::Uuid::parse_str(service_id) {
            Ok(uuid) => builder.data_store_identifier(*uuid.as_bytes()),
            Err(_) => builder,
        };

        // WebView2 takes the user agent when the view is created; elsewhere
        // the proxy and user agent are set below, and can change later.
        #[cfg(target_os = "windows")]
        let builder = match &service.user_agent {
            Some(agent) => builder.user_agent(agent),
            None => builder,
        };

        // WebView2 throttles the timers of hidden webviews and can suspend
        // them, so chat apps stop syncing in the background. Keep the
        // renderers running. These arguments replace wry's defaults (wry
        // 0.57), so repeat them, and they carry the proxy of this service.
        #[cfg(target_os = "windows")]
        let builder = {
            let mut args = String::from(concat!(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ",
                "--disable-background-timer-throttling ",
                "--disable-backgrounding-occluded-windows ",
                "--disable-renderer-backgrounding"
            ));
            if let Some(proxy) = service
                .proxy
                .as_deref()
                .and_then(crate::network::ProxyEndpoint::parse)
            {
                args.push_str(" --proxy-server=");
                args.push_str(&proxy.chromium_proxy_server());
            }
            builder.additional_browser_args(&args)
        };

        let webview = window.add_child(
            builder,
            LogicalPosition::new(bounds.x, bounds.y),
            LogicalSize::new(bounds.width.max(1.0), bounds.height.max(1.0)),
        )?;
        #[cfg(target_os = "linux")]
        crate::linux_layout::adopt(&webview)?;
        attach_platform_handlers(&webview);
        #[cfg(not(target_os = "windows"))]
        if let Err(e) = apply_network(&webview, service.proxy.clone(), service.user_agent.clone()) {
            // Never load the service without the network settings it asks for.
            let _ = webview.close();
            return Err(e);
        }
        if let Some(level) = service.zoom {
            webview.set_zoom(crate::zoom::sanitize(level))?;
        }
        if service.audio_muted {
            if let Err(e) = set_audio_muted(&webview, true) {
                log::warn!("cannot mute service {service_id}: {e}");
            }
        }
        webview.navigate(url)?;
        Ok(())
    }
}

fn loaded_webview<R: Runtime>(app: &AppHandle<R>, service_id: &str) -> AppResult<Webview<R>> {
    app.get_webview(&service_label(service_id))
        .ok_or_else(|| AppError::Webview("service is not loaded".to_string()))
}

#[cfg(target_os = "linux")]
fn set_audio_muted<R: Runtime>(webview: &Webview<R>, muted: bool) -> AppResult<()> {
    webview.with_webview(move |platform| {
        use webkit2gtk::WebViewExt;
        platform.inner().set_is_muted(muted);
    })?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn set_audio_muted<R: Runtime>(webview: &Webview<R>, muted: bool) -> AppResult<()> {
    crate::webview2::set_audio_muted(webview, muted)
}

/// WKWebView can only mute a page through a private API: the page script
/// mutes its media instead.
#[cfg(target_os = "macos")]
fn set_audio_muted<R: Runtime>(webview: &Webview<R>, muted: bool) -> AppResult<()> {
    crate::wkwebview::set_audio_muted(webview, muted)
}

#[cfg(target_os = "linux")]
fn history_step<R: Runtime>(webview: &Webview<R>, forward: bool) -> AppResult<()> {
    webview.with_webview(move |platform| {
        use webkit2gtk::WebViewExt;
        let view = platform.inner();
        if forward {
            view.go_forward();
        } else {
            view.go_back();
        }
    })?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn history_step<R: Runtime>(webview: &Webview<R>, forward: bool) -> AppResult<()> {
    crate::webview2::history_step(webview, forward)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn history_step<R: Runtime>(webview: &Webview<R>, forward: bool) -> AppResult<()> {
    webview.eval(if forward {
        "history.forward()"
    } else {
        "history.back()"
    })?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NavigationPayload {
    service_id: String,
    can_go_back: bool,
    can_go_forward: bool,
}

pub(crate) fn emit_navigation<R: Runtime>(
    app: &AppHandle<R>,
    service_id: &str,
    back: bool,
    forward: bool,
) {
    let payload = NavigationPayload {
        service_id: service_id.to_string(),
        can_go_back: back,
        can_go_forward: forward,
    };
    if let Err(e) = app.emit_to(
        EventTarget::webview(MAIN_WEBVIEW),
        NAVIGATION_EVENT,
        payload,
    ) {
        log::warn!("cannot emit navigation state: {e}");
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FindPayload {
    service_id: String,
    matches: u32,
}

#[cfg(target_os = "linux")]
fn find_in_page<R: Runtime>(
    webview: &Webview<R>,
    query: String,
    backwards: bool,
    again: bool,
) -> AppResult<()> {
    webview.with_webview(move |platform| {
        use webkit2gtk::{FindControllerExt, FindOptions, WebViewExt};
        let Some(controller) = platform.inner().find_controller() else {
            return;
        };
        if query.is_empty() {
            controller.search_finish();
            return;
        }
        if again {
            if backwards {
                controller.search_previous();
            } else {
                controller.search_next();
            }
            return;
        }
        let mut options = FindOptions::CASE_INSENSITIVE | FindOptions::WRAP_AROUND;
        if backwards {
            options |= FindOptions::BACKWARDS;
        }
        controller.count_matches(&query, options.bits(), MAX_FIND_MATCHES);
        controller.search(&query, options.bits(), MAX_FIND_MATCHES);
    })?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn find_in_page<R: Runtime>(
    webview: &Webview<R>,
    query: String,
    backwards: bool,
    again: bool,
) -> AppResult<()> {
    crate::webview2::find(webview, query, backwards, again)
}

#[cfg(target_os = "macos")]
fn find_in_page<R: Runtime>(
    webview: &Webview<R>,
    query: String,
    backwards: bool,
    again: bool,
) -> AppResult<()> {
    crate::wkwebview::find(webview, query, backwards, again)
}

pub(crate) fn emit_find_result<R: Runtime>(app: &AppHandle<R>, service_id: &str, matches: u32) {
    let payload = FindPayload {
        service_id: service_id.to_string(),
        matches,
    };
    if let Err(e) = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), FIND_EVENT, payload) {
        log::warn!("cannot emit find result: {e}");
    }
}

/// Forwards a shortcut pressed inside a service to the UI.
pub(crate) fn forward_shortcut<R: Runtime>(
    app: &AppHandle<R>,
    shortcut: crate::shortcuts::Shortcut,
) {
    use crate::shortcuts::{Shortcut, ShortcutPayload, SHORTCUT_EVENT};
    // The find bar and the quick switcher live in the UI webview, which
    // needs the keyboard focus.
    if matches!(
        shortcut,
        Shortcut::Find | Shortcut::QuickSwitch | Shortcut::Assistant
    ) {
        if let Some(main) = app.get_webview(MAIN_WEBVIEW) {
            let _ = main.set_focus();
        }
    }
    let payload = ShortcutPayload {
        action: shortcut.action(),
    };
    if let Err(e) = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), SHORTCUT_EVENT, payload) {
        log::warn!("cannot emit shortcut: {e}");
    }
}

#[cfg(target_os = "linux")]
fn place_webview<R: Runtime>(
    app: &AppHandle<R>,
    _webview: &Webview<R>,
    bounds: Bounds,
) -> tauri::Result<()> {
    crate::linux_layout::set_bounds(app, bounds);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn place_webview<R: Runtime>(
    _app: &AppHandle<R>,
    webview: &Webview<R>,
    bounds: Bounds,
) -> tauri::Result<()> {
    webview.set_bounds(tauri::Rect {
        position: LogicalPosition::new(bounds.x, bounds.y).into(),
        size: LogicalSize::new(bounds.width.max(1.0), bounds.height.max(1.0)).into(),
    })
}

fn emit_status<R: Runtime>(app: &AppHandle<R>, service_id: &str, status: Option<ViewStatus>) {
    let payload = StatusPayload {
        service_id: service_id.to_string(),
        status,
    };
    if let Err(e) = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), STATUS_EVENT, payload) {
        log::warn!("cannot emit service status: {e}");
    }
}

fn open_externally<R: Runtime>(app: &AppHandle<R>, url: &Url) {
    if let Err(e) = app.opener().open_url(url.as_str(), None::<&str>) {
        log::warn!("cannot open {url} externally: {e}");
    }
}

fn navigation_handler<R: Runtime>(app: AppHandle<R>) -> impl Fn(&Url) -> bool + Send + 'static {
    policy_handler(app, navigation_decision)
}

fn policy_handler<R: Runtime>(
    app: AppHandle<R>,
    decide: fn(&Url) -> NavigationDecision,
) -> impl Fn(&Url) -> bool + Send + 'static {
    move |url| match decide(url) {
        NavigationDecision::Allow => true,
        NavigationDecision::OpenExternally => {
            open_externally(&app, url);
            false
        }
        NavigationDecision::Deny => {
            log::info!("blocked navigation to {}", url.scheme());
            false
        }
    }
}

fn new_window_handler<R: Runtime>(
    app: AppHandle<R>,
    service_id: String,
) -> impl Fn(Url, tauri::webview::NewWindowFeatures) -> NewWindowResponse<R> + Send + 'static {
    move |url, features| match new_window_decision(&url) {
        NewWindowDecision::PopupWithSession => {
            let manager = app.state::<ViewManager>();
            let n = manager.popup_counter.fetch_add(1, Ordering::Relaxed);
            let label = format!("{POPUP_LABEL_PREFIX}{service_id}-{n}");
            // Host of the service that opened the popup, named in its title
            // while the popup shows no http(s) page of its own.
            let config = app.state::<ConfigStore>().snapshot();
            let language = config.language();
            let opener_host = config
                .service(&service_id)
                .ok()
                .and_then(|s| Url::parse(&s.url).ok())
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_else(|| crate::i18n::texts(language).a_service.to_string());
            // `window_features` relates the popup to its opener, so it shares
            // the service profile (cookies, storage) and `window.opener`.
            let user_agent = config
                .service(&service_id)
                .ok()
                .and_then(|s| s.user_agent.clone());
            let builder = tauri::WebviewWindowBuilder::new(
                &app,
                label.clone(),
                WebviewUrl::External("about:blank".parse().expect("valid url")),
            );
            // Sign-in pages check the user agent too.
            let builder = match &user_agent {
                Some(agent) => builder.user_agent(agent),
                None => builder,
            };
            // The popup shares the service's profile (web context, WebView2
            // environment or data store), and so its proxy.
            let built = builder
                .window_features(features)
                .title(popup_title(None, None, &opener_host, language))
                .on_navigation(popup_navigation_handler(
                    app.clone(),
                    service_id.clone(),
                    label,
                    opener_host.clone(),
                    url.scheme() == "about",
                ))
                .on_new_window({
                    let app = app.clone();
                    move |url, _| {
                        if matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
                            open_externally(&app, &url);
                        }
                        NewWindowResponse::Deny
                    }
                })
                // The title always names the origin being shown (see popup_title).
                .on_page_load({
                    let opener_host = opener_host.clone();
                    move |window, payload| {
                        let _ = window.set_title(&popup_title(
                            Some(payload.url()),
                            None,
                            &opener_host,
                            language,
                        ));
                    }
                })
                .on_document_title_changed({
                    let opener_host = opener_host.clone();
                    move |window, title| {
                        let url = window.url().ok();
                        let _ = window.set_title(&popup_title(
                            url.as_ref(),
                            Some(&title),
                            &opener_host,
                            language,
                        ));
                    }
                })
                .build();
            match built {
                Ok(window) => NewWindowResponse::Create { window },
                Err(e) => {
                    log::warn!("cannot open popup window: {e}");
                    open_externally(&app, &url);
                    NewWindowResponse::Deny
                }
            }
        }
        NewWindowDecision::SystemBrowser => {
            open_link(&app, &service_id, &url);
            NewWindowResponse::Deny
        }
        NewWindowDecision::OpenExternally => {
            open_externally(&app, &url);
            NewWindowResponse::Deny
        }
        NewWindowDecision::Deny => NewWindowResponse::Deny,
    }
}

/// Opens a link from a service in the service a routing rule names, or else
/// in the system browser.
pub(crate) fn open_link<R: Runtime>(app: &AppHandle<R>, service_id: &str, url: &Url) {
    let config = app.state::<ConfigStore>().snapshot();
    match crate::routing::route_target(&config, service_id, url) {
        Some(target) => route_link(app, target, url),
        None => open_externally(app, url),
    }
}

/// Navigation policy of a popup. A popup opened blank waits for its first
/// http(s) page: a plain link goes to the system browser and the popup
/// closes, while sign-in and the service's own pages load in it.
fn popup_navigation_handler<R: Runtime>(
    app: AppHandle<R>,
    service_id: String,
    label: String,
    opener_host: String,
    opened_blank: bool,
) -> impl Fn(&Url) -> bool + Send + 'static {
    let settled = AtomicBool::new(!opened_blank);
    let policy = policy_handler(app.clone(), popup_navigation_decision);
    move |url| {
        if !settled.load(Ordering::Relaxed) && matches!(url.scheme(), "http" | "https") {
            if blank_popup_decision(url, &opener_host) == NewWindowDecision::SystemBrowser {
                open_link(&app, &service_id, url);
                if let Some(window) = app.get_webview_window(&label) {
                    // Closed outside the navigation callback the engine is in.
                    tauri::async_runtime::spawn(async move {
                        let _ = window.close();
                    });
                }
                return false;
            }
            settled.store(true, Ordering::Relaxed);
        }
        policy(url)
    }
}

/// Asks the UI to open `url` in the service `target`.
fn route_link<R: Runtime>(app: &AppHandle<R>, target: String, url: &Url) {
    use crate::routing::{RoutePayload, ROUTE_EVENT};
    log::info!("link routed to service {target}");
    let payload = RoutePayload {
        service_id: target,
        url: url.to_string(),
    };
    if let Err(e) = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), ROUTE_EVENT, payload) {
        log::warn!("cannot route link: {e}");
    }
}

fn close_popups<R: Runtime>(app: &AppHandle<R>, service_id: &str) {
    let prefix = format!("{POPUP_LABEL_PREFIX}{service_id}-");
    for (label, window) in app.webview_windows() {
        if label.starts_with(&prefix) {
            let _ = window.close();
        }
    }
}

/// What the user needs to decide about a certificate the engine rejected.
#[cfg(target_os = "linux")]
fn certificate_info(
    uri: &str,
    cert: &gio::TlsCertificate,
    flags: gio::TlsCertificateFlags,
    service: Option<&crate::config::Service>,
) -> Option<CertificateInfo> {
    use crate::certificates::{fingerprint, CertificateProblem};
    use gio::prelude::TlsCertificateExt;
    use gio::TlsCertificateFlags as F;
    let host = crate::certificates::host_of(&Url::parse(uri).ok()?)?;
    let fingerprint = fingerprint(cert.certificate()?.as_ref());
    let problems = [
        (F::UNKNOWN_CA, CertificateProblem::UnknownAuthority),
        (F::BAD_IDENTITY, CertificateProblem::OtherName),
        (F::NOT_ACTIVATED, CertificateProblem::NotYetValid),
        (F::EXPIRED, CertificateProblem::Expired),
        (F::REVOKED, CertificateProblem::Revoked),
        (F::INSECURE, CertificateProblem::Insecure),
        (F::GENERIC_ERROR, CertificateProblem::Other),
    ]
    .into_iter()
    .filter(|(flag, _)| flags.contains(*flag))
    .map(|(_, problem)| problem)
    .collect();
    Some(CertificateInfo {
        changed: service.is_some_and(|s| s.trusts_other_certificate(&host, &fingerprint)),
        subject: cert.subject_name().map(|s| s.to_string()),
        issuer: cert.issuer_name().map(|s| s.to_string()),
        expires: cert
            .not_valid_after()
            .and_then(|d| d.format_iso8601().ok())
            .map(|s| s.to_string()),
        problems,
        host,
        fingerprint,
    })
}

/// Sets the proxy and user agent of a service. The proxy belongs to the web
/// context of its profile, which WebKitGTK keeps for the whole session, so it
/// is set (or reset to the system's) every time.
#[cfg(target_os = "linux")]
fn apply_network<R: Runtime>(
    webview: &Webview<R>,
    proxy: Option<String>,
    user_agent: Option<String>,
) -> AppResult<()> {
    webview.with_webview(move |platform| {
        use webkit2gtk::{
            NetworkProxyMode, NetworkProxySettings, SettingsExt, WebContextExt, WebViewExt,
            WebsiteDataManagerExt,
        };
        let view = platform.inner();
        if let Some(settings) = WebViewExt::settings(&view) {
            settings.set_user_agent(user_agent.as_deref());
        }
        let Some(manager) = view.context().and_then(|c| c.website_data_manager()) else {
            log::warn!("cannot set the proxy: no website data manager");
            return;
        };
        match proxy.as_deref() {
            Some(uri) => {
                let mut settings =
                    NetworkProxySettings::new(Some(uri), crate::network::PROXY_IGNORED_HOSTS);
                manager.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut settings));
            }
            None => manager.set_network_proxy_settings(NetworkProxyMode::Default, None),
        }
    })?;
    Ok(())
}

/// Adds the service's custom CSS and JavaScript (see `customize`) to the
/// pages of the main frame.
#[cfg(target_os = "linux")]
fn add_custom_scripts(manager: &webkit2gtk::UserContentManager, scripts: &[String]) {
    use webkit2gtk::{
        UserContentInjectedFrames, UserContentManagerExt, UserScript, UserScriptInjectionTime,
    };
    for source in scripts {
        manager.add_script(&UserScript::new(
            source,
            UserContentInjectedFrames::TopFrame,
            UserScriptInjectionTime::Start,
            &[],
            &[],
        ));
    }
}

/// Hooks platform-specific signals that Tauri does not expose.
#[cfg(target_os = "linux")]
fn attach_platform_handlers<R: Runtime>(webview: &Webview<R>) {
    use gtk::prelude::WidgetExt;
    use webkit2gtk::glib::object::ObjectExt;
    use webkit2gtk::{
        NetworkError, NotificationPermissionRequest, PermissionRequestExt, PolicyError, WebViewExt,
    };

    let app = webview.app_handle().clone();
    let Some(service_id) = service_id_from_label(webview.label()).map(str::to_string) else {
        return;
    };
    let result = webview.with_webview(move |platform| {
        let view = platform.inner();
        log::debug!("attaching handlers to service {service_id}");
        // Service pages run without Tauri's scripts (see the note above
        // TELEGRAM_CURSOR_FIX_JS).
        if let Some(manager) = view.user_content_manager() {
            webkit2gtk::UserContentManagerExt::remove_all_scripts(&manager);
            if let Ok(service) = app.state::<ConfigStore>().snapshot().service(&service_id) {
                add_custom_scripts(&manager, &crate::customize::scripts(service));
            }
        }

        // Whether the current load was retried after GIO cancelled it; reset
        // when a page commits, so a load that keeps failing is shown.
        let retried = std::rc::Rc::new(std::cell::Cell::new(false));
        let retried_commit = retried.clone();
        keep_notifications_allowed(&view, &app, &service_id);

        // A crashed web process leaves the page frozen until it loads again:
        // load it again at once, unless it crashed again right after the
        // last time, which shows Portelo's error card instead of a loop.
        let last_crash = std::cell::Cell::new(None::<std::time::Instant>);
        let (app_crash, id_crash) = (app.clone(), service_id.clone());
        view.connect_web_process_terminated(move |view, reason| {
            use webkit2gtk::WebProcessTerminationReason;
            if reason == WebProcessTerminationReason::TerminatedByApi {
                return;
            }
            log::warn!("the web process of service {id_crash} ended: {reason:?}");
            let views = app_crash.state::<ViewManager>();
            let now = std::time::Instant::now();
            let again = last_crash
                .replace(Some(now))
                .is_some_and(|last| now.duration_since(last) < CRASH_RELOAD_INTERVAL);
            if again {
                let status = ViewStatus::Failed {
                    code: "crashed".to_string(),
                    detail: format!("{reason:?}"),
                    url: view.uri().map(|uri| uri.to_string()).unwrap_or_default(),
                    certificate: None,
                };
                views.set_status(&app_crash, &id_crash, status);
            } else {
                views.set_status(&app_crash, &id_crash, ViewStatus::Loading);
                view.reload();
            }
        });

        view.connect_load_changed(move |_, event| {
            if event == webkit2gtk::LoadEvent::Committed {
                retried_commit.set(false);
            }
        });

        let (app_failed, id_failed) = (app.clone(), service_id.clone());
        view.connect_load_failed(move |view, _event, uri, error| {
            log::info!("service {id_failed} failed to load: {}", error.message());
            // Right after a certificate is trusted, the network process can
            // cancel the next connection itself (a GIO error, not WebKit's
            // own cancellation). Nothing replaces that load: try it again once.
            if error.matches(gtk::gio::IOErrorEnum::Cancelled) && !retried.get() {
                retried.set(true);
                let (view, uri) = (view.clone(), uri.to_string());
                gtk::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(200),
                    move || view.load_uri(&uri),
                );
                return true;
            }
            // Cancelled loads (new navigation, downloads, denied navigations)
            // are not failures the user needs to see.
            if error.matches(NetworkError::Cancelled)
                || error.matches(PolicyError::FrameLoadInterruptedByPolicyChange)
                || error.matches(PolicyError::CannotShowUri)
            {
                return false;
            }
            let status = ViewStatus::Failed {
                code: "load_failed".to_string(),
                detail: error.message().to_string(),
                url: uri.to_string(),
                certificate: None,
            };
            app_failed
                .state::<ViewManager>()
                .set_status(&app_failed, &id_failed, status);
            // Suppress WebKit's built-in error page: Portelo shows its own.
            true
        });

        // A certificate the user trusts for this service is let through
        // (for its host, in the service's web context) and the page loaded
        // again; any other one shows Portelo's error card.
        let (app_tls, id_tls) = (app.clone(), service_id.clone());
        // Attempts per fingerprint. WebKit passes the allowed certificate to
        // its network process on another channel than the load, so a reload
        // can still fail once; a certificate that keeps failing must not
        // reload the page forever.
        let attempts = std::cell::RefCell::new(HashMap::<String, u32>::new());
        view.connect_load_failed_with_tls_errors(move |view, uri, cert, flags| {
            use webkit2gtk::WebContextExt;
            let config = app_tls.state::<ConfigStore>().snapshot();
            let service = config.service(&id_tls).ok();
            let info = certificate_info(uri, cert, flags, service);
            if let (Some(info), Some(service), Some(context)) = (&info, service, view.context()) {
                // Only failures of a trusted certificate count: the one that
                // showed the error card before it was trusted does not.
                let attempt = if info.can_be_trusted()
                    && service.trusts_certificate(&info.host, &info.fingerprint)
                {
                    let mut attempts = attempts.borrow_mut();
                    let count = attempts.entry(info.fingerprint.clone()).or_default();
                    *count += 1;
                    *count
                } else {
                    u32::MAX
                };
                if attempt <= MAX_TRUSTED_RELOADS {
                    log::info!("service {id_tls}: trusted certificate of {}", info.host);
                    context.allow_tls_certificate_for_host(cert, &info.host);
                    let (view, uri) = (view.clone(), uri.to_string());
                    let delay = std::time::Duration::from_millis(200 * u64::from(attempt));
                    gtk::glib::timeout_add_local_once(delay, move || view.load_uri(&uri));
                    return true;
                }
            }
            let status = ViewStatus::Failed {
                code: "tls_error".to_string(),
                detail: format!("{flags:?}"),
                url: uri.to_string(),
                certificate: info.map(Box::new),
            };
            app_tls
                .state::<ViewManager>()
                .set_status(&app_tls, &id_tls, status);
            true
        });

        capture_favicon(&view, &app, &service_id);

        // Portelo shortcuts take precedence over the page's own.
        let app_keys = app.clone();
        view.connect_key_press_event(move |_view, event| {
            use gtk::gdk::ModifierType;
            let state = event.state();
            let Some(name) = event.keyval().name() else {
                return gtk::glib::Propagation::Proceed;
            };
            match crate::shortcuts::shortcut_for(
                &name,
                state.contains(ModifierType::CONTROL_MASK),
                state.contains(ModifierType::SHIFT_MASK),
                state.contains(ModifierType::MOD1_MASK),
            ) {
                Some(shortcut) => {
                    forward_shortcut(&app_keys, shortcut);
                    gtk::glib::Propagation::Stop
                }
                None => gtk::glib::Propagation::Proceed,
            }
        });

        if let Some(controller) = view.find_controller() {
            use webkit2gtk::FindControllerExt;
            let (app_count, id_count) = (app.clone(), service_id.clone());
            controller.connect_counted_matches(move |_, matches| {
                emit_find_result(&app_count, &id_count, matches);
            });
            let (app_none, id_none) = (app.clone(), service_id.clone());
            controller.connect_failed_to_find_text(move |_| {
                emit_find_result(&app_none, &id_none, 0);
            });
        }

        // Microphone and camera (calls) need media streams and WebRTC, which
        // WebKitGTK disables by default; each request is still answered below.
        if let Some(settings) = WebViewExt::settings(&view) {
            use webkit2gtk::SettingsExt;
            settings.set_enable_media_stream(true);
            settings.set_enable_webrtc(true);
            // New windows (and so links routed to another service) need a
            // user gesture: a page cannot open them on its own.
            settings.set_javascript_can_open_windows_automatically(false);
            // Fake devices, for the end-to-end tests.
            if std::env::var_os(MOCK_MEDIA_ENV).is_some() {
                settings.set_enable_mock_capture_devices(true);
            }
        }

        // Notifications are allowed (WebKit shows them on the desktop);
        // microphone and camera follow the service's stored permission or
        // ask the user. Everything else (location...) keeps WebKit's default:
        // deny.
        let (app_perm, id_perm) = (app.clone(), service_id.clone());
        view.connect_permission_request(move |view, request| {
            use crate::media::{self, Decision, MediaRequests};
            use webkit2gtk::{
                glib::Cast, DeviceInfoPermissionRequest, UserMediaPermissionRequest,
                UserMediaPermissionRequestExt,
            };
            if request.is::<NotificationPermissionRequest>() {
                request.allow();
                return true;
            }
            // The stored answer applies to one origin: the page shown now
            // (the main frame, which also decides what its frames may use).
            let origin = view.uri().and_then(|uri| crate::config::web_origin(&uri));
            let permission = match &origin {
                Some(origin) => app_perm
                    .state::<ConfigStore>()
                    .snapshot()
                    .service(&id_perm)
                    .map(|s| s.media_permission_for(origin))
                    .unwrap_or_default(),
                None => crate::config::MediaPermission::Deny,
            };
            if let Some(user_media) = request.downcast_ref::<UserMediaPermissionRequest>() {
                let kind = media::media_kind(
                    user_media.is_for_audio_device(),
                    user_media.is_for_video_device(),
                );
                match (media::decide(permission, kind), kind, origin) {
                    (Decision::Ask, Some(kind), Some(origin)) => {
                        let prompt = app_perm
                            .state::<MediaRequests>()
                            .open(&id_perm, kind, &origin);
                        media::pending::hold(prompt.id, request.clone());
                        media::emit_prompt(&app_perm, &prompt);
                    }
                    (Decision::Allow, _, _) => request.allow(),
                    _ => request.deny(),
                }
                return true;
            }
            if request.is::<DeviceInfoPermissionRequest>() {
                // Device names, only for services allowed to use them.
                if permission == crate::config::MediaPermission::Allow {
                    request.allow();
                } else {
                    request.deny();
                }
                return true;
            }
            false
        });

        // Silenced services (or "do not disturb", their workspace's hours or
        // a pomodoro) show no notifications; clicking one opens its service.
        let (app_note, id_note) = (app.clone(), service_id.clone());
        view.connect_show_notification(move |_view, notification| {
            use webkit2gtk::NotificationExt;
            if crate::quiet::silenced(&app_note, &id_note) {
                log::debug!("notification of service {id_note} silenced");
                return true;
            }
            let (app_click, id_click) = (app_note.clone(), id_note.clone());
            notification.connect_clicked(move |_| {
                crate::tray::show_main(&app_click);
                let payload = serde_json::json!({ "serviceId": id_click });
                let _ = app_click.emit_to(
                    EventTarget::webview(MAIN_WEBVIEW),
                    NOTIFICATION_EVENT,
                    payload,
                );
            });
            false
        });

        // Back and forward availability, for the toolbar buttons.
        let (app_load, id_load) = (app.clone(), service_id.clone());
        view.connect_load_changed(move |view, _| {
            emit_navigation(
                &app_load,
                &id_load,
                view.can_go_back(),
                view.can_go_forward(),
            );
        });
        let (app_uri, id_uri) = (app.clone(), service_id.clone());
        view.connect_uri_notify(move |view| {
            emit_navigation(&app_uri, &id_uri, view.can_go_back(), view.can_go_forward());
        });

        // Mouse back and forward buttons.
        view.connect_button_press_event(|view, event| match event.button() {
            8 => {
                view.go_back();
                gtk::glib::Propagation::Stop
            }
            9 => {
                view.go_forward();
                gtk::glib::Propagation::Stop
            }
            _ => gtk::glib::Propagation::Proceed,
        });
    });
    if let Err(e) = result {
        log::warn!("cannot attach webview handlers: {e}");
    }
}

/// Declares notifications granted to the service's pages.
///
/// WebKit keeps an allowed request only in the web process that asked, so
/// after a restart (or when a view is loaded again) pages see notifications
/// undecided and ask again: Gmail and Slack show a banner on every load.
/// A web process takes its permissions from the web context when it starts,
/// in the `initialize-notification-permissions` signal: the context is given
/// the origin of the service's address and every origin its view has loaded,
/// for the processes it starts later.
#[cfg(target_os = "linux")]
fn keep_notifications_allowed<R: Runtime>(
    view: &webkit2gtk::WebView,
    app: &AppHandle<R>,
    service_id: &str,
) {
    use gtk::prelude::WidgetExt;
    use std::{cell::RefCell, rc::Rc};
    use webkit2gtk::{glib::object::ObjectExt, SecurityOrigin, WebContextExt, WebViewExt};

    fn initialize(context: &webkit2gtk::WebContext, origins: &[String]) {
        let origins: Vec<SecurityOrigin> =
            origins.iter().map(|o| SecurityOrigin::for_uri(o)).collect();
        let allowed: Vec<&SecurityOrigin> = origins.iter().collect();
        context.initialize_notification_permissions(&allowed, &[]);
    }

    let Some(context) = view.context() else {
        return;
    };
    let address = app
        .state::<ConfigStore>()
        .snapshot()
        .service(service_id)
        .ok()
        .map(|s| s.url.clone());
    let granted = Rc::new(RefCell::new(
        address
            .and_then(|url| crate::config::web_origin(&url))
            .into_iter()
            .collect::<Vec<_>>(),
    ));
    let granted_init = granted.clone();
    let handler = context.connect_initialize_notification_permissions(move |context| {
        initialize(context, &granted_init.borrow());
    });
    view.connect_load_changed(move |view, event| {
        if event != webkit2gtk::LoadEvent::Committed {
            return;
        }
        let Some(origin) = view.uri().and_then(|uri| crate::config::web_origin(&uri)) else {
            return;
        };
        let mut granted = granted.borrow_mut();
        if !granted.contains(&origin) {
            granted.push(origin);
            if let Some(context) = view.context() {
                initialize(&context, &granted);
            }
        }
    });
    // The context outlives the view when the service is loaded again.
    let handler = RefCell::new(Some(handler));
    view.connect_destroy(move |_| {
        if let Some(handler) = handler.take() {
            context.disconnect(handler);
        }
    });
}

/// Saves the favicon WebKit loads for a service, when no icon is cached yet.
/// It covers sites that only serve their page to real browsers.
#[cfg(target_os = "linux")]
fn capture_favicon<R: Runtime>(view: &webkit2gtk::WebView, app: &AppHandle<R>, service_id: &str) {
    use webkit2gtk::{WebContextExt, WebViewExt};

    let store = app.state::<ConfigStore>();
    if let Some(context) = view.context() {
        if context.favicon_database_directory().is_none() {
            let dir = store.profile_dir(service_id).join("favicons");
            context.set_favicon_database_directory(dir.to_str());
        }
    }
    let (app, service_id) = (app.clone(), service_id.to_string());
    view.connect_favicon_notify(move |view| {
        if has_icon(&app, &service_id) {
            return;
        }
        if let Some(png) = view.favicon().and_then(|surface| {
            let image = cairo::ImageSurface::try_from(surface).ok()?;
            let mut png = Vec::new();
            image.write_to_png(&mut png).ok()?;
            Some(png)
        }) {
            store_page_favicon(&app, &service_id, &png);
        }
    });
}

/// Whether a service already has a cached icon, so the page's favicon is
/// not needed.
pub(crate) fn has_icon<R: Runtime>(app: &AppHandle<R>, service_id: &str) -> bool {
    crate::icons::exists(app.state::<ConfigStore>().data_dir(), service_id)
}

/// Saves the favicon the engine loaded for a service's page, for sites that
/// only serve it to real browsers, and shows it.
pub(crate) fn store_page_favicon<R: Runtime>(app: &AppHandle<R>, service_id: &str, image: &[u8]) {
    let Some(format) = crate::icons::IconFormat::sniff(image) else {
        return;
    };
    let store = app.state::<ConfigStore>();
    match crate::icons::save(store.data_dir(), service_id, image, format) {
        Ok(icon) => {
            let payload = serde_json::json!({ "serviceId": service_id, "icon": icon });
            let _ = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), ICON_EVENT, payload);
        }
        Err(e) => log::warn!("cannot store favicon: {e}"),
    }
}

#[cfg(target_os = "windows")]
fn attach_platform_handlers<R: Runtime>(webview: &Webview<R>) {
    crate::webview2::attach(webview);
}

/// Sets the proxy (on the service's data store) and the user agent.
#[cfg(target_os = "macos")]
fn apply_network<R: Runtime>(
    webview: &Webview<R>,
    proxy: Option<String>,
    user_agent: Option<String>,
) -> AppResult<()> {
    crate::wkwebview::apply_network(webview, proxy, user_agent)
}

/// Back and forward availability is read after each load and title change
/// (see `create_webview`).
#[cfg(target_os = "macos")]
fn attach_platform_handlers<R: Runtime>(webview: &Webview<R>) {
    crate::wkwebview::attach(webview);
}

/// Microphone, camera and notification requests on Windows and macOS (Linux
/// answers them in `attach_platform_handlers`). A stored answer applies to
/// the page shown in the service; otherwise the engine asks with its own
/// prompt, which names the site. Anything else is denied.
#[cfg(not(target_os = "linux"))]
fn permission_handler<R: Runtime>(
) -> impl Fn(Webview<R>, PermissionKind) -> PermissionResponse + Send + Sync + 'static {
    |webview, kind| match kind {
        // Silenced services drop their notifications when they arrive, so
        // the page keeps its permission.
        PermissionKind::Notifications => PermissionResponse::Allow,
        PermissionKind::Microphone | PermissionKind::Camera => {
            let Some(id) = service_id_from_label(webview.label()) else {
                return PermissionResponse::Deny;
            };
            let Some(origin) = webview
                .url()
                .ok()
                .and_then(|url| crate::config::web_origin(url.as_str()))
            else {
                return PermissionResponse::Deny;
            };
            let permission = webview
                .app_handle()
                .state::<ConfigStore>()
                .snapshot()
                .service(id)
                .map(|s| s.media_permission_for(&origin))
                .unwrap_or_default();
            log::info!("service {id} asks for {kind:?}: stored answer {permission:?}");
            match permission {
                crate::config::MediaPermission::Allow => PermissionResponse::Allow,
                crate::config::MediaPermission::Deny => PermissionResponse::Deny,
                crate::config::MediaPermission::Ask => PermissionResponse::Default,
            }
        }
        _ => PermissionResponse::Deny,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn records_when_services_go_idle() {
        let mut state = ViewState::default();
        state.set_active(Some("a"));
        assert!(state.inactive_since.is_empty());
        state.set_active(Some("b"));
        assert!(state.inactive_since.contains_key("a"));
        let since = state.inactive_since["a"];
        // Showing the same service again does not reset anything.
        state.set_active(Some("b"));
        assert_eq!(state.inactive_since["a"], since);
        state.set_active(Some("a"));
        assert!(!state.inactive_since.contains_key("a"));
        assert!(state.inactive_since.contains_key("b"));
        state.set_active(None);
        assert!(state.inactive_since.contains_key("a"));
        assert_eq!(state.active, None);
    }

    #[test]
    fn labels_round_trip_service_ids() {
        let label = service_label("0b6f");
        assert_eq!(label, "service-0b6f");
        assert_eq!(service_id_from_label(&label), Some("0b6f"));
        assert_eq!(service_id_from_label("main"), None);
        assert_eq!(service_id_from_label("popup-1"), None);
        // Service webviews never get the main webview's label.
        assert_ne!(service_label(MAIN_WEBVIEW), MAIN_WEBVIEW);
    }

    #[test]
    fn status_serializes_as_the_ui_expects() {
        assert_eq!(
            serde_json::to_value(ViewStatus::Loading).unwrap(),
            json!({ "state": "loading" })
        );
        assert_eq!(
            serde_json::to_value(ViewStatus::Loaded).unwrap(),
            json!({ "state": "loaded" })
        );
        let failed = ViewStatus::Failed {
            code: "tls_error".into(),
            detail: "bad cert".into(),
            url: "https://a.b/".into(),
            certificate: None,
        };
        assert_eq!(
            serde_json::to_value(failed).unwrap(),
            json!({ "state": "failed", "code": "tls_error", "detail": "bad cert", "url": "https://a.b/" })
        );
        let payload = StatusPayload {
            service_id: "s".into(),
            status: None,
        };
        assert_eq!(
            serde_json::to_value(payload).unwrap(),
            json!({ "serviceId": "s", "status": null })
        );
    }

    #[test]
    fn bounds_use_plain_field_names() {
        let bounds: Bounds =
            serde_json::from_value(json!({ "x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0 }))
                .unwrap();
        assert_eq!(
            bounds,
            Bounds {
                x: 1.0,
                y: 2.0,
                width: 3.0,
                height: 4.0
            }
        );
    }

    #[test]
    fn starts_with_no_loaded_views() {
        assert!(ViewManager::default().statuses().is_empty());
    }
}
