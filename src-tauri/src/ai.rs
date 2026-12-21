//! The AI assistant: its providers, their keys, and what it may do in each
//! service.
//!
//! Providers live in the configuration; their API keys are kept apart, in a
//! file readable by its owner only, and never reach the interface (it only
//! learns which providers have one).

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use url::Url;

use crate::error::{AppError, AppResult};

const KEYS_FILE: &str = "ai-keys.json";
pub const MAX_NAME: usize = 60;
pub const MAX_MODEL: usize = 200;
pub const MAX_KEY: usize = 4096;

/// What the assistant may do in the page of a service.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AiAccess {
    /// The assistant does not see the page.
    Off,
    /// It reads the page, but does nothing in it.
    Read,
    /// It reads the page and acts in it once the user allows each action.
    #[default]
    Ask,
    /// It reads the page and acts in it without asking.
    Auto,
}

/// Longest instructions a service can give the assistant, in characters.
pub const MAX_INSTRUCTIONS_CHARS: usize = 4000;

/// Trims the instructions of a service; empty ones are none.
pub fn normalize_instructions(input: &str) -> AppResult<Option<String>> {
    let text = input.trim();
    if text.chars().count() > MAX_INSTRUCTIONS_CHARS {
        return Err(AppError::AiInstructionsTooLong(MAX_INSTRUCTIONS_CHARS));
    }
    Ok((!text.is_empty()).then(|| text.to_string()))
}

impl AiAccess {
    pub fn is_ask(&self) -> bool {
        *self == AiAccess::Ask
    }

    pub fn can_read(self) -> bool {
        self != AiAccess::Off
    }

    pub fn can_act(self) -> bool {
        matches!(self, AiAccess::Ask | AiAccess::Auto)
    }
}

/// The API a provider speaks.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AiProviderKind {
    OpenAi,
    Anthropic,
    Gemini,
    Ollama,
    /// Any server with the OpenAI chat completions API (LM Studio,
    /// llama.cpp, vLLM, OpenRouter…).
    Compatible,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiProvider {
    pub id: String,
    pub name: String,
    pub kind: AiProviderKind,
    /// API root, without the endpoint (`https://api.openai.com/v1`).
    pub base_url: String,
    pub model: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    #[serde(default)]
    pub providers: Vec<AiProvider>,
    /// Provider the assistant uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_provider: Option<String>,
}

impl AiSettings {
    pub fn is_empty(&self) -> bool {
        self.providers.is_empty() && self.selected_provider.is_none()
    }

    pub fn provider(&self, id: &str) -> AppResult<&AiProvider> {
        self.providers
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| AppError::AiProviderNotFound(id.to_string()))
    }

    /// The provider the assistant uses: the selected one, or else the first.
    pub fn current(&self) -> AppResult<&AiProvider> {
        match &self.selected_provider {
            Some(id) => self.provider(id),
            None => self.providers.first().ok_or(AppError::AiNoProvider),
        }
    }
}

/// Provider fields as sent by the provider form.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderInput {
    pub name: String,
    pub kind: AiProviderKind,
    pub base_url: String,
    pub model: String,
}

impl AiProviderInput {
    /// Checks and tidies the fields.
    pub fn validated(&self) -> AppResult<AiProviderInput> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err(AppError::AiProviderInvalid("name".into()));
        }
        let model = self.model.trim();
        if model.chars().count() > MAX_MODEL || model.chars().any(char::is_control) {
            return Err(AppError::AiProviderInvalid("model".into()));
        }
        Ok(AiProviderInput {
            name: name.to_string(),
            kind: self.kind,
            base_url: normalize_base_url(&self.base_url)?,
            model: model.to_string(),
        })
    }
}

/// An http(s) address without credentials, query or trailing slash.
pub fn normalize_base_url(input: &str) -> AppResult<String> {
    let invalid = || AppError::AiProviderInvalid("address".into());
    let url = Url::parse(input.trim()).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none_or(str::is_empty)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid());
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// API keys of the providers, by provider id.
pub struct AiKeys {
    file: PathBuf,
    keys: Mutex<HashMap<String, String>>,
}

