//! Versioned JSON configuration stored in the app data directory.

use crate::ai::{AiAccess, AiSettings};
use crate::certificates::TrustedCertificate;
use crate::i18n::Language;
use crate::quiet::NotificationHours;
use crate::reminders::Reminder;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const CONFIG_VERSION: u32 = 1;
const CONFIG_FILE: &str = "config.json";
const PROFILES_DIR: &str = "profiles";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    /// When its services may notify; `None` is always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification_hours: Option<NotificationHours>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    /// Stable identifier. It names the browsing profile directory, so it must
    /// never change after creation (rename and move keep it).
    pub id: String,
    pub name: String,
    pub url: String,
    pub workspace_id: String,
    /// Entry of the built-in service catalog this service was created from,
    /// if any. Only used by the UI (avatar colour); optional, so configs
    /// written before it existed still load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Zoom level of the service pages; `None` is 100 %.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
    /// Desktop notifications of this service are silenced.
    #[serde(default, skip_serializing_if = "is_false")]
    pub muted: bool,
    /// Answer to the service's requests for the microphone and camera.
    #[serde(default, skip_serializing_if = "MediaPermission::is_ask")]
    pub media_permission: MediaPermission,
    /// Web origin the stored answer applies to; `None` is the origin of the
    /// service URL. Pages of any other origin (the service may navigate
    /// elsewhere) are always asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_origin: Option<String>,
    /// Never unload this view automatically (it keeps notifying).
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_loaded: bool,
    /// The sound of its pages is muted.
    #[serde(default, skip_serializing_if = "is_false")]
    pub audio_muted: bool,
    /// Kept with its session but never loaded, so it shows and notifies nothing.
    #[serde(default, skip_serializing_if = "is_false")]
    pub disabled: bool,
    /// Certificates the engine rejects that the user trusts for this service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trusted_certificates: Vec<TrustedCertificate>,
    /// Proxy for its pages (`scheme://host:port`); `None` is the system's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    /// User agent its pages announce; `None` is the engine's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    /// It may notify during the focus time of a pomodoro.
    #[serde(default, skip_serializing_if = "is_false")]
    pub notify_during_focus: bool,
    /// Style sheet added to the pages of the service's own origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_css: Option<String>,
    /// Script run in the pages of the service's own origin, once their
    /// document is parsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_js: Option<String>,
    /// What the AI assistant may do in the service's page.
    #[serde(default, skip_serializing_if = "AiAccess::is_ask")]
    pub ai_access: AiAccess,
    /// What the user tells the AI assistant to keep in mind in this service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_instructions: Option<String>,
    /// Agents outside Portelo (MCP clients) may use the service, within
    /// what `ai_access` allows.
    #[serde(default, skip_serializing_if = "is_false")]
    pub mcp_shared: bool,
}

impl Service {
    /// Whether the user trusts this exact certificate for `host`.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn trusts_certificate(&self, host: &str, fingerprint: &str) -> bool {
        self.trusted_certificates
            .iter()
            .any(|c| c.host == host && c.fingerprint == fingerprint)
    }

    /// Whether another certificate is trusted for `host`.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn trusts_other_certificate(&self, host: &str, fingerprint: &str) -> bool {
        self.trusted_certificates
            .iter()
            .any(|c| c.host == host && c.fingerprint != fingerprint)
    }

    /// Trusts a certificate for `host`, replacing any other one for that host
    /// (a renewed certificate replaces the old one).
    pub fn trust_certificate(&mut self, host: &str, fingerprint: &str) {
        self.trusted_certificates.retain(|c| c.host != host);
        self.trusted_certificates.push(TrustedCertificate {
            host: host.to_string(),
            fingerprint: fingerprint.to_string(),
        });
    }

    /// Stored microphone and camera answer for a page of `origin`.
    pub fn media_permission_for(&self, origin: &str) -> MediaPermission {
        let applies_to = self.media_origin.clone().or_else(|| web_origin(&self.url));
        if applies_to.as_deref() == Some(origin) {
            self.media_permission
        } else {
            MediaPermission::Ask
        }
    }
}

