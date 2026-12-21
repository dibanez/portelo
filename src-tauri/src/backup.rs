//! Export of the configuration to a file, and import of such a file into
//! another installation. Sessions (cookies, storage) are never exported: an
//! imported service starts with an empty profile.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};

use crate::{
    ai::AiAccess,
    certificates::TrustedCertificate,
    config::{new_id, web_origin, AppConfig, MediaPermission, Service, Theme, Workspace},
    error::{AppError, AppResult},
    i18n::Language,
    icons::{self, IconFormat, MAX_LOGO_BYTES},
    network::{normalize_proxy, normalize_user_agent},
    validation::{normalize_name, normalize_service_url},
    zoom,
};

/// Marks a file as a Portelo export.
pub const EXPORT_FORMAT: &str = "portelo-config";
pub const EXPORT_VERSION: u32 = 1;
/// Largest file accepted for import (every image at its maximum fits).
pub const MAX_IMPORT_BYTES: usize = 32 * 1024 * 1024;
const MAX_WORKSPACES: usize = 100;
const MAX_SERVICES: usize = 1000;
const MAX_CERTIFICATES: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    pub format: String,
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exported_at: Option<String>,
    pub workspaces: Vec<ExportedWorkspace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<ExportedSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportedWorkspace {
    pub name: String,
    /// Logo as a data URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    #[serde(default)]
    pub services: Vec<ExportedService>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportedService {
    pub name: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub muted: bool,
    #[serde(default)]
    pub media_permission: MediaPermission,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_origin: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_loaded: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub audio_muted: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trusted_certificates: Vec<TrustedCertificate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_css: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_js: Option<String>,
    /// Icon chosen by the user, as a data URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Settings that describe how Portelo looks and behaves. Those tied to one
/// computer (launch at login, update checks) are not exported.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportedSettings {
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub unload_after_minutes: Option<u32>,
    #[serde(default = "yes")]
    pub route_links: bool,
    #[serde(default)]
    pub language: Option<Language>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn yes() -> bool {
    true
}

/// What an import adds, shown before it is applied.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    /// Workspaces created (the others join an existing one of the same name).
    pub workspaces: usize,
    pub services: usize,
    /// Services skipped because the workspace already has them.
    pub skipped: usize,
    /// Options of the added services that weaken a protection. A crafted
    /// file could use them against the user, so each one is listed and they
    /// are only kept when the user asks for it.
    pub sensitive: Vec<SensitiveOption>,
    pub settings: Option<ExportedSettings>,
}

/// One option of an imported service that lowers a protection.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SensitiveOption {
    /// Trusts a certificate the web engine rejects.
    Certificate {
        service: String,
        host: String,
        fingerprint: String,
    },
    /// Uses the microphone and camera without asking, on this origin.
    Media { service: String, origin: String },
    /// Sends its traffic through this proxy.
    Proxy { service: String, proxy: String },
    /// Adds its own CSS or JavaScript to the service's pages, where it can
    /// read and change everything the user does there.
    CustomCode {
        service: String,
        css: bool,
        js: bool,
    },
}

fn sensitive_options(service: &ExportedService) -> Vec<SensitiveOption> {
    let name = || service.name.clone();
    let mut options: Vec<SensitiveOption> = service
        .trusted_certificates
        .iter()
        .map(|c| SensitiveOption::Certificate {
            service: name(),
            host: c.host.clone(),
            fingerprint: c.fingerprint.clone(),
        })
        .collect();
    if service.media_permission == MediaPermission::Allow {
        let origin = service
            .media_origin
            .clone()
            .or_else(|| web_origin(&service.url))
            .unwrap_or_default();
        options.push(SensitiveOption::Media {
            service: name(),
            origin,
        });
    }
    if let Some(proxy) = &service.proxy {
        options.push(SensitiveOption::Proxy {
            service: name(),
            proxy: proxy.clone(),
        });
    }
    if service.custom_css.is_some() || service.custom_js.is_some() {
        options.push(SensitiveOption::CustomCode {
            service: name(),
            css: service.custom_css.is_some(),
            js: service.custom_js.is_some(),
        });
    }
    options
}

