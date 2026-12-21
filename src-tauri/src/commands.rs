//! Commands invoked by the Portelo UI.
//!
//! Every command checks that it comes from the local main webview. The ACL
//! (capabilities/main.json) already restricts them to that webview; the check
//! here is a second line of defense in case a capability is widened by mistake.

use std::collections::HashMap;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State, Webview};
use tauri_plugin_opener::OpenerExt;

use crate::{
    ai::{self, AiAccess, AiKeys, AiProvider, AiProviderInput, AiProviderKind, AiRequests},
    ai_chat::{self, AssistantTurn, ChatEvent, ChatMessage},
    ai_page,
    autostart::Autostart,
    backup::{self, ImportSummary},
    config::{
        new_id, AppConfig, ConfigStore, McpSettings, MediaPermission, Service, Theme, Workspace,
        UNLOAD_MINUTES,
    },
    customize,
    downloads::{Download, DownloadManager},
    error::{AppError, AppResult},
    i18n::Language,
    icons,
    idle::{self, MemoryUsage},
    lock::Lock,
    mcp::{self, Mcp, McpActivity, McpApproval, McpStatus},
    media::{self, MediaRequests, PermissionPrompt},
    network,
    quiet::{self, Focus, FocusStatus, NotificationHours, BREAK_MINUTES, FOCUS_MINUTES},
    reminders::{self, ReminderInput},
    routing, theme, tray,
    updates::{self, UpdateInfo, UpdateStatus},
    validation::{normalize_name, normalize_service_url},
    views::{Bounds, ViewManager, ViewStatus, MAIN_WEBVIEW},
    zoom::{self, ZoomStep},
};

fn ensure_main<R: Runtime>(webview: &Webview<R>) -> AppResult<()> {
    if webview.label() == MAIN_WEBVIEW {
        Ok(())
    } else {
        Err(AppError::ForbiddenCaller(webview.label().to_string()))
    }
}

/// Editable fields of a service, as sent by the service form.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInput {
    name: String,
    url: String,
    workspace_id: String,
    /// Built-in catalog entry the service comes from (only read on creation).
    #[serde(default)]
    catalog_id: Option<String>,
}

/// Keeps a catalog id only if it looks like one (`slack`, `google-calendar`).
pub(crate) fn sanitize_catalog_id(id: Option<String>) -> Option<String> {
    id.filter(|id| {
        !id.is_empty()
            && id.len() <= 40
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    config: AppConfig,
    views: HashMap<String, ViewStatus>,
    /// Cached service icons as data URLs, by service id.
    icons: HashMap<String, String>,
    /// Logos chosen by the user as data URLs, by workspace id.
    workspace_logos: HashMap<String, String>,
    /// Icons chosen by the user as data URLs, by service id.
    custom_icons: HashMap<String, String>,
    /// Desktop language, used while the config chooses none.
    system_language: Language,
    /// Downloads of this session, oldest first.
    downloads: Vec<Download>,
    /// Microphone and camera requests waiting for an answer.
    permission_prompts: Vec<PermissionPrompt>,
    /// Actions of outside agents waiting for an answer.
    mcp_approvals: Vec<McpApproval>,
    /// `reason|backup_path` when the stored config could not be used.
    load_warning: Option<String>,
    updates: UpdateStatus,
    /// The pomodoro in progress, if any.
    focus: Option<FocusStatus>,
    lock: LockStatus,
}

/// Whether a password is set, and whether Portelo is locked now.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LockStatus {
    enabled: bool,
    locked: bool,
}

fn lock_status<R: Runtime>(app: &AppHandle<R>) -> LockStatus {
    match app.try_state::<Lock>() {
        Some(lock) => LockStatus {
            enabled: lock.is_set(),
            locked: lock.is_locked(),
        },
        None => LockStatus {
            enabled: false,
            locked: false,
        },
    }
}

#[tauri::command]
pub fn get_state<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    downloads: State<'_, DownloadManager>,
    media_requests: State<'_, MediaRequests>,
    focus: State<'_, Focus>,
) -> AppResult<AppState> {
    ensure_main(&webview)?;
    let config = store.snapshot();
    let icons = icons::load_all(
        store.data_dir(),
        config.services.iter().map(|s| s.id.as_str()),
    );
    let workspace_logos = icons::load_logos(
        store.data_dir(),
        config.workspaces.iter().map(|w| w.id.as_str()),
    );
    let custom_icons = icons::load_custom(
        store.data_dir(),
        config.services.iter().map(|s| s.id.as_str()),
    );
    Ok(AppState {
        config,
        views: views.statuses(),
        icons,
        workspace_logos,
        custom_icons,
        system_language: Language::system(),
        downloads: downloads.list(),
        permission_prompts: media_requests.list(),
        mcp_approvals: app
            .try_state::<Mcp>()
            .map(|mcp| mcp.approvals())
            .unwrap_or_default(),
        load_warning: store.take_load_warning(),
        updates: updates::status(&app),
        focus: focus.status(),
        lock: lock_status(&app),
    })
}

/// Returns the normalized URL, so the form can show what will be stored.
#[tauri::command]
pub fn validate_service_url<R: Runtime>(webview: Webview<R>, url: String) -> AppResult<String> {
    ensure_main(&webview)?;
    Ok(normalize_service_url(&url)?.to_string())
}

#[tauri::command]
pub fn create_workspace<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    name: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let name = normalize_name(&name)?;
    let (_, config) = store.update(|c| {
        let id = new_id();
        c.workspaces.push(Workspace {
            id: id.clone(),
            name,
            notification_hours: None,
        });
        c.selected_workspace_id = Some(id);
        Ok(())
    })?;
    tray::refresh(&app);
    Ok(config)
}