/// `scheme://host[:port]` of a URL; `None` for opaque origins (`data:`,
/// `about:`...), which never get the microphone or camera.
pub fn web_origin(url: &str) -> Option<String> {
    let origin = url::Url::parse(url).ok()?.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}

/// Stored answer to microphone and camera requests of a service.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MediaPermission {
    /// Ask the user every time (the default).
    #[default]
    Ask,
    Allow,
    Deny,
}

impl MediaPermission {
    fn is_ask(&self) -> bool {
        *self == MediaPermission::Ask
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub version: u32,
    pub workspaces: Vec<Workspace>,
    /// Services in display order; the order within each workspace is the
    /// relative order of its services in this list.
    pub services: Vec<Service>,
    #[serde(default)]
    pub selected_workspace_id: Option<String>,
    /// Last selected service of each workspace.
    #[serde(default)]
    pub selected_service_by_workspace: HashMap<String, String>,
    /// Profiles of deleted services whose directory could not be removed yet.
    #[serde(default)]
    pub pending_profile_deletions: Vec<String>,
    /// Silences the desktop notifications of every service.
    #[serde(default, skip_serializing_if = "is_false")]
    pub do_not_disturb: bool,
    /// Colour scheme of the interface (and the window and service pages).
    #[serde(default, skip_serializing_if = "Theme::is_system")]
    pub theme: Theme,
    /// Unload views that have not been shown for this many minutes; `None`
    /// keeps them loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unload_after_minutes: Option<u32>,
    /// Links to the site of another service open in that service instead of
    /// the system browser.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub route_links: bool,
    /// Language of the interface; `None` follows the desktop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// Portelo starts (in the tray) when the user logs in.
    #[serde(default, skip_serializing_if = "is_false")]
    pub launch_at_login: bool,
    /// Look for new versions once a day (builds that update themselves).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub check_updates: bool,
    /// Length of the pomodoro's focus time, in minutes.
    #[serde(
        default = "default_focus_minutes",
        skip_serializing_if = "is_default_focus"
    )]
    pub focus_minutes: u32,
    /// Length of the pomodoro's break, in minutes.
    #[serde(
        default = "default_break_minutes",
        skip_serializing_if = "is_default_break"
    )]
    pub break_minutes: u32,
    /// Things to remember, with or without a date.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminders: Vec<Reminder>,
    /// AI providers for the assistant (their keys are stored apart).
    #[serde(default, skip_serializing_if = "AiSettings::is_empty")]
    pub ai: AiSettings,
    /// The local server that lets outside agents use the shared services.
    #[serde(default, skip_serializing_if = "McpSettings::is_default")]
    pub mcp: McpSettings,
}

/// The local MCP server for outside agents.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_mcp_port")]
    pub port: u16,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: default_mcp_port(),
        }
    }
}

impl McpSettings {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

fn default_mcp_port() -> u16 {
    crate::mcp::DEFAULT_PORT
}

fn default_focus_minutes() -> u32 {
    25
}

fn is_default_focus(minutes: &u32) -> bool {
    *minutes == default_focus_minutes()
}

fn default_break_minutes() -> u32 {
    5
}

fn is_default_break(minutes: &u32) -> bool {
    *minutes == default_break_minutes()
}

fn yes() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Follow the desktop.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    fn is_system(&self) -> bool {
        *self == Theme::System
    }
}

/// Accepted range for `unload_after_minutes`.
pub const UNLOAD_MINUTES: std::ops::RangeInclusive<u32> = 5..=24 * 60;