/// Images to store once the imported configuration has been saved.
#[derive(Debug, Default)]
pub struct ImportImages {
    pub logos: Vec<(String, Vec<u8>)>,
    pub icons: Vec<(String, Vec<u8>)>,
}

/// Builds the export of a configuration with its user-chosen images.
pub fn export(config: &AppConfig, data_dir: &Path) -> ExportFile {
    let logos = icons::load_logos(data_dir, config.workspaces.iter().map(|w| w.id.as_str()));
    let custom = icons::load_custom(data_dir, config.services.iter().map(|s| s.id.as_str()));
    let workspaces = config
        .workspaces
        .iter()
        .map(|w| ExportedWorkspace {
            name: w.name.clone(),
            logo: logos.get(&w.id).cloned(),
            services: config
                .services
                .iter()
                .filter(|s| s.workspace_id == w.id)
                .map(|s| ExportedService {
                    name: s.name.clone(),
                    url: s.url.clone(),
                    catalog_id: s.catalog_id.clone(),
                    zoom: s.zoom,
                    muted: s.muted,
                    media_permission: s.media_permission,
                    media_origin: s.media_origin.clone(),
                    keep_loaded: s.keep_loaded,
                    audio_muted: s.audio_muted,
                    disabled: s.disabled,
                    trusted_certificates: s.trusted_certificates.clone(),
                    proxy: s.proxy.clone(),
                    user_agent: s.user_agent.clone(),
                    custom_css: s.custom_css.clone(),
                    custom_js: s.custom_js.clone(),
                    icon: custom.get(&s.id).cloned(),
                })
                .collect(),
        })
        .collect();
    ExportFile {
        format: EXPORT_FORMAT.to_string(),
        version: EXPORT_VERSION,
        exported_at: Some(today()),
        workspaces,
        settings: Some(ExportedSettings {
            theme: config.theme,
            unload_after_minutes: config.unload_after_minutes,
            route_links: config.route_links,
            language: config.language,
        }),
    }
}

/// Writes an export into `dir` as `portelo-config-<date>.json`, never
/// replacing an existing file. Returns the path written.
pub fn write_export(dir: &Path, file: &ExportFile) -> AppResult<PathBuf> {
    let json = serde_json::to_string_pretty(file)
        .map_err(|e| AppError::Storage(format!("cannot encode export: {e}")))?;
    fs::create_dir_all(dir)
        .map_err(|e| AppError::Storage(format!("cannot create {}: {e}", dir.display())))?;
    let stem = format!("portelo-config-{}", today());
    for n in 1..1000 {
        let name = if n == 1 {
            format!("{stem}.json")
        } else {
            format!("{stem} ({n}).json")
        };
        let path = dir.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut out) => {
                use std::io::Write;
                out.write_all(json.as_bytes())
                    .map_err(|e| AppError::Storage(format!("cannot write export: {e}")))?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(AppError::Storage(format!("cannot write export: {e}"))),
        }
    }
    Err(AppError::Storage(
        "too many exports with the same name".into(),
    ))
}