#[tauri::command]
pub fn rename_workspace<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    name: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let name = normalize_name(&name)?;
    let (_, config) = store.update(|c| {
        let ws = c
            .workspaces
            .iter_mut()
            .find(|w| w.id == id)
            .ok_or_else(|| AppError::WorkspaceNotFound(id.clone()))?;
        ws.name = name;
        Ok(())
    })?;
    tray::refresh(&app);
    Ok(config)
}

/// Deletes a workspace. Its services are moved to `move_services_to`
/// (sessions kept) or, when it is `None`, deleted with their profiles.
#[tauri::command]
pub async fn delete_workspace<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    move_services_to: Option<String>,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (removed, mut config) =
        store.update(|c| c.delete_workspace(&id, move_services_to.as_deref()))?;
    for service_id in &removed {
        views.unload(&app, service_id)?;
        store.delete_profile(service_id)?;
        icons::remove(store.data_dir(), service_id);
        icons::remove_custom(store.data_dir(), service_id);
    }
    icons::remove_logo(store.data_dir(), &id);
    if !removed.is_empty() {
        config = store.snapshot();
    }
    tray::refresh(&app);
    Ok(config)
}

/// Stores the logo of a workspace. `data` is the image file encoded in
/// base64; its format is checked from the bytes. Returns it as a data URL.
#[tauri::command]
pub fn set_workspace_logo<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    data: String,
) -> AppResult<String> {
    ensure_main(&webview)?;
    store.snapshot().workspace(&id)?;
    let bytes = decode_image(&data)?;
    icons::save_logo(store.data_dir(), &id, &bytes).map_err(logo_error)
}

/// Decodes an image sent in base64, rejecting oversized payloads before
/// decoding them.
fn decode_image(data: &str) -> AppResult<Vec<u8>> {
    if data.len() > icons::MAX_LOGO_BYTES.div_ceil(3) * 4 {
        return Err(AppError::LogoTooLarge(icons::MAX_LOGO_BYTES / 1024));
    }
    STANDARD
        .decode(data.trim())
        .map_err(|_| AppError::LogoEncoding)
}

fn logo_error(error: icons::LogoError) -> AppError {
    match error {
        icons::LogoError::TooLarge => AppError::LogoTooLarge(icons::MAX_LOGO_BYTES / 1024),
        icons::LogoError::Unsupported => AppError::LogoUnsupported,
        icons::LogoError::Io(e) => AppError::Storage(format!("cannot store image: {e}")),
    }
}

/// Stores an icon chosen by the user for a service, shown instead of the
/// one downloaded from the site. Same rules as workspace logos.
#[tauri::command]
pub fn set_service_icon<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    data: String,
) -> AppResult<String> {
    ensure_main(&webview)?;
    store.snapshot().service(&id)?;
    let bytes = decode_image(&data)?;
    icons::save_custom(store.data_dir(), &id, &bytes).map_err(logo_error)
}

#[tauri::command]
pub fn remove_service_icon<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    icons::remove_custom(store.data_dir(), &id);
    Ok(())
}

#[tauri::command]
pub fn remove_workspace_logo<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    icons::remove_logo(store.data_dir(), &id);
    Ok(())
}

#[tauri::command]
pub fn select_workspace<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.workspace(&id)?;
        c.selected_workspace_id = Some(id);
        Ok(())
    })?;
    tray::refresh(&app);
    Ok(config)
}

#[tauri::command]
pub fn add_service<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    input: ServiceInput,
) -> AppResult<Service> {
    ensure_main(&webview)?;
    let ServiceInput {
        name,
        url,
        workspace_id,
        catalog_id,
    } = input;
    let name = normalize_name(&name)?;
    let url = normalize_service_url(&url)?;
    let catalog_id = sanitize_catalog_id(catalog_id);
    let (service, _) = store.update(|c| {
        c.workspace(&workspace_id)?;
        let service = Service {
            id: new_id(),
            name,
            url: url.to_string(),
            workspace_id,
            catalog_id,
            zoom: None,
            muted: false,
            media_permission: MediaPermission::Ask,
            media_origin: None,
            keep_loaded: false,
            audio_muted: false,
            disabled: false,
            trusted_certificates: Vec::new(),
            proxy: None,
            user_agent: None,
            notify_during_focus: false,
            custom_css: None,
            custom_js: None,
            ai_access: AiAccess::default(),
            ai_instructions: None,
            mcp_shared: false,
        };
        c.services.push(service.clone());
        Ok(service)
    })?;
    Ok(service)
}

/// Renames, moves or changes the URL of a service. The id, and therefore the
/// browsing profile, never changes.
#[tauri::command]
pub fn update_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    input: ServiceInput,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    // The catalog id is fixed at creation; editing keeps the stored one.
    let ServiceInput {
        name,
        url,
        workspace_id,
        ..
    } = input;
    let name = normalize_name(&name)?;
    let url = normalize_service_url(&url)?;
    let (url_changed, config) = store.update(|c| {
        c.move_service_to_workspace(&id, &workspace_id)?;
        let service = c.service_mut(&id)?;
        let url_changed = service.url != url.as_str();
        service.name = name;
        service.url = url.to_string();
        Ok(url_changed)
    })?;
    if url_changed {
        views.navigate_if_loaded(&app, &id, url)?;
    }
    Ok(config)
}