impl Default for AppConfig {
    fn default() -> Self {
        let personal = Workspace {
            id: new_id(),
            name: "Personal".to_string(),
            notification_hours: None,
        };
        Self {
            version: CONFIG_VERSION,
            selected_workspace_id: Some(personal.id.clone()),
            workspaces: vec![personal],
            services: Vec::new(),
            selected_service_by_workspace: HashMap::new(),
            pending_profile_deletions: Vec::new(),
            do_not_disturb: false,
            theme: Theme::System,
            unload_after_minutes: None,
            route_links: true,
            language: None,
            launch_at_login: false,
            check_updates: true,
            focus_minutes: default_focus_minutes(),
            break_minutes: default_break_minutes(),
            reminders: Vec::new(),
            ai: AiSettings::default(),
            mcp: McpSettings::default(),
        }
    }
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

impl AppConfig {
    pub fn workspace(&self, id: &str) -> AppResult<&Workspace> {
        self.workspaces
            .iter()
            .find(|w| w.id == id)
            .ok_or_else(|| AppError::WorkspaceNotFound(id.to_string()))
    }

    pub fn service(&self, id: &str) -> AppResult<&Service> {
        self.services
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| AppError::ServiceNotFound(id.to_string()))
    }

    /// Language in use: the chosen one, or the desktop's.
    pub fn language(&self) -> Language {
        self.language.unwrap_or_else(Language::system)
    }

    pub fn service_mut(&mut self, id: &str) -> AppResult<&mut Service> {
        self.services
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| AppError::ServiceNotFound(id.to_string()))
    }

    /// Reorders the services of one workspace. `ordered_ids` must contain
    /// exactly the ids of that workspace's services.
    /// Moves a service to the end of another workspace; nothing happens if
    /// it is already there.
    pub fn move_service_to_workspace(&mut self, id: &str, workspace_id: &str) -> AppResult<()> {
        self.workspace(workspace_id)?;
        let previous_workspace = self.service(id)?.workspace_id.clone();
        if previous_workspace == workspace_id {
            return Ok(());
        }
        let index = self
            .services
            .iter()
            .position(|s| s.id == id)
            .expect("checked above");
        let mut moved = self.services.remove(index);
        moved.workspace_id = workspace_id.to_string();
        self.services.push(moved);
        if self
            .selected_service_by_workspace
            .get(&previous_workspace)
            .map(String::as_str)
            == Some(id)
        {
            self.selected_service_by_workspace
                .remove(&previous_workspace);
        }
        Ok(())
    }

    /// Puts the workspaces in the given order, which must list each exactly once.
    pub fn reorder_workspaces(&mut self, ordered_ids: &[String]) -> AppResult<()> {
        let mut current: Vec<&str> = self.workspaces.iter().map(|w| w.id.as_str()).collect();
        let mut requested: Vec<&str> = ordered_ids.iter().map(String::as_str).collect();
        current.sort_unstable();
        requested.sort_unstable();
        if current != requested {
            return Err(AppError::InvalidOrder(
                "the list does not match the workspaces".to_string(),
            ));
        }
        self.workspaces.sort_by_key(|w| {
            ordered_ids
                .iter()
                .position(|id| *id == w.id)
                .expect("checked above")
        });
        Ok(())
    }

    pub fn reorder_workspace_services(
        &mut self,
        workspace_id: &str,
        ordered_ids: &[String],
    ) -> AppResult<()> {
        self.workspace(workspace_id)?;
        let mut current: Vec<&str> = self
            .services
            .iter()
            .filter(|s| s.workspace_id == workspace_id)
            .map(|s| s.id.as_str())
            .collect();
        let mut requested: Vec<&str> = ordered_ids.iter().map(String::as_str).collect();
        current.sort_unstable();
        requested.sort_unstable();
        if current != requested {
            return Err(AppError::InvalidOrder(
                "the list does not match the workspace services".to_string(),
            ));
        }

        let mut reordered = ordered_ids.iter().map(|id| {
            self.services
                .iter()
                .find(|s| &s.id == id)
                .cloned()
                .expect("id verified above")
        });
        let services = self
            .services
            .iter()
            .map(|s| {
                if s.workspace_id == workspace_id {
                    reordered.next().expect("same length verified above")
                } else {
                    s.clone()
                }
            })
            .collect();
        self.services = services;
        Ok(())
    }

    /// Removes a workspace. Its services move to `move_to` (keeping their
    /// profiles) or, without a target, are removed too. Returns the ids of
    /// the removed services, whose views and profiles the caller must drop.
    pub fn delete_workspace(&mut self, id: &str, move_to: Option<&str>) -> AppResult<Vec<String>> {
        self.workspace(id)?;
        if self.workspaces.len() == 1 {
            return Err(AppError::LastWorkspace);
        }
        let removed = match move_to {
            Some(target) => {
                if target == id {
                    return Err(AppError::WorkspaceNotFound(target.to_string()));
                }
                self.workspace(target)?;
                // Keep their relative order, after the target's own services.
                let (moved, mut rest): (Vec<Service>, Vec<Service>) =
                    self.services.drain(..).partition(|s| s.workspace_id == id);
                rest.extend(moved.into_iter().map(|mut s| {
                    s.workspace_id = target.to_string();
                    s
                }));
                self.services = rest;
                if self.selected_workspace_id.as_deref() == Some(id) {
                    self.selected_workspace_id = Some(target.to_string());
                }
                Vec::new()
            }
            None => {
                let removed: Vec<String> = self
                    .services
                    .iter()
                    .filter(|s| s.workspace_id == id)
                    .map(|s| s.id.clone())
                    .collect();
                self.services.retain(|s| s.workspace_id != id);
                removed
            }
        };
        self.workspaces.retain(|w| w.id != id);
        self.selected_service_by_workspace.remove(id);
        Ok(removed)
    }

    /// Drops dangling selections (deleted workspaces or services).
    fn repair(&mut self) {
        if self.workspaces.is_empty() {
            let default = AppConfig::default();
            self.workspaces = default.workspaces;
        }
        let workspace_ids: Vec<String> = self.workspaces.iter().map(|w| w.id.clone()).collect();
        self.services
            .retain(|s| workspace_ids.contains(&s.workspace_id));
        if !self
            .selected_workspace_id
            .as_ref()
            .is_some_and(|id| workspace_ids.contains(id))
        {
            self.selected_workspace_id = workspace_ids.first().cloned();
        }
        let services = &self.services;
        self.selected_service_by_workspace.retain(|ws, svc| {
            services
                .iter()
                .any(|s| &s.id == svc && &s.workspace_id == ws)
        });
        // A reminder of a deleted service stays, without its service.
        for reminder in &mut self.reminders {
            if reminder
                .service_id
                .as_ref()
                .is_some_and(|id| !services.iter().any(|s| &s.id == id))
            {
                reminder.service_id = None;
            }
        }
    }
}