/// Reads and validates an export. Every value is checked as if the user had
/// typed it, so a crafted file cannot store what the interface would refuse.
pub fn parse(content: &str) -> AppResult<ExportFile> {
    if content.len() > MAX_IMPORT_BYTES {
        return Err(invalid("the file is too large"));
    }
    let value: serde_json::Value =
        serde_json::from_str(content).map_err(|_| invalid("not JSON"))?;
    if value.get("format").and_then(|f| f.as_str()) != Some(EXPORT_FORMAT) {
        return Err(invalid("not a Portelo export"));
    }
    let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
    if version > u64::from(EXPORT_VERSION) {
        return Err(AppError::ImportNewer);
    }
    let mut file: ExportFile =
        serde_json::from_value(value).map_err(|e| invalid(&format!("unexpected content: {e}")))?;
    if file.workspaces.len() > MAX_WORKSPACES
        || file
            .workspaces
            .iter()
            .map(|w| w.services.len())
            .sum::<usize>()
            > MAX_SERVICES
    {
        return Err(invalid("too many workspaces or services"));
    }
    for workspace in &mut file.workspaces {
        workspace.name = normalize_name(&workspace.name)?;
        if let Some(logo) = &workspace.logo {
            decode_image(logo)?;
        }
        for service in &mut workspace.services {
            check_service(service)?;
        }
    }
    if let Some(settings) = &file.settings {
        if settings
            .unload_after_minutes
            .is_some_and(|m| !crate::config::UNLOAD_MINUTES.contains(&m))
        {
            return Err(invalid("idle time out of range"));
        }
    }
    Ok(file)
}

fn check_service(service: &mut ExportedService) -> AppResult<()> {
    service.name = normalize_name(&service.name)?;
    service.url = normalize_service_url(&service.url)?.to_string();
    service.catalog_id = crate::commands::sanitize_catalog_id(service.catalog_id.take());
    service.zoom = service.zoom.and_then(zoom::stored);
    service.media_origin = match service.media_origin.take() {
        Some(origin) => Some(web_origin(&origin).ok_or_else(|| invalid("bad media origin"))?),
        None => None,
    };
    if service.trusted_certificates.len() > MAX_CERTIFICATES
        || !service
            .trusted_certificates
            .iter()
            .all(|c| valid_host(&c.host) && valid_fingerprint(&c.fingerprint))
    {
        return Err(invalid("bad trusted certificate"));
    }
    service.proxy = match service.proxy.take() {
        Some(proxy) => normalize_proxy(&proxy)?,
        None => None,
    };
    service.user_agent = match service.user_agent.take() {
        Some(agent) => normalize_user_agent(&agent)?,
        None => None,
    };
    service.custom_css = match service.custom_css.take() {
        Some(css) => crate::customize::normalize(&css)?,
        None => None,
    };
    service.custom_js = match service.custom_js.take() {
        Some(js) => crate::customize::normalize(&js)?,
        None => None,
    };
    if let Some(icon) = &service.icon {
        decode_image(icon)?;
    }
    Ok(())
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

/// Upper-case SHA-256 hex pairs joined by `:`, as `certificates::fingerprint`.
fn valid_fingerprint(fingerprint: &str) -> bool {
    let pairs: Vec<&str> = fingerprint.split(':').collect();
    pairs.len() == 32
        && pairs.iter().all(|p| {
            p.len() == 2
                && p.chars()
                    .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c))
        })
}

/// Bytes of an image sent as a `data:` URL, checked like a chosen image.
fn decode_image(data_url: &str) -> AppResult<Vec<u8>> {
    let encoded = data_url
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(";base64,"))
        .map(|(_, data)| data)
        .ok_or_else(|| invalid("bad image"))?;
    if encoded.len() > MAX_LOGO_BYTES.div_ceil(3) * 4 {
        return Err(AppError::LogoTooLarge(MAX_LOGO_BYTES / 1024));
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| AppError::LogoEncoding)?;
    if bytes.len() > MAX_LOGO_BYTES {
        return Err(AppError::LogoTooLarge(MAX_LOGO_BYTES / 1024));
    }
    IconFormat::sniff(&bytes).ok_or(AppError::LogoUnsupported)?;
    Ok(bytes)
}

fn invalid(reason: &str) -> AppError {
    AppError::ImportInvalid(reason.to_string())
}