/// Adds a copy of a service right after it: same address, options and
/// icon, with a session of its own (it starts signed out).
#[tauri::command]
pub fn duplicate_service<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    name: String,
) -> AppResult<Service> {
    ensure_main(&webview)?;
    let name = normalize_name(&name)?;
    let (service, _) = store.update(|c| {
        let original = c.service(&id)?.clone();
        let copy = Service {
            id: new_id(),
            name,
            disabled: false,
            // A copy signs in to another account: it is shared only on request.
            mcp_shared: false,
            ..original
        };
        let at = c
            .services
            .iter()
            .position(|s| s.id == id)
            .map_or(c.services.len(), |i| i + 1);
        c.services.insert(at, copy.clone());
        Ok(copy)
    })?;
    icons::copy(store.data_dir(), &id, &service.id);
    Ok(service)
}

/// Clears the cookies, storage and cache of a loaded service, which signs
/// it out, and opens its address again. Its settings stay.
#[tauri::command]
pub async fn clear_service_data<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    store.snapshot().service(&id)?;
    views.clear_data(&app, &id)
}

/// Sets the custom CSS and JavaScript of a service (empty removes them). A
/// loaded service loads its page again with them.
#[tauri::command]
pub async fn set_service_custom_code<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    css: String,
    js: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let css = customize::normalize(&css)?;
    let js = customize::normalize(&js)?;
    let (changed, config) = store.update(|c| {
        let service = c.service_mut(&id)?;
        let changed = service.custom_css != css || service.custom_js != js;
        service.custom_css = css.clone();
        service.custom_js = js.clone();
        Ok(changed)
    })?;
    if changed {
        views.apply_custom_code(&app, &id)?;
    }
    Ok(config)
}

/// Sets or changes the password that locks Portelo; changing it needs the
/// current one.
#[tauri::command]
pub async fn set_lock_password<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    current: Option<String>,
    password: String,
) -> AppResult<LockStatus> {
    ensure_main(&webview)?;
    let hashing = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        hashing
            .state::<Lock>()
            .set_password(current.as_deref(), &password)
    })
    .await
    .map_err(|e| AppError::Storage(e.to_string()))??;
    Ok(lock_status(&app))
}

/// Removes the password, which needs the current one.
#[tauri::command]
pub async fn remove_lock_password<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    current: String,
) -> AppResult<LockStatus> {
    ensure_main(&webview)?;
    let checking = app.clone();
    let removed = tauri::async_runtime::spawn_blocking(move || {
        checking.state::<Lock>().remove_password(&current)
    })
    .await
    .map_err(|e| AppError::Storage(e.to_string()))?;
    if let Err(AppError::LockWrongPassword) = &removed {
        wrong_password_delay().await;
    }
    removed?;
    app.state::<ViewManager>().apply_lock(&app, false);
    Ok(lock_status(&app))
}

/// Locks Portelo: every service hides until the password is typed.
#[tauri::command]
pub fn lock_app<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    lock: State<'_, Lock>,
    views: State<'_, ViewManager>,
) -> AppResult<LockStatus> {
    ensure_main(&webview)?;
    lock.lock()?;
    views.apply_lock(&app, true);
    Ok(lock_status(&app))
}

#[tauri::command]
pub async fn unlock_app<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    password: String,
) -> AppResult<LockStatus> {
    ensure_main(&webview)?;
    let checking = app.clone();
    let unlocked =
        tauri::async_runtime::spawn_blocking(move || checking.state::<Lock>().unlock(&password))
            .await
            .map_err(|e| AppError::Storage(e.to_string()))?;
    if unlocked.is_err() {
        wrong_password_delay().await;
    }
    unlocked?;
    app.state::<ViewManager>().apply_lock(&app, false);
    Ok(lock_status(&app))
}

/// Slows down guessing the password.
async fn wrong_password_delay() {
    #[cfg(not(test))]
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
}

#[tauri::command]
pub fn reorder_services<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    workspace_id: String,
    ordered_ids: Vec<String>,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) =
        store.update(|c| c.reorder_workspace_services(&workspace_id, &ordered_ids))?;
    Ok(config)
}

/// Deletes a service, closes its webview and removes its browsing profile.
#[tauri::command]
pub async fn delete_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    store.snapshot().service(&id)?;
    views.unload(&app, &id)?;
    let (_, config) = store.update(|c| {
        c.services.retain(|s| s.id != id);
        Ok(())
    })?;
    store.delete_profile(&id)?;
    // WKWebView keeps the profile in a data store named by the service UUID,
    // not in the profile folder. Tauri's mock runtime cannot remove one.
    #[cfg(all(target_os = "macos", not(test)))]
    if let Ok(uuid) = uuid::Uuid::parse_str(&id) {
        if let Err(e) = app.remove_data_store(*uuid.as_bytes()).await {
            log::warn!("cannot remove the data store of service {id}: {e}");
        }
    }
    icons::remove(store.data_dir(), &id);
    icons::remove_custom(store.data_dir(), &id);
    Ok(config)
}

/// Shows a service in the content area. Webviews are created here, on first
/// selection, never at startup. Async: creating webviews from a synchronous
/// command deadlocks on Windows.
#[tauri::command]
pub async fn show_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: Option<String>,
    bounds: Bounds,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let Some(id) = id else {
        views.set_bounds(&app, bounds);
        views.clear_active(&app);
        return Ok(store.snapshot());
    };
    let (workspace_changed, config) = store.update(|c| {
        let workspace_id = c.service(&id)?.workspace_id.clone();
        let changed = c.selected_workspace_id.as_deref() != Some(workspace_id.as_str());
        c.selected_workspace_id = Some(workspace_id.clone());
        c.selected_service_by_workspace
            .insert(workspace_id, id.clone());
        Ok(changed)
    })?;
    if workspace_changed {
        tray::refresh(&app);
    }
    if config.service(&id)?.disabled {
        // Selected, but nothing to show: the UI offers to enable it.
        views.set_bounds(&app, bounds);
        views.clear_active(&app);
    } else {
        views.show(&app, &id, bounds)?;
    }
    Ok(config)
}