/// Owns the configuration file and the profile directories.
pub struct ConfigStore {
    data_dir: PathBuf,
    config: Mutex<AppConfig>,
    /// Message for the UI when the stored file could not be used.
    load_warning: Mutex<Option<String>>,
}

impl ConfigStore {
    pub fn load(data_dir: PathBuf) -> AppResult<Self> {
        fs::create_dir_all(data_dir.join(PROFILES_DIR))
            .map_err(|e| AppError::Storage(format!("cannot create data directory: {e}")))?;
        let path = data_dir.join(CONFIG_FILE);
        let (config, warning) = match fs::read_to_string(&path) {
            Ok(raw) => match parse_config(&raw) {
                Ok(config) => (config, None),
                Err(reason) => {
                    let backup = backup_path(&path);
                    let _ = fs::rename(&path, &backup);
                    log::warn!("unusable config ({reason}); moved to {}", backup.display());
                    (
                        AppConfig::default(),
                        Some(format!("{reason}|{}", backup.display())),
                    )
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (AppConfig::default(), None),
            Err(e) => return Err(AppError::Storage(format!("cannot read config: {e}"))),
        };
        let store = Self {
            data_dir,
            config: Mutex::new(config),
            load_warning: Mutex::new(warning),
        };
        store.retry_pending_deletions()?;
        Ok(store)
    }

    pub fn snapshot(&self) -> AppConfig {
        self.config.lock().expect("config lock poisoned").clone()
    }

    pub fn take_load_warning(&self) -> Option<String> {
        self.load_warning
            .lock()
            .expect("warning lock poisoned")
            .take()
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn profile_dir(&self, service_id: &str) -> PathBuf {
        self.data_dir.join(PROFILES_DIR).join(service_id)
    }

    /// Applies a mutation and persists it. The in-memory config only changes
    /// if the file was written successfully.
    pub fn update<T>(
        &self,
        f: impl FnOnce(&mut AppConfig) -> AppResult<T>,
    ) -> AppResult<(T, AppConfig)> {
        let mut guard = self.config.lock().expect("config lock poisoned");
        let mut next = guard.clone();
        let out = f(&mut next)?;
        next.repair();
        write_atomic(&self.data_dir.join(CONFIG_FILE), &next)?;
        *guard = next.clone();
        Ok((out, next))
    }

    /// Removes the profile directory of a deleted service. If removal fails
    /// (files still in use), it is retried on the next start.
    pub fn delete_profile(&self, service_id: &str) -> AppResult<()> {
        let dir = self.profile_dir(service_id);
        if remove_dir_if_exists(&dir).is_err() {
            self.update(|c| {
                if !c
                    .pending_profile_deletions
                    .iter()
                    .any(|id| id == service_id)
                {
                    c.pending_profile_deletions.push(service_id.to_string());
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    fn retry_pending_deletions(&self) -> AppResult<()> {
        let pending = self.snapshot().pending_profile_deletions;
        if pending.is_empty() {
            return Ok(());
        }
        let remaining: Vec<String> = pending
            .into_iter()
            .filter(|id| remove_dir_if_exists(&self.profile_dir(id)).is_err())
            .collect();
        self.update(|c| {
            c.pending_profile_deletions = remaining;
            Ok(())
        })?;
        Ok(())
    }
}

fn remove_dir_if_exists(dir: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => {
            log::warn!("cannot remove profile {}: {e}", dir.display());
            Err(e)
        }
    }
}

/// Parses a stored config, migrating older versions. Returns a short reason
/// code when the file cannot be used.
fn parse_config(raw: &str) -> Result<AppConfig, String> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|_| "corrupt".to_string())?;
    let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
    if version > u64::from(CONFIG_VERSION) {
        return Err("newer_version".to_string());
    }
    // Future migrations go here, upgrading `value` one version at a time.
    let mut config: AppConfig = serde_json::from_value(value).map_err(|_| "corrupt".to_string())?;
    config.version = CONFIG_VERSION;
    config.repair();
    Ok(config)
}

fn backup_path(path: &Path) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    path.with_file_name(format!("{CONFIG_FILE}.backup-{ts}"))
}

fn write_atomic(path: &Path, config: &AppConfig) -> AppResult<()> {
    let json = serde_json::to_vec_pretty(config)
        .map_err(|e| AppError::Storage(format!("cannot serialize config: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| AppError::Storage(format!("cannot write config: {e}")))?;
    fs::rename(&tmp, path).map_err(|e| AppError::Storage(format!("cannot replace config: {e}")))?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("portelo-test-{name}-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn service(id: &str, ws: &str) -> Service {
        Service {
            id: id.into(),
            name: id.into(),
            url: "https://example.com/".into(),
            workspace_id: ws.into(),
            catalog_id: None,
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
            ai_access: Default::default(),
            ai_instructions: None,
            mcp_shared: false,
        }
    }

    #[test]
    fn creates_default_and_persists_updates() {
        let dir = temp_dir("persist");
        let store = ConfigStore::load(dir.clone()).unwrap();
        let ws = store.snapshot().workspaces[0].id.clone();
        store
            .update(|c| {
                c.services.push(service("a", &ws));
                Ok(())
            })
            .unwrap();
        let reloaded = ConfigStore::load(dir.clone()).unwrap();
        assert_eq!(reloaded.snapshot().services, vec![service("a", &ws)]);
        assert_eq!(reloaded.snapshot().version, CONFIG_VERSION);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backs_up_corrupt_and_newer_configs() {
        for (name, content, reason) in [
            ("corrupt", "{not json", "corrupt"),
            (
                "newer",
                r#"{"version": 99, "workspaces": [], "services": []}"#,
                "newer_version",
            ),
        ] {
            let dir = temp_dir(name);
            fs::write(dir.join(CONFIG_FILE), content).unwrap();
            let store = ConfigStore::load(dir.clone()).unwrap();
            let warning = store.take_load_warning().unwrap();
            assert!(warning.starts_with(reason), "{warning}");
            assert_eq!(store.snapshot().workspaces.len(), 1);
            let backups = fs::read_dir(&dir)
                .unwrap()
                .filter(|e| {
                    e.as_ref()
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .contains(".backup-")
                })
                .count();
            assert_eq!(backups, 1);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn reorders_only_within_workspace() {
        let mut c = AppConfig::default();
        let ws = c.workspaces[0].id.clone();
        c.workspaces.push(Workspace {
            id: "w2".into(),
            name: "Work".into(),
            notification_hours: None,
        });
        c.services = vec![
            service("a", &ws),
            service("x", "w2"),
            service("b", &ws),
            service("c", &ws),
        ];
        c.reorder_workspace_services(&ws, &["c".into(), "a".into(), "b".into()])
            .unwrap();
        let ids: Vec<_> = c.services.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["c", "x", "a", "b"]);
        assert!(c
            .reorder_workspace_services(&ws, &["a".into(), "b".into()])
            .is_err());
        assert!(c
            .reorder_workspace_services(&ws, &["a".into(), "b".into(), "x".into()])
            .is_err());
    }

    #[test]
    fn deletes_workspace_moving_or_removing_services() {
        let mut c = AppConfig::default();
        let ws = c.workspaces[0].id.clone();
        c.workspaces.push(Workspace {
            id: "w2".into(),
            name: "Work".into(),
            notification_hours: None,
        });
        c.services = vec![service("a", "w2"), service("x", &ws), service("b", "w2")];
        c.selected_workspace_id = Some("w2".into());

        let mut moved = c.clone();
        assert!(moved.delete_workspace("w2", Some(&ws)).unwrap().is_empty());
        let ids: Vec<_> = moved
            .services
            .iter()
            .map(|s| (s.id.as_str(), s.workspace_id.as_str()))
            .collect();
        assert_eq!(
            ids,
            [("x", ws.as_str()), ("a", ws.as_str()), ("b", ws.as_str())]
        );
        assert_eq!(moved.selected_workspace_id.as_deref(), Some(ws.as_str()));
        assert_eq!(moved.workspaces.len(), 1);

        let mut removed = c.clone();
        assert_eq!(removed.delete_workspace("w2", None).unwrap(), ["a", "b"]);
        assert_eq!(removed.services.len(), 1);

        assert!(c.clone().delete_workspace("w2", Some("w2")).is_err());
        assert!(c.clone().delete_workspace("w2", Some("nope")).is_err());
        let mut single = AppConfig::default();
        let only = single.workspaces[0].id.clone();
        assert!(matches!(
            single.delete_workspace(&only, None),
            Err(AppError::LastWorkspace)
        ));
    }

    #[test]
    fn loads_services_without_catalog_id() {
        let raw = r#"{"version":1,"workspaces":[{"id":"w","name":"P"}],
            "services":[{"id":"s","name":"S","url":"https://a.b/","workspaceId":"w"}]}"#;
        let config = parse_config(raw).unwrap();
        assert_eq!(config.services[0].catalog_id, None);
        assert!(!config.services[0].muted);
        assert_eq!(config.services[0].media_permission, MediaPermission::Ask);
        assert!(!config.do_not_disturb);
    }

    #[test]
    fn stores_notification_and_media_settings_only_when_set() {
        let mut c = AppConfig::default();
        let ws = c.workspaces[0].id.clone();
        c.services = vec![service("a", &ws), service("b", &ws)];
        let plain = serde_json::to_value(&c).unwrap();
        assert!(plain.get("doNotDisturb").is_none());
        assert!(plain["services"][0].get("muted").is_none());
        assert!(plain["services"][0].get("mediaPermission").is_none());

        c.services[0].muted = true;
        c.services[1].media_permission = MediaPermission::Allow;
        let value = serde_json::to_value(&c).unwrap();
        assert_eq!(value["services"][0]["muted"], true);
        assert_eq!(value["services"][1]["mediaPermission"], "allow");
        assert_eq!(parse_config(&value.to_string()).unwrap(), c);
    }

    #[test]
    fn applies_media_answers_to_one_origin_only() {
        let mut s = service("a", "w");
        s.url = "https://meet.example.com/room".into();
        s.media_permission = MediaPermission::Allow;
        assert_eq!(
            s.media_permission_for("https://meet.example.com"),
            MediaPermission::Allow
        );
        // Another site loaded in the same view, or another port or scheme, is asked.
        for other in [
            "https://evil.example",
            "https://meet.example.com:8443",
            "http://meet.example.com",
        ] {
            assert_eq!(
                s.media_permission_for(other),
                MediaPermission::Ask,
                "{other}"
            );
        }
        s.media_origin = Some("https://calls.example.org".into());
        assert_eq!(
            s.media_permission_for("https://calls.example.org"),
            MediaPermission::Allow
        );
        assert_eq!(
            s.media_permission_for("https://meet.example.com"),
            MediaPermission::Ask
        );
        assert_eq!(
            web_origin("https://A.example.com:443/x?y"),
            Some("https://a.example.com".into())
        );
        assert_eq!(web_origin("data:text/html,hi"), None);
        assert_eq!(web_origin("about:blank"), None);
    }

    #[test]
    fn repair_drops_dangling_references() {
        let mut c = AppConfig::default();
        let ws = c.workspaces[0].id.clone();
        c.services = vec![service("a", &ws), service("orphan", "missing")];
        c.selected_workspace_id = Some("missing".into());
        c.selected_service_by_workspace
            .insert(ws.clone(), "gone".into());
        c.repair();
        assert_eq!(c.services.len(), 1);
        assert_eq!(c.selected_workspace_id.as_deref(), Some(ws.as_str()));
        assert!(c.selected_service_by_workspace.is_empty());
    }

    #[test]
    fn failed_updates_change_nothing() {
        let dir = temp_dir("failed-update");
        let store = ConfigStore::load(dir.clone()).unwrap();
        // The default config is only written by the first update.
        store.update(|_| Ok(())).unwrap();
        let before = store.snapshot();
        let result = store.update(|c| {
            c.workspaces.clear();
            Err::<(), _>(AppError::LastWorkspace)
        });
        assert!(matches!(result, Err(AppError::LastWorkspace)));
        assert_eq!(store.snapshot(), before);
        assert_eq!(ConfigStore::load(dir.clone()).unwrap().snapshot(), before);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn deletes_profiles_and_retries_pending_deletions_on_start() {
        let dir = temp_dir("pending");
        let store = ConfigStore::load(dir.clone()).unwrap();
        fs::create_dir_all(store.profile_dir("gone").join("cookies")).unwrap();
        store.delete_profile("gone").unwrap();
        assert!(!store.profile_dir("gone").exists());
        // Deleting a profile that never existed is fine.
        store.delete_profile("never").unwrap();

        // A deletion that failed last time is retried when loading.
        store
            .update(|c| {
                c.pending_profile_deletions.push("stuck".into());
                Ok(())
            })
            .unwrap();
        fs::create_dir_all(store.profile_dir("stuck")).unwrap();
        let reloaded = ConfigStore::load(dir.clone()).unwrap();
        assert!(!reloaded.profile_dir("stuck").exists());
        assert!(reloaded.snapshot().pending_profile_deletions.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_profiles_keyed_by_id() {
        let dir = temp_dir("profile-path");
        let store = ConfigStore::load(dir.clone()).unwrap();
        assert_eq!(store.profile_dir("abc"), dir.join("profiles").join("abc"));
        assert_eq!(store.data_dir(), dir.as_path());
        assert!(store.take_load_warning().is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn generates_unique_ids() {
        let ids: std::collections::HashSet<String> = (0..100).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 100);
    }
}
