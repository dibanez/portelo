//! New versions: installed by Portelo itself, or announced to the user.
//!
//! Only release builds carry the updater configuration (endpoint and public
//! key, added by the release workflow), and on Linux only the AppImage can
//! update itself: `.deb`, Flatpak and Snap installs are updated by their
//! package manager, so for them Portelo only reads the version the endpoint
//! announces and tells the user. Updates are signed; the updater checks the
//! signature, and the version it was signed for, before installing.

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
/// The package manager that updates this copy of Portelo, when it is not
/// Portelo itself.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Package {
    /// A `.deb` (or another package of the distribution).
    System,
    Flatpak,
    Snap,
}

/// What the interface shows about updates.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current_version: String,
    /// This build can update itself.
    pub supported: bool,
    /// This build looks for new versions (itself or to announce them).
    pub checks: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<Package>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available: Option<UpdateInfo>,
}

/// Where new versions are announced, how this build gets them, and the
/// update found, if any.
#[derive(Default)]
pub struct Updates {
    /// The updater endpoint (`latest.json`); `None` in development builds.
    endpoint: Option<String>,
    package: Option<Package>,
    available: Mutex<Option<UpdateInfo>>,
}

/// How this copy of Portelo was installed decides who updates it: `None`
/// when it updates itself (AppImage, Windows, macOS).
pub fn package_manager(linux: bool, appimage: bool, flatpak: bool, snap: bool) -> Option<Package> {
    if flatpak {
        Some(Package::Flatpak)
    } else if snap {
        Some(Package::Snap)
    } else if linux && !appimage {
        Some(Package::System)
    } else {
        None
    }
}

/// The page of the latest release, for an endpoint that serves the
/// `latest.json` of GitHub's latest release.
pub fn release_page(endpoint: &str) -> Option<String> {
    endpoint
        .strip_suffix("/releases/latest/download/latest.json")
        .filter(|repo| repo.starts_with("https://github.com/"))
        .map(|repo| format!("{repo}/releases/latest"))
}

/// The version announced by an update manifest, when it is newer than
/// `current`.
pub fn newer_version(manifest: &serde_json::Value, current: &str) -> Option<UpdateInfo> {
    let announced = manifest.get("version")?.as_str()?;
    let version = semver::Version::parse(announced.trim_start_matches('v')).ok()?;
    let current = semver::Version::parse(current).ok()?;
    (version > current).then(|| UpdateInfo {
        version: version.to_string(),
        notes: manifest
            .get("notes")
            .and_then(|n| n.as_str())
            .filter(|n| !n.trim().is_empty())
            .map(str::to_string),
    })
}

impl Updates {
    /// `endpoint`: the updater endpoint the build carries, if any.
    pub fn new(endpoint: Option<String>) -> Self {
        let env = |name: &str| std::env::var_os(name).is_some();
        Self {
            endpoint,
            package: package_manager(
                cfg!(target_os = "linux"),
                env("APPIMAGE"),
                env("FLATPAK_ID"),
                env("SNAP_NAME"),
            ),
            available: Mutex::new(None),
        }
    }

    fn supported(&self) -> bool {
        self.endpoint.is_some() && self.package.is_none()
    }