#[tauri::command]
pub async fn set_content_bounds<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    bounds: Bounds,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.set_bounds(&app, bounds);
    Ok(())
}

/// Child webviews are drawn above the Portelo UI, so they are hidden while a
/// dialog or menu covers the content area.
#[tauri::command]
pub async fn set_overlay_open<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    open: bool,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.set_overlay_open(&app, open);
    Ok(())
}

#[tauri::command]
pub async fn reload_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.reload(&app, &id)
}

#[tauri::command]
pub async fn retry_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    id: String,
    bounds: Bounds,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.retry(&app, &id, bounds)
}

#[tauri::command]
pub async fn unload_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.unload(&app, &id)
}

/// Opens the configured URL of a service in the system browser. The URL comes
/// from the stored config, never from the caller.
#[tauri::command]
pub fn open_service_in_browser<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let url = normalize_service_url(&store.snapshot().service(&id)?.url)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| AppError::OpenExternal(e.to_string()))
}

/// Zooms the pages of a service in or out, or back to 100 %. The level is
/// stored, so it survives restarts and unloads.
#[tauri::command]
pub fn zoom_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    step: ZoomStep,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (level, config) = store.update(|c| {
        let service = c.service_mut(&id)?;
        let level = zoom::step(service.zoom.unwrap_or(1.0), step);
        service.zoom = zoom::stored(level);
        Ok(level)
    })?;
    views.set_zoom(&app, &id, level)?;
    Ok(config)
}

/// Goes back in the history of a loaded service.
#[tauri::command]
pub async fn go_back<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.navigate_history(&app, &id, false)
}

#[tauri::command]
pub async fn go_forward<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.navigate_history(&app, &id, true)
}

/// Silences (or not) the desktop notifications of a service.
#[tauri::command]
pub fn set_service_muted<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    muted: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.muted = muted;
        Ok(())
    })?;
    Ok(config)
}

/// Silences the desktop notifications of every service.
#[tauri::command]
pub fn set_do_not_disturb<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    enabled: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.do_not_disturb = enabled;
        Ok(())
    })?;
    tray::refresh(&app);
    Ok(config)
}

/// Stores how microphone and camera requests of the service's own site
/// (the origin of its URL) are answered. Its requests waiting for the user
/// follow a new allow or deny at once.
#[tauri::command]
pub fn set_media_permission<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    media_requests: State<'_, MediaRequests>,
    id: String,
    permission: MediaPermission,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (own_origin, config) = store.update(|c| {
        let service = c.service_mut(&id)?;
        service.media_permission = permission;
        service.media_origin = None;
        Ok(crate::config::web_origin(&service.url))
    })?;
    if let (Some(origin), true) = (own_origin, permission != MediaPermission::Ask) {
        let open = media_requests.take_for_origin(&id, &origin);
        media::resolve(&app, open, permission == MediaPermission::Allow);
    }
    Ok(config)
}

/// Answers a microphone or camera request. With `remember`, the answer is
/// stored for the service and the requesting origin, and applied to the
/// service's other waiting requests from that origin.
#[tauri::command]
pub fn answer_permission_request<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    media_requests: State<'_, MediaRequests>,
    id: u64,
    allow: bool,
    remember: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let prompt = media_requests.take(id)?;
    let service_id = prompt.service_id.clone();
    let origin = prompt.origin.clone();
    let mut prompts = vec![prompt];
    let config = if remember {
        let stored = store.update(|c| {
            let service = c.service_mut(&service_id)?;
            service.media_permission = if allow {
                MediaPermission::Allow
            } else {
                MediaPermission::Deny
            };
            // `None` stands for the service's own origin.
            service.media_origin = (crate::config::web_origin(&service.url).as_deref()
                != Some(origin.as_str()))
            .then(|| origin.clone());
            Ok(())
        });
        match stored {
            Ok((_, config)) => {
                prompts.extend(media_requests.take_for_origin(&service_id, &origin));
                config
            }
            Err(e) => {
                media::resolve(&app, prompts, false);
                return Err(e);
            }
        }
    } else {
        store.snapshot()
    };
    media::resolve(&app, prompts, allow);
    Ok(config)
}

/// Finds text in the page of a loaded service (see `ViewManager::find`).
#[tauri::command]
pub async fn find_in_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    id: String,
    query: String,
    backwards: bool,
    again: bool,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.find(&app, &id, query, backwards, again)
}

#[tauri::command]
pub async fn stop_find<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    views: State<'_, ViewManager>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    views.stop_find(&app, &id)
}

/// Total unread messages of every service, shown in the tray and the title.
#[tauri::command]
pub fn set_unread_count<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    count: u32,
) -> AppResult<()> {
    ensure_main(&webview)?;
    tray::set_unread(&app, count);
    Ok(())
}

/// Opens a completed download with the default application. Files that run
/// code are refused: the UI offers their folder instead.
#[tauri::command]
pub fn open_download<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    downloads: State<'_, DownloadManager>,
    id: u64,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let path = downloads.completed_path(id)?;
    if crate::downloads::is_risky(&path) {
        return Err(AppError::DownloadUnsafe);
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::OpenExternal(e.to_string()))
}

#[tauri::command]
pub fn show_download_in_folder<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    downloads: State<'_, DownloadManager>,
    id: u64,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let path = downloads.completed_path(id)?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| AppError::OpenExternal(e.to_string()))
}