/// Adds the workspaces and services of a parsed export to `config`. A
/// workspace joins an existing one with the same name; a service that
/// workspace already has (same name and address) is skipped, so importing
/// the same file twice adds nothing. Settings are left to the caller.
///
/// Trusted certificates, microphone and camera allowed without asking, and
/// proxies are only kept with `keep_sensitive`; otherwise those services
/// trust no certificate, ask for the devices and use the system proxy.
pub fn apply(
    config: &mut AppConfig,
    file: &ExportFile,
    keep_sensitive: bool,
) -> (ImportSummary, ImportImages) {
    let mut summary = ImportSummary {
        workspaces: 0,
        services: 0,
        skipped: 0,
        sensitive: Vec::new(),
        settings: file.settings.clone(),
    };
    let mut images = ImportImages::default();
    for imported in &file.workspaces {
        let existing = config
            .workspaces
            .iter()
            .find(|w| w.name.to_lowercase() == imported.name.to_lowercase())
            .map(|w| w.id.clone());
        let workspace_id = match existing {
            Some(id) => id,
            None => {
                let id = new_id();
                config.workspaces.push(Workspace {
                    id: id.clone(),
                    name: imported.name.clone(),
                    notification_hours: None,
                });
                summary.workspaces += 1;
                if let Some(logo) = imported.logo.as_deref().and_then(|l| decode_image(l).ok()) {
                    images.logos.push((id.clone(), logo));
                }
                id
            }
        };
        for service in &imported.services {
            let duplicate = config.services.iter().any(|s| {
                s.workspace_id == workspace_id && s.url == service.url && s.name == service.name
            });
            if duplicate {
                summary.skipped += 1;
                continue;
            }
            let id = new_id();
            summary.sensitive.extend(sensitive_options(service));
            let keep = |allowed: bool| keep_sensitive || !allowed;
            if let Some(icon) = service.icon.as_deref().and_then(|i| decode_image(i).ok()) {
                images.icons.push((id.clone(), icon));
            }
            config.services.push(Service {
                id,
                name: service.name.clone(),
                url: service.url.clone(),
                workspace_id: workspace_id.clone(),
                catalog_id: service.catalog_id.clone(),
                zoom: service.zoom,
                muted: service.muted,
                media_permission: if keep(service.media_permission == MediaPermission::Allow) {
                    service.media_permission
                } else {
                    MediaPermission::Ask
                },
                media_origin: service.media_origin.clone(),
                keep_loaded: service.keep_loaded,
                audio_muted: service.audio_muted,
                disabled: service.disabled,
                trusted_certificates: if keep_sensitive {
                    service.trusted_certificates.clone()
                } else {
                    Vec::new()
                },
                proxy: service.proxy.clone().filter(|_| keep_sensitive),
                user_agent: service.user_agent.clone(),
                notify_during_focus: false,
                custom_css: service.custom_css.clone().filter(|_| keep_sensitive),
                custom_js: service.custom_js.clone().filter(|_| keep_sensitive),
                // The assistant's access is not exported: imports ask.
                ai_access: AiAccess::default(),
                ai_instructions: None,
                mcp_shared: false,
            });
            summary.services += 1;
        }
    }
    (summary, images)
}

/// Stores the images of an applied import. They were validated when the file
/// was parsed, so only a disk error can lose one, and that is only logged.
pub fn store_images(data_dir: &Path, images: ImportImages) {
    for (id, bytes) in images.logos {
        if let Err(e) = icons::save_logo(data_dir, &id, &bytes) {
            log::warn!("cannot store an imported workspace logo: {e:?}");
        }
    }
    for (id, bytes) in images.icons {
        if let Err(e) = icons::save_custom(data_dir, &id, &bytes) {
            log::warn!("cannot store an imported service icon: {e:?}");
        }
    }
}