impl AiKeys {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join(KEYS_FILE);
        let keys = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            file,
            keys: Mutex::new(keys),
        }
    }

    pub fn get(&self, provider_id: &str) -> Option<String> {
        self.keys.lock().unwrap().get(provider_id).cloned()
    }

    /// Providers that have a key.
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.keys.lock().unwrap().keys().cloned().collect();
        ids.sort();
        ids
    }

    /// Stores the key of a provider; an empty key removes it.
    pub fn set(&self, provider_id: &str, key: &str) -> AppResult<()> {
        let key = key.trim();
        if key.len() > MAX_KEY || key.chars().any(|c| c.is_control() || c == ' ') {
            return Err(AppError::AiProviderInvalid("key".into()));
        }
        let mut keys = self.keys.lock().unwrap();
        if key.is_empty() {
            keys.remove(provider_id);
        } else {
            keys.insert(provider_id.to_string(), key.to_string());
        }
        self.save(&keys)
    }

    /// Drops the keys of providers that no longer exist.
    pub fn retain(&self, provider_ids: &HashSet<&str>) -> AppResult<()> {
        let mut keys = self.keys.lock().unwrap();
        let before = keys.len();
        keys.retain(|id, _| provider_ids.contains(id.as_str()));
        if keys.len() == before {
            return Ok(());
        }
        self.save(&keys)
    }

    fn save(&self, keys: &HashMap<String, String>) -> AppResult<()> {
        if keys.is_empty() {
            return match fs::remove_file(&self.file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(AppError::Storage(
                    format!("cannot remove {}: {e}", self.file.display()),
                )),
                _ => Ok(()),
            };
        }
        let text = serde_json::to_string(keys)
            .map_err(|e| AppError::Storage(format!("cannot encode the AI keys: {e}")))?;
        crate::lock::write_private(&self.file, &text)
    }
}

/// Chat requests in progress, which the user can stop.
#[derive(Default)]
pub struct AiRequests {
    running: Mutex<HashMap<String, Arc<Notify>>>,
}

impl AiRequests {
    pub fn start(&self, request_id: &str) -> Arc<Notify> {
        let notify = Arc::new(Notify::new());
        self.running
            .lock()
            .unwrap()
            .insert(request_id.to_string(), notify.clone());
        notify
    }

    pub fn finish(&self, request_id: &str) {
        self.running.lock().unwrap().remove(request_id);
    }

    pub fn cancel(&self, request_id: &str) {
        if let Some(notify) = self.running.lock().unwrap().get(request_id) {
            notify.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_levels() {
        assert!(!AiAccess::Off.can_read());
        assert!(AiAccess::Read.can_read() && !AiAccess::Read.can_act());
        assert!(AiAccess::Ask.can_act() && AiAccess::Auto.can_act());
        assert_eq!(AiAccess::default(), AiAccess::Ask);
    }

    #[test]
    fn base_urls_are_tidied_and_checked() {
        assert_eq!(
            normalize_base_url(" https://api.openai.com/v1/ ").unwrap(),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            normalize_base_url("http://localhost:11434/v1").unwrap(),
            "http://localhost:11434/v1"
        );
        assert_eq!(
            normalize_base_url("https://api.anthropic.com").unwrap(),
            "https://api.anthropic.com"
        );
        for bad in [
            "",
            "ftp://example.com",
            "https://user:pw@example.com",
            "https://example.com/v1?key=1",
            "file:///etc/passwd",
        ] {
            assert!(normalize_base_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn provider_input_is_validated() {
        let input = AiProviderInput {
            name: "  Local  ".into(),
            kind: AiProviderKind::Ollama,
            base_url: "http://localhost:11434/v1/".into(),
            model: " llama3.2 ".into(),
        };
        let valid = input.validated().unwrap();
        assert_eq!(valid.name, "Local");
        assert_eq!(valid.model, "llama3.2");
        assert_eq!(valid.base_url, "http://localhost:11434/v1");
        let nameless = AiProviderInput {
            name: " ".into(),
            ..input
        };
        assert!(nameless.validated().is_err());
    }

    #[test]
    fn the_current_provider_falls_back_to_the_first() {
        let provider = |id: &str| AiProvider {
            id: id.into(),
            name: id.into(),
            kind: AiProviderKind::OpenAi,
            base_url: "https://api.openai.com/v1".into(),
            model: "m".into(),
        };
        let mut settings = AiSettings::default();
        assert_eq!(settings.current().unwrap_err().code(), "ai_no_provider");
        settings.providers = vec![provider("a"), provider("b")];
        assert_eq!(settings.current().unwrap().id, "a");
        settings.selected_provider = Some("b".into());
        assert_eq!(settings.current().unwrap().id, "b");
    }

    #[test]
    fn keys_are_stored_privately_and_dropped() {
        let dir = std::env::temp_dir().join(format!("portelo-ai-keys-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let keys = AiKeys::load(&dir);
        keys.set("a", " sk-test ").unwrap();
        keys.set("b", "other").unwrap();
        assert!(keys.set("c", "has space").is_err());
        let reloaded = AiKeys::load(&dir);
        assert_eq!(reloaded.get("a").as_deref(), Some("sk-test"));
        assert_eq!(reloaded.ids(), vec!["a", "b"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join(KEYS_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        reloaded.retain(&HashSet::from(["b"])).unwrap();
        assert_eq!(AiKeys::load(&dir).ids(), vec!["b"]);
        reloaded.set("b", "").unwrap();
        assert!(!dir.join(KEYS_FILE).exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