/// Forgets finished downloads (the files stay on disk).
#[tauri::command]
pub fn clear_downloads<R: Runtime>(
    webview: Webview<R>,
    downloads: State<'_, DownloadManager>,
) -> AppResult<Vec<Download>> {
    ensure_main(&webview)?;
    downloads.clear();
    Ok(downloads.list())
}

/// Downloads and caches the icon a service's web page declares. `page`
/// overrides the page to inspect (catalog entries whose app URL hides the
/// icon behind a login). Returns the icon as a data URL, or `None`.
#[tauri::command]
pub async fn fetch_service_icon<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    page: Option<String>,
) -> AppResult<Option<String>> {
    ensure_main(&webview)?;
    let service_url = store.snapshot().service(&id)?.url.clone();
    let page = normalize_service_url(page.as_deref().unwrap_or(&service_url))?;
    let Some((bytes, format)) = icons::discover(&page).await else {
        return Ok(None);
    };
    // The service may have been deleted while downloading.
    if store.snapshot().service(&id).is_err() {
        return Ok(None);
    }
    icons::save(store.data_dir(), &id, &bytes, format)
        .map(Some)
        .map_err(|e| AppError::Storage(format!("cannot store icon: {e}")))
}

#[cfg(test)]
mod tests {
    use super::sanitize_catalog_id;

    #[test]
    fn keeps_only_well_formed_catalog_ids() {
        let keep = |id: &str| sanitize_catalog_id(Some(id.to_string()));
        assert_eq!(keep("google-calendar").as_deref(), Some("google-calendar"));
        assert_eq!(keep("x2").as_deref(), Some("x2"));
        for bad in ["", "Slack", "../etc", "a b", "ñ", &"a".repeat(41)] {
            assert_eq!(keep(bad), None, "{bad}");
        }
        assert_eq!(sanitize_catalog_id(None), None);
    }
}

/// Keeps a service loaded however long it stays hidden, so it keeps
/// notifying.
#[tauri::command]
pub fn set_keep_loaded<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    keep: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.keep_loaded = keep;
        Ok(())
    })?;
    Ok(config)
}

/// Stores the general settings: the theme, after how many minutes hidden
/// services are unloaded (`None` keeps them loaded) and whether links to
/// another service's site open in that service, and the language (`None`
/// follows the desktop).
#[tauri::command]
// Each setting is a named argument of the IPC call.
#[allow(clippy::too_many_arguments)]
pub fn update_settings<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    autostart: State<'_, Autostart>,
    theme: Theme,
    unload_after_minutes: Option<u32>,
    route_links: bool,
    language: Option<Language>,
    launch_at_login: bool,
    check_updates: bool,
    focus_minutes: u32,
    break_minutes: u32,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    if !FOCUS_MINUTES.contains(&focus_minutes) {
        return Err(AppError::InvalidFocusTime(
            *FOCUS_MINUTES.start(),
            *FOCUS_MINUTES.end(),
        ));
    }
    if !BREAK_MINUTES.contains(&break_minutes) {
        return Err(AppError::InvalidBreakTime(
            *BREAK_MINUTES.start(),
            *BREAK_MINUTES.end(),
        ));
    }
    if let Some(minutes) = unload_after_minutes {
        if !UNLOAD_MINUTES.contains(&minutes) {
            return Err(AppError::InvalidIdleTime(
                *UNLOAD_MINUTES.start(),
                *UNLOAD_MINUTES.end(),
            ));
        }
    }
    // First, so a failure leaves the stored choice as it was.
    if launch_at_login != store.snapshot().launch_at_login {
        autostart.set(launch_at_login)?;
    }
    let (_, config) = store.update(|c| {
        c.launch_at_login = launch_at_login;
        c.check_updates = check_updates;
        c.theme = theme;
        c.unload_after_minutes = unload_after_minutes;
        c.route_links = route_links;
        c.language = language;
        c.focus_minutes = focus_minutes;
        c.break_minutes = break_minutes;
        Ok(())
    })?;
    theme::apply(&app, theme);
    tray::refresh(&app);
    // Menus need the process's main thread, which tests do not run on.
    #[cfg(all(target_os = "macos", not(test)))]
    crate::macos::refresh_menu(&app);
    Ok(config)
}

/// Unloads every hidden service now (except those kept loaded or busy).
/// Returns how many were unloaded.
#[tauri::command]
pub fn unload_idle_now<R: Runtime>(app: AppHandle<R>, webview: Webview<R>) -> AppResult<usize> {
    ensure_main(&webview)?;
    Ok(idle::unload_idle(&app, std::time::Duration::ZERO))
}

/// Memory used by Portelo and its web engine processes; `None` where it
/// cannot be measured.
#[tauri::command]
pub fn get_memory_usage<R: Runtime>(webview: Webview<R>) -> AppResult<Option<MemoryUsage>> {
    ensure_main(&webview)?;
    Ok(idle::memory_usage())
}

/// Mutes or unmutes the sound of a service's pages.
#[tauri::command]
pub fn set_service_audio_muted<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    muted: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.audio_muted = muted;
        Ok(())
    })?;
    views.set_audio_muted(&app, &id, muted)?;
    Ok(config)
}

/// Disables a service (its view is unloaded and never created while
/// disabled; the profile is kept) or enables it again.
#[tauri::command]
pub async fn set_service_disabled<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    disabled: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.disabled = disabled;
        Ok(())
    })?;
    if disabled {
        views.unload(&app, &id)?;
    }
    Ok(config)
}