    pub fn status<R: Runtime>(&self, app: &AppHandle<R>) -> UpdateStatus {
        UpdateStatus {
            current_version: app.package_info().version.to_string(),
            supported: self.supported(),
            checks: self.endpoint.is_some(),
            package: self.endpoint.is_some().then_some(self.package).flatten(),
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
        Some(updates) if updates.supported() => Ok(()),
        _ => Err(AppError::UpdatesUnsupported),
    }
}

/// Looks for a newer version; tells the interface when there is one.
pub async fn check<R: Runtime>(app: &AppHandle<R>) -> AppResult<Option<UpdateInfo>> {
    let (endpoint, supported) = match app.try_state::<Updates>() {
        Some(updates) => (updates.endpoint.clone(), updates.supported()),
        None => (None, false),
    };
    let Some(endpoint) = endpoint else {
        return Err(AppError::UpdatesUnsupported);
    };
    let info = if supported {
        check_updater(app).await?
    } else {
        check_manifest(app, &endpoint).await?
    };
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

/// Asks the updater, which also finds the package for this platform.
async fn check_updater<R: Runtime>(app: &AppHandle<R>) -> AppResult<Option<UpdateInfo>> {
    use tauri_plugin_updater::UpdaterExt;
    let failed = |e: tauri_plugin_updater::Error| AppError::Update(e.to_string());
    let update = app
        .updater()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)?;
    Ok(update.map(|u| UpdateInfo {
        version: u.version,
        notes: u.body.filter(|b| !b.trim().is_empty()),
    }))
}

/// Reads the version the endpoint announces; nothing is downloaded.
async fn check_manifest<R: Runtime>(
    app: &AppHandle<R>,
    endpoint: &str,
) -> AppResult<Option<UpdateInfo>> {
    let failed = |e: reqwest::Error| AppError::Update(e.to_string());
    let manifest: serde_json::Value = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(failed)?
        .get(endpoint)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?
        .json()
        .await
        .map_err(failed)?;
    Ok(newer_version(
        &manifest,
        &app.package_info().version.to_string(),
    ))
}

/// Opens the page of the latest release in the browser.
pub fn open_release_page<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let page = app
        .try_state::<Updates>()
        .and_then(|u| u.endpoint.as_deref().and_then(release_page))
        .ok_or(AppError::UpdatesUnsupported)?;
    app.opener()
        .open_url(page, None::<&str>)
        .map_err(|e| AppError::OpenExternal(e.to_string()))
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
/// the user leaves automatic checks on (also in builds that only announce
/// new versions).
pub fn start(app: AppHandle) {
    if app.state::<Updates>().endpoint.is_none() {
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
        assert_eq!(package_manager(true, true, false, false), None);
        assert_eq!(
            package_manager(true, false, false, false),
            Some(Package::System)
        );
        assert_eq!(
            package_manager(true, false, true, false),
            Some(Package::Flatpak)
        );
        assert_eq!(
            package_manager(true, false, false, true),
            Some(Package::Snap)
        );
        assert_eq!(package_manager(false, false, false, false), None); // Windows, macOS
    }

    #[test]
    fn finds_the_release_page_of_a_github_endpoint() {
        assert_eq!(
            release_page("https://github.com/someone/portelo/releases/latest/download/latest.json")
                .as_deref(),
            Some("https://github.com/someone/portelo/releases/latest")
        );
        assert_eq!(
            release_page("https://example.com/releases/latest/download/latest.json"),
            None
        );
        assert_eq!(
            release_page("https://github.com/someone/portelo/latest.json"),
            None
        );
    }

    #[test]
    fn announces_only_newer_versions() {
        let manifest =
            serde_json::json!({ "version": "0.3.0", "notes": "Faster", "platforms": {} });
        assert_eq!(
            newer_version(&manifest, "0.2.0"),
            Some(UpdateInfo {
                version: "0.3.0".into(),
                notes: Some("Faster".into())
            })
        );
        assert_eq!(newer_version(&manifest, "0.3.0"), None);
        assert_eq!(newer_version(&manifest, "0.10.0"), None);
        assert_eq!(
            newer_version(
                &serde_json::json!({ "version": "v0.10.0", "notes": " " }),
                "0.9.1"
            ),
            Some(UpdateInfo {
                version: "0.10.0".into(),
                notes: None
            })
        );
        assert_eq!(
            newer_version(&serde_json::json!({ "version": "soon" }), "0.2.0"),
            None
        );
        assert_eq!(newer_version(&serde_json::json!({}), "0.2.0"), None);
    }

    #[test]
    fn status_serializes_for_the_ui() {
        let status = UpdateStatus {
            current_version: "0.1.0".into(),
            supported: false,
            checks: true,
            package: Some(Package::Flatpak),
            available: Some(UpdateInfo {
                version: "0.2.0".into(),
                notes: None,
            }),
        };
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({
                "currentVersion": "0.1.0",
                "supported": false,
                "checks": true,
                "package": "flatpak",
                "available": { "version": "0.2.0" }
            })
        );
    }
}
