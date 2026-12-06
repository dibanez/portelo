//! Automatic updates, for the builds that can replace themselves.
//!
//! Only release builds carry the updater configuration (endpoint and public
//! key, added by the release workflow), and on Linux only the AppImage can
//! update itself: `.deb`, Flatpak and Snap installs are updated by their
//! package manager. Updates are signed; the updater checks the signature,
//! and the version it was signed for, before installing.

use std::{sync::Mutex, time::Duration};

use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, Manager, Runtime};

use crate::{
    config::ConfigStore,
    error::{AppError, AppResult},
    views::MAIN_WEBVIEW,
};

pub const UPDATE_EVENT: &str = "update-available";
/// First automatic check, once the services have started loading.
const FIRST_CHECK: Duration = Duration::from_secs(30);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// What the interface shows about updates.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current_version: String,
    /// This build can update itself.
    pub supported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available: Option<UpdateInfo>,
}

/// Whether this build updates itself, and the update found, if any.
#[derive(Default)]
pub struct Updates {
    supported: bool,
    available: Mutex<Option<UpdateInfo>>,
}

/// How this copy of Portelo was installed decides who updates it.
pub fn installation_updatable(linux: bool, appimage: bool, flatpak: bool, snap: bool) -> bool {
    if flatpak || snap {
        return false;
    }
    !linux || appimage
}

impl Updates {
    /// `configured`: the build carries the updater configuration.
    pub fn new(configured: bool) -> Self {
        let env = |name: &str| std::env::var_os(name).is_some();
        Self {
            supported: configured
                && installation_updatable(
                    cfg!(target_os = "linux"),
                    env("APPIMAGE"),
                    env("FLATPAK_ID"),
                    env("SNAP_NAME"),
                ),
            available: Mutex::new(None),
        }
    }

    pub fn status<R: Runtime>(&self, app: &AppHandle<R>) -> UpdateStatus {
        UpdateStatus {
            current_version: app.package_info().version.to_string(),
            supported: self.supported,
            available: self.available.lock().expect("updates lock").clone(),
        }
    }
}

/// Status for the interface; unsupported when the updater is not set up.
pub fn status<R: Runtime>(app: &AppHandle<R>) -> UpdateStatus {
    match app.try_state::<Updates>() {
        Some(updates) => updates.status(app),
        None => Updates::default().status(app),
    }
}

fn ensure_supported<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    match app.try_state::<Updates>() {
        Some(updates) if updates.supported => Ok(()),
        _ => Err(AppError::UpdatesUnsupported),
    }
}

/// Asks the update endpoint for a newer version; tells the interface when
/// there is one.
pub async fn check<R: Runtime>(app: &AppHandle<R>) -> AppResult<Option<UpdateInfo>> {
    use tauri_plugin_updater::UpdaterExt;
    ensure_supported(app)?;
    let failed = |e: tauri_plugin_updater::Error| AppError::Update(e.to_string());
    let update = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?;
    let info = update.map(|u| UpdateInfo {
        version: u.version,
        notes: u.body.filter(|b| !b.trim().is_empty()),
    });
    *app.state::<Updates>()
        .available
        .lock()
        .expect("updates lock") = info.clone();
    if let Some(info) = &info {
        log::info!("update available: {}", info.version);
        if let Err(e) = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), UPDATE_EVENT, info) {
            log::warn!("cannot announce the update: {e}");
        }
    }
    Ok(info)
}

/// Downloads, verifies and installs the available update, then restarts.
pub async fn install<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    use tauri_plugin_updater::UpdaterExt;
    ensure_supported(app)?;
    let failed = |e: tauri_plugin_updater::Error| AppError::Update(e.to_string());
    let Some(update) = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?
    else {
        return Err(AppError::Update("no update available".to_string()));
    };
    log::info!("installing update {}", update.version);
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(failed)?;
    app.restart();
}

/// Checks in the background shortly after start and then once a day, while
/// the user leaves automatic checks on.
pub fn start(app: AppHandle) {
    if !app.state::<Updates>().supported {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            if app.state::<ConfigStore>().snapshot().check_updates {
                if let Err(e) = check(&app).await {
                    log::warn!("update check failed: {e}");
                }
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_self_contained_builds_update_themselves() {
        // (linux, appimage, flatpak, snap)
        assert!(installation_updatable(true, true, false, false));
        assert!(!installation_updatable(true, false, false, false)); // .deb
        assert!(!installation_updatable(true, false, true, false));
        assert!(!installation_updatable(true, false, false, true));
        assert!(installation_updatable(false, false, false, false)); // Windows, macOS
    }

    #[test]
    fn status_serializes_for_the_ui() {
        let status = UpdateStatus {
            current_version: "0.1.0".into(),
            supported: true,
            available: Some(UpdateInfo {
                version: "0.2.0".into(),
                notes: None,
            }),
        };
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({ "currentVersion": "0.1.0", "supported": true, "available": { "version": "0.2.0" } })
        );
    }
}