/// Navigates a loaded service to a page of its own site (a routed link).
#[tauri::command]
pub fn navigate_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    url: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let service = store.snapshot().service(&id)?.clone();
    let url = url::Url::parse(&url).map_err(|e| AppError::UrlInvalid(e.to_string()))?;
    if !routing::same_site(&url, &service.url) {
        return Err(AppError::UrlInvalid(
            "the address is not on the service's site".to_string(),
        ));
    }
    views.navigate_if_loaded(&app, &id, url)
}

/// Moves a service to the end of another workspace (dragged onto it). Its
/// session is kept.
#[tauri::command]
pub fn move_service_to_workspace<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    workspace_id: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| c.move_service_to_workspace(&id, &workspace_id))?;
    Ok(config)
}

/// Stores a new order of the workspaces (dragged in the rail).
#[tauri::command]
pub fn reorder_workspaces<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    ordered_ids: Vec<String>,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| c.reorder_workspaces(&ordered_ids))?;
    // The tray lists the workspaces with their Ctrl+N shortcuts.
    tray::refresh(&app);
    Ok(config)
}

/// Sets the proxy and user agent of a service; empty texts mean the
/// system's proxy and the engine's user agent. A loaded service reloads.
#[tauri::command]
pub fn set_service_network<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    proxy: String,
    user_agent: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let proxy = network::normalize_proxy(&proxy)?;
    let user_agent = network::normalize_user_agent(&user_agent)?;
    let (changed, config) = store.update(|c| {
        let service = c.service_mut(&id)?;
        let changed = service.proxy != proxy || service.user_agent != user_agent;
        service.proxy = proxy.clone();
        service.user_agent = user_agent.clone();
        Ok(changed)
    })?;
    if changed {
        views.set_network(&app, &id, proxy, user_agent)?;
    }
    Ok(config)
}

/// Trusts, for this service only, the certificate its server presented and
/// the engine rejected, then loads the page again. Only the certificate on
/// the error card can be trusted: same host and fingerprint.
#[tauri::command]
pub fn trust_certificate<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    views: State<'_, ViewManager>,
    id: String,
    host: String,
    fingerprint: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (certificate, page) = views
        .rejected_certificate(&id)
        .filter(|(c, _)| c.host == host && c.fingerprint == fingerprint && c.can_be_trusted())
        .ok_or(AppError::CertificateNotPending)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?
            .trust_certificate(&certificate.host, &certificate.fingerprint);
        Ok(())
    })?;
    log::info!("service {id}: certificate of {host} trusted");
    let page = url::Url::parse(&page).map_err(|e| AppError::UrlInvalid(e.to_string()))?;
    views.navigate_if_loaded(&app, &id, page)?;
    Ok(config)
}

/// Stops trusting the certificate of `host` for a service. WebKitGTK keeps
/// certificates it was told to accept until Portelo restarts.
#[tauri::command]
pub fn remove_trusted_certificate<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    host: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?
            .trusted_certificates
            .retain(|t| t.host != host);
        Ok(())
    })?;
    Ok(config)
}

/// Looks for a newer version now (the "check now" button).
#[tauri::command]
pub async fn check_for_updates<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
) -> AppResult<Option<UpdateInfo>> {
    ensure_main(&webview)?;
    updates::check(&app).await
}

/// Downloads, verifies and installs the new version, then restarts Portelo.
#[tauri::command]
pub async fn install_update<R: Runtime>(app: AppHandle<R>, webview: Webview<R>) -> AppResult<()> {
    ensure_main(&webview)?;
    updates::install(&app).await
}

/// Opens the page of the latest release, for builds a package manager
/// updates.
#[tauri::command]
pub fn open_release_page<R: Runtime>(app: AppHandle<R>, webview: Webview<R>) -> AppResult<()> {
    ensure_main(&webview)?;
    updates::open_release_page(&app)
}

/// Saves the configuration (without sessions) to the downloads folder and
/// returns the path of the file written.
#[tauri::command]
pub fn export_config<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
) -> AppResult<String> {
    ensure_main(&webview)?;
    let dir = app
        .path()
        .download_dir()
        .map_err(|e| AppError::Storage(format!("no downloads folder: {e}")))?;
    let file = backup::export(&store.snapshot(), store.data_dir());
    let path = backup::write_export(&dir, &file)?;
    log::info!("configuration exported to {}", path.display());
    Ok(path.to_string_lossy().into_owned())
}

/// What importing an export would add, without changing anything.
#[tauri::command]
pub fn preview_config_import<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    content: String,
) -> AppResult<ImportSummary> {
    ensure_main(&webview)?;
    let file = backup::parse(&content)?;
    let (summary, _) = backup::apply(&mut store.snapshot(), &file, true);
    Ok(summary)
}

/// Adds the workspaces and services of an export. Trusted certificates,
/// devices allowed without asking and proxies are only kept with
/// `keep_sensitive`. Its settings are returned in the summary, for the
/// interface to apply if the user wants them.
#[tauri::command]
pub fn import_config<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    content: String,
    keep_sensitive: bool,
) -> AppResult<ImportSummary> {
    ensure_main(&webview)?;
    let file = backup::parse(&content)?;
    let ((summary, images), _) = store.update(|c| Ok(backup::apply(c, &file, keep_sensitive)))?;
    backup::store_images(store.data_dir(), images);
    log::info!(
        "imported {} workspaces and {} services ({} skipped)",
        summary.workspaces,
        summary.services,
        summary.skipped
    );
    tray::refresh(&app);
    Ok(summary)
}