/// Today's date (UTC) as `YYYY-MM-DD`.
fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Gregorian date of a day counted from 1970-01-01 (Howard Hinnant's
/// `civil_from_days`).
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0";
    const FINGERPRINT: &str = "AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89";

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("portelo-backup-{name}-{}", uuid::Uuid::new_v4()))
    }

    fn png_url() -> String {
        format!("data:image/png;base64,{}", STANDARD.encode(PNG))
    }

    fn sample() -> (AppConfig, PathBuf) {
        let dir = temp_dir("sample");
        let mut config = AppConfig::default();
        let personal = config.workspaces[0].id.clone();
        let work = Workspace {
            id: new_id(),
            name: "Work".into(),
            notification_hours: None,
        };
        config.workspaces.push(work.clone());
        let mut chat = service("Chat", "https://chat.example.com/", &personal);
        chat.media_permission = MediaPermission::Allow;
        chat.proxy = Some("socks5://127.0.0.1:1080".into());
        let mut panel = service("Panel", "https://panel.lan/", &work.id);
        panel.trust_certificate("panel.lan", FINGERPRINT);
        panel.custom_js = Some("document.title = 'Panel';".into());
        panel.zoom = Some(1.25);
        config.services = vec![chat, panel.clone()];
        config.theme = Theme::Dark;
        config.launch_at_login = true;
        icons::save_logo(&dir, &work.id, PNG).unwrap();
        icons::save_custom(&dir, &panel.id, PNG).unwrap();
        (config, dir)
    }

    fn service(name: &str, url: &str, workspace_id: &str) -> Service {
        Service {
            id: new_id(),
            name: name.into(),
            url: url.into(),
            workspace_id: workspace_id.into(),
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
    fn exports_workspaces_services_images_and_settings_but_no_ids() {
        let (config, dir) = sample();
        let file = export(&config, &dir);
        assert_eq!(file.format, EXPORT_FORMAT);
        assert_eq!(file.workspaces.len(), 2);
        let work = &file.workspaces[1];
        assert_eq!(work.name, "Work");
        assert_eq!(work.logo.as_deref(), Some(png_url().as_str()));
        assert_eq!(work.services[0].icon.as_deref(), Some(png_url().as_str()));
        assert_eq!(work.services[0].zoom, Some(1.25));
        assert_eq!(file.settings.as_ref().unwrap().theme, Theme::Dark);
        let json = serde_json::to_string(&file).unwrap();
        for service in &config.services {
            assert!(!json.contains(&service.id));
        }
        assert!(!json.contains("launchAtLogin"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn imports_into_another_installation_with_new_ids() {
        let (source, dir) = sample();
        let file = parse(&serde_json::to_string(&export(&source, &dir)).unwrap()).unwrap();

        let mut target = AppConfig::default();
        let (summary, images) = apply(&mut target, &file, true);
        // "Personal" joins the default workspace; "Work" is new.
        assert_eq!(target.workspaces.len(), 2);
        assert_eq!(summary.workspaces, 1);
        assert_eq!(summary.services, 2);
        assert_eq!(summary.skipped, 0);
        assert_eq!(
            summary.sensitive,
            vec![
                SensitiveOption::Media {
                    service: "Chat".into(),
                    origin: "https://chat.example.com".into()
                },
                SensitiveOption::Proxy {
                    service: "Chat".into(),
                    proxy: "socks5://127.0.0.1:1080".into()
                },
                SensitiveOption::Certificate {
                    service: "Panel".into(),
                    host: "panel.lan".into(),
                    fingerprint: FINGERPRINT.into()
                },
                SensitiveOption::CustomCode {
                    service: "Panel".into(),
                    css: false,
                    js: true
                },
            ]
        );
        assert_eq!(images.logos.len(), 1);
        assert_eq!(images.icons.len(), 1);
        let chat = target.services.iter().find(|s| s.name == "Chat").unwrap();
        assert_eq!(chat.workspace_id, target.workspaces[0].id);
        assert_eq!(chat.proxy.as_deref(), Some("socks5://127.0.0.1:1080"));
        assert!(source.services.iter().all(|s| s.id != chat.id));
        let panel = target
            .services
            .iter()
            .find(|s| s.name == "Panel")
            .unwrap()
            .clone();
        assert!(panel.trusts_certificate("panel.lan", FINGERPRINT));
        assert_eq!(
            panel.custom_js.as_deref(),
            Some("document.title = 'Panel';")
        );

        // Importing the same file again adds nothing.
        let (again, _) = apply(&mut target, &file, true);
        assert_eq!((again.workspaces, again.services, again.skipped), (0, 0, 2));
        assert_eq!(target.services.len(), 2);

        let stored = temp_dir("stored");
        store_images(&stored, images);
        assert!(
            icons::load_custom(&stored, [panel.id.as_str()].into_iter()).contains_key(&panel.id)
        );
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(stored);
    }

    #[test]
    fn leaves_out_weakened_protections_unless_asked() {
        let (source, dir) = sample();
        let file = parse(&serde_json::to_string(&export(&source, &dir)).unwrap()).unwrap();
        let mut target = AppConfig::default();
        let (summary, _) = apply(&mut target, &file, false);
        // They are still listed, so the user knows what was left out.
        assert_eq!(summary.sensitive.len(), 4);
        for service in &target.services {
            assert!(service.trusted_certificates.is_empty());
            assert_eq!(service.media_permission, MediaPermission::Ask);
            assert_eq!(service.proxy, None);
            assert_eq!(service.custom_js, None);
        }
        let _ = fs::remove_dir_all(dir);
    }

    fn file_with(service: serde_json::Value) -> String {
        serde_json::json!({
            "format": EXPORT_FORMAT,
            "version": 1,
            "workspaces": [{ "name": "W", "services": [service] }],
        })
        .to_string()
    }

    #[test]
    fn refuses_what_the_interface_would_refuse() {
        let ok = file_with(serde_json::json!({ "name": "A", "url": "chat.example.com" }));
        let file = parse(&ok).unwrap();
        assert_eq!(
            file.workspaces[0].services[0].url,
            "https://chat.example.com/"
        );

        for bad in [
            serde_json::json!({ "name": "A", "url": "file:///etc/passwd" }),
            serde_json::json!({ "name": "", "url": "https://a.example" }),
            serde_json::json!({ "name": "A", "url": "https://a.example", "proxy": "ftp://p:1" }),
            serde_json::json!({ "name": "A", "url": "https://a.example", "userAgent": "a\nb" }),
            serde_json::json!({ "name": "A", "url": "https://a.example",
                "trustedCertificates": [{ "host": "a.example", "fingerprint": "nope" }] }),
            serde_json::json!({ "name": "A", "url": "https://a.example", "icon": "data:text/html;base64,PGI+" }),
            serde_json::json!({ "name": "A", "url": "https://a.example", "mediaOrigin": "about:blank" }),
            serde_json::json!({ "name": "A", "url": "https://a.example",
                "customCss": "x".repeat(crate::customize::MAX_CUSTOM_BYTES + 1) }),
        ] {
            assert!(parse(&file_with(bad.clone())).is_err(), "accepted {bad}");
        }
        assert!(matches!(parse("{}"), Err(AppError::ImportInvalid(_))));
        assert!(matches!(parse("not json"), Err(AppError::ImportInvalid(_))));
        let newer = serde_json::json!({ "format": EXPORT_FORMAT, "version": 99, "workspaces": [] });
        assert!(matches!(
            parse(&newer.to_string()),
            Err(AppError::ImportNewer)
        ));
    }

    #[test]
    fn exports_never_replace_a_file() {
        let dir = temp_dir("write");
        let file = export(&AppConfig::default(), &dir);
        let first = write_export(&dir, &file).unwrap();
        let second = write_export(&dir, &file).unwrap();
        assert_ne!(first, second);
        assert!(second.to_string_lossy().ends_with(" (2).json"));
        let back = parse(&fs::read_to_string(&second).unwrap()).unwrap();
        assert_eq!(back.workspaces[0].name, "Personal");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn computes_calendar_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_794), (2026, 12, 7));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