/// Sets when the services of a workspace may notify; `None` is always.
#[tauri::command]
pub fn set_workspace_hours<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    hours: Option<NotificationHours>,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let hours = hours.map(NotificationHours::validated).transpose()?;
    let (_, config) = store.update(|c| {
        c.workspaces
            .iter_mut()
            .find(|w| w.id == id)
            .ok_or_else(|| AppError::WorkspaceNotFound(id.clone()))?
            .notification_hours = hours;
        Ok(())
    })?;
    Ok(config)
}

/// Lets a service notify during the focus time of a pomodoro, or not.
#[tauri::command]
pub fn set_notify_during_focus<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    allowed: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.notify_during_focus = allowed;
        Ok(())
    })?;
    Ok(config)
}

/// Starts a pomodoro with its focus time.
#[tauri::command]
pub fn start_focus<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    focus: State<'_, Focus>,
) -> AppResult<FocusStatus> {
    ensure_main(&webview)?;
    Ok(focus.start(&store.snapshot(), quiet::now_ms()))
}

/// Ends the current phase: the focus time goes on to the break, and the
/// break ends the pomodoro. `stop` ends the pomodoro at once.
#[tauri::command]
pub fn end_focus_phase<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    focus: State<'_, Focus>,
    stop: bool,
) -> AppResult<Option<FocusStatus>> {
    ensure_main(&webview)?;
    if stop {
        focus.stop();
        return Ok(None);
    }
    Ok(focus.advance(&store.snapshot(), quiet::now_ms()))
}

#[tauri::command]
pub fn add_reminder<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    input: ReminderInput,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| reminders::add(c, input))?;
    Ok(config)
}

#[tauri::command]
pub fn update_reminder<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    input: ReminderInput,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| reminders::update(c, &id, input))?;
    Ok(config)
}

#[tauri::command]
pub fn delete_reminder<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| reminders::remove(c, &id))?;
    Ok(config)
}

/// Marks a reminder done (a repeating one moves on to its next time) or
/// not done again.
#[tauri::command]
pub fn set_reminder_done<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    done: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| reminders::set_done(c, &id, done, quiet::now_ms()))?;
    Ok(config)
}

#[tauri::command]
pub fn snooze_reminder<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    minutes: u32,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| reminders::snooze(c, &id, minutes, quiet::now_ms()))?;
    Ok(config)
}

#[tauri::command]
pub fn clear_done_reminders<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        reminders::clear_done(c);
        Ok(())
    })?;
    Ok(config)
}

/// Providers that have an API key stored (the keys never leave Rust).
#[tauri::command]
pub fn ai_keys<R: Runtime>(webview: Webview<R>, keys: State<'_, AiKeys>) -> AppResult<Vec<String>> {
    ensure_main(&webview)?;
    Ok(keys.ids())
}

/// Adds a provider (`id` none) or changes one. `api_key` none keeps the
/// stored key; empty removes it. The first provider becomes the selected one.
#[tauri::command]
pub fn save_ai_provider<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    keys: State<'_, AiKeys>,
    id: Option<String>,
    provider: AiProviderInput,
    api_key: Option<String>,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let input = provider.validated()?;
    let (id, config) = store.update(|c| {
        let id = match id {
            Some(id) => {
                let existing =
                    c.ai.providers
                        .iter_mut()
                        .find(|p| p.id == id)
                        .ok_or_else(|| AppError::AiProviderNotFound(id.clone()))?;
                existing.name = input.name.clone();
                existing.kind = input.kind;
                existing.base_url = input.base_url.clone();
                existing.model = input.model.clone();
                id
            }
            None => {
                let id = new_id();
                c.ai.providers.push(AiProvider {
                    id: id.clone(),
                    name: input.name.clone(),
                    kind: input.kind,
                    base_url: input.base_url.clone(),
                    model: input.model.clone(),
                });
                id
            }
        };
        if c.ai.selected_provider.is_none() {
            c.ai.selected_provider = Some(id.clone());
        }
        Ok(id)
    })?;
    if let Some(key) = api_key {
        keys.set(&id, &key)?;
    }
    Ok(config)
}

#[tauri::command]
pub fn delete_ai_provider<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    keys: State<'_, AiKeys>,
    id: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.ai.provider(&id)?;
        c.ai.providers.retain(|p| p.id != id);
        if c.ai.selected_provider.as_deref() == Some(id.as_str()) {
            c.ai.selected_provider = c.ai.providers.first().map(|p| p.id.clone());
        }
        Ok(())
    })?;
    keys.retain(&config.ai.providers.iter().map(|p| p.id.as_str()).collect())?;
    Ok(config)
}

/// Makes a provider the assistant's, optionally with another of its models.
#[tauri::command]
pub fn select_ai_provider<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    model: Option<String>,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        let provider =
            c.ai.providers
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or_else(|| AppError::AiProviderNotFound(id.clone()))?;
        if let Some(model) = model {
            let model = model.trim();
            if model.chars().count() > ai::MAX_MODEL || model.chars().any(char::is_control) {
                return Err(AppError::AiProviderInvalid("model".into()));
            }
            provider.model = model.to_string();
        }
        c.ai.selected_provider = Some(id.clone());
        Ok(())
    })?;
    Ok(config)
}

/// Models a provider offers. Uses `api_key` when given (a form not saved
/// yet), or else the stored key of `id`.
#[tauri::command]
pub async fn list_ai_models<R: Runtime>(
    webview: Webview<R>,
    keys: State<'_, AiKeys>,
    id: Option<String>,
    kind: AiProviderKind,
    base_url: String,
    api_key: Option<String>,
) -> AppResult<Vec<String>> {
    ensure_main(&webview)?;
    let base_url = ai::normalize_base_url(&base_url)?;
    let key = api_key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .or_else(|| id.and_then(|id| keys.get(&id)));
    ai_chat::list_models(kind, &base_url, key.as_deref()).await
}

#[tauri::command]
pub fn set_service_ai_access<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    access: AiAccess,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.ai_access = access;
        Ok(())
    })?;
    Ok(config)
}

/// Sets what the assistant should keep in mind in a service.
#[tauri::command]
pub fn set_service_ai_instructions<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    instructions: String,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let instructions = crate::ai::normalize_instructions(&instructions)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.ai_instructions = instructions;
        Ok(())
    })?;
    Ok(config)
}

/// Opens a link from an answer of the assistant: in the service whose site it
/// points to, or in the system browser.
#[tauri::command]
pub fn open_ai_link<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    service_id: Option<String>,
    url: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let url = ai_link(&url)?;
    crate::views::open_link(&app, service_id.as_deref().unwrap_or(""), &url);
    Ok(())
}

/// Checks a link the assistant wrote: only complete http(s) addresses.
fn ai_link(input: &str) -> AppResult<url::Url> {
    let lower = input.trim().to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(AppError::UrlInvalid(
            "only http and https links open".into(),
        ));
    }
    crate::validation::normalize_service_url(input)
}

/// Sends the conversation to the selected provider and streams the answer
/// through `on_event`. With a service, the assistant gets the tools its
/// access allows.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn ai_chat<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    keys: State<'_, AiKeys>,
    requests: State<'_, AiRequests>,
    request_id: String,
    service_id: Option<String>,
    messages: Vec<ChatMessage>,
    on_event: tauri::ipc::Channel<ChatEvent>,
) -> AppResult<AssistantTurn> {
    ensure_main(&webview)?;
    if app.state::<Lock>().is_locked() {
        return Err(AppError::Locked);
    }
    let config = store.snapshot();
    let provider = config.ai.current()?.clone();
    let key = keys.get(&provider.id);
    let service = match &service_id {
        Some(id) => Some(config.service(id)?.clone()),
        None => None,
    };
    let access = service.as_ref().map_or(AiAccess::Off, |s| s.ai_access);
    let system = ai_chat::system_prompt(
        service.as_ref().map(|s| (s.name.as_str(), s.url.as_str())),
        access,
        service.as_ref().and_then(|s| s.ai_instructions.as_deref()),
    );
    let tools = if service.is_some() {
        ai_page::tools(access)
    } else {
        Vec::new()
    };
    let cancel = requests.start(&request_id);
    let answer = ai_chat::complete(
        &provider,
        key.as_deref(),
        &system,
        &tools,
        &messages,
        |text| {
            let _ = on_event.send(ChatEvent::Text {
                delta: text.to_string(),
            });
        },
    );
    let result = tokio::select! {
        result = answer => result,
        _ = cancel.notified() => Err(AppError::AiCancelled),
    };
    requests.finish(&request_id);
    result
}

#[tauri::command]
pub fn ai_cancel<R: Runtime>(
    webview: Webview<R>,
    requests: State<'_, AiRequests>,
    request_id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    requests.cancel(&request_id);
    Ok(())
}

/// Runs a tool of the assistant in the page of a service.
#[tauri::command]
pub async fn ai_page_tool<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    service_id: String,
    tool: String,
    arguments: serde_json::Value,
) -> AppResult<serde_json::Value> {
    ensure_main(&webview)?;
    ai_page::run(&app, &service_id, &tool, &arguments).await
}

/// The agent server's port, token and why it could not start.
#[tauri::command]
pub fn mcp_status<R: Runtime>(webview: Webview<R>, mcp: State<'_, Mcp>) -> AppResult<McpStatus> {
    ensure_main(&webview)?;
    mcp.status()
}

/// Turns the agent server on or off, or moves it to another port.
#[tauri::command]
pub fn set_mcp_settings<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    enabled: bool,
    port: u16,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    mcp::check_port(port)?;
    let (_, config) = store.update(|c| {
        c.mcp = McpSettings { enabled, port };
        Ok(())
    })?;
    mcp::apply(&app);
    Ok(config)
}

#[tauri::command]
pub fn regenerate_mcp_token<R: Runtime>(
    webview: Webview<R>,
    mcp: State<'_, Mcp>,
) -> AppResult<McpStatus> {
    ensure_main(&webview)?;
    mcp.regenerate_token()?;
    mcp.status()
}

/// Lets outside agents use a service, or stops them.
#[tauri::command]
pub fn set_service_mcp_shared<R: Runtime>(
    webview: Webview<R>,
    store: State<'_, ConfigStore>,
    id: String,
    shared: bool,
) -> AppResult<AppConfig> {
    ensure_main(&webview)?;
    let (_, config) = store.update(|c| {
        c.service_mut(&id)?.mcp_shared = shared;
        Ok(())
    })?;
    Ok(config)
}

/// Allows or denies an action an outside agent is waiting to do.
#[tauri::command]
pub fn answer_mcp_approval<R: Runtime>(
    webview: Webview<R>,
    mcp: State<'_, Mcp>,
    id: u64,
    allow: bool,
) -> AppResult<()> {
    ensure_main(&webview)?;
    mcp.answer(id, allow)
}

/// What outside agents did lately, newest first.
#[tauri::command]
pub fn mcp_activity<R: Runtime>(
    webview: Webview<R>,
    mcp: State<'_, Mcp>,
) -> AppResult<Vec<McpActivity>> {
    ensure_main(&webview)?;
    Ok(mcp.activity())
}
