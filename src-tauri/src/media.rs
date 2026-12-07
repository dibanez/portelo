//! Microphone and camera requests of the services.
//!
//! A request is answered from the service's stored permission when there is
//! one. Otherwise it waits while Portelo asks the user (a prompt in the UI,
//! outside the page, so a page cannot fake or hide it), and the answer can
//! be remembered for the service.

use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, Manager, Runtime};

use crate::{
    config::MediaPermission,
    error::{AppError, AppResult},
    views::MAIN_WEBVIEW,
};

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const PERMISSION_EVENT: &str = "permission-request";
pub const PERMISSION_DONE_EVENT: &str = "permission-request-done";

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum MediaKind {
    Microphone,
    Camera,
    MicrophoneAndCamera,
}

/// What a request asks for; `None` for anything else (screen capture...),
/// which is always denied.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn media_kind(audio: bool, video: bool) -> Option<MediaKind> {
    match (audio, video) {
        (true, true) => Some(MediaKind::MicrophoneAndCamera),
        (true, false) => Some(MediaKind::Microphone),
        (false, true) => Some(MediaKind::Camera),
        (false, false) => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum Decision {
    Allow,
    Deny,
    Ask,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn decide(permission: MediaPermission, kind: Option<MediaKind>) -> Decision {
    match (kind, permission) {
        (None, _) | (_, MediaPermission::Deny) => Decision::Deny,
        (Some(_), MediaPermission::Allow) => Decision::Allow,
        (Some(_), MediaPermission::Ask) => Decision::Ask,
    }
}

/// A request waiting for the user, as the UI shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PermissionPrompt {
    pub id: u64,
    pub service_id: String,
    pub kind: MediaKind,
    /// Origin (`https://host[:port]`) of the page that asks, shown next to
    /// the service name; a remembered answer applies to this origin only.
    pub origin: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DonePayload {
    id: u64,
}

/// Open prompts. The engine's request objects live on the main thread (see
/// `pending`); this list is what the commands and the UI see.
#[derive(Default)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub struct MediaRequests {
    next_id: AtomicU64,
    prompts: Mutex<Vec<PermissionPrompt>>,
}

impl MediaRequests {
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn open(&self, service_id: &str, kind: MediaKind, origin: &str) -> PermissionPrompt {
        let prompt = PermissionPrompt {
            id: self.next_id.fetch_add(1, Ordering::Relaxed) + 1,
            service_id: service_id.to_string(),
            kind,
            origin: origin.to_string(),
        };
        self.lock().push(prompt.clone());
        prompt
    }

    pub fn list(&self) -> Vec<PermissionPrompt> {
        self.lock().clone()
    }

    pub fn take(&self, id: u64) -> AppResult<PermissionPrompt> {
        let mut prompts = self.lock();
        let index = prompts
            .iter()
            .position(|p| p.id == id)
            .ok_or(AppError::PermissionRequestNotFound(id))?;
        Ok(prompts.remove(index))
    }

    /// Removes and returns every open prompt of a service.
    pub fn take_for_service(&self, service_id: &str) -> Vec<PermissionPrompt> {
        self.take_where(|p| p.service_id == service_id)
    }

    /// Removes and returns the open prompts of a service for one origin.
    pub fn take_for_origin(&self, service_id: &str, origin: &str) -> Vec<PermissionPrompt> {
        self.take_where(|p| p.service_id == service_id && p.origin == origin)
    }

    fn take_where(&self, matches: impl Fn(&PermissionPrompt) -> bool) -> Vec<PermissionPrompt> {
        let mut prompts = self.lock();
        let (taken, kept) = prompts.drain(..).partition(|p| matches(p));
        *prompts = kept;
        taken
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<PermissionPrompt>> {
        self.prompts.lock().expect("media requests lock")
    }
}

/// Answers the given prompts and tells the UI they are closed.
pub fn resolve<R: Runtime>(app: &AppHandle<R>, prompts: Vec<PermissionPrompt>, allow: bool) {
    if prompts.is_empty() {
        return;
    }
    let ids: Vec<u64> = prompts.iter().map(|p| p.id).collect();
    for prompt in &prompts {
        log::info!(
            "{} {:?} for service {}",
            if allow { "allowed" } else { "denied" },
            prompt.kind,
            prompt.service_id
        );
        let _ = app.emit_to(
            EventTarget::webview(MAIN_WEBVIEW),
            PERMISSION_DONE_EVENT,
            DonePayload { id: prompt.id },
        );
    }
    let _ = app.run_on_main_thread(move || pending::answer(&ids, allow));
}

/// Denies the open prompts of a service whose view goes away.
pub fn cancel_service<R: Runtime>(app: &AppHandle<R>, service_id: &str) {
    let prompts = app.state::<MediaRequests>().take_for_service(service_id);
    resolve(app, prompts, false);
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn emit_prompt<R: Runtime>(app: &AppHandle<R>, prompt: &PermissionPrompt) {
    if let Err(e) = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), PERMISSION_EVENT, prompt) {
        log::warn!("cannot emit permission request: {e}");
    }
}

/// The engine's request objects, which can only be used on the main thread.
#[cfg(target_os = "linux")]
pub mod pending {
    use std::{cell::RefCell, collections::HashMap};

    use webkit2gtk::{PermissionRequest, PermissionRequestExt};

    thread_local! {
        static REQUESTS: RefCell<HashMap<u64, PermissionRequest>> = RefCell::new(HashMap::new());
    }

    pub fn hold(id: u64, request: PermissionRequest) {
        REQUESTS.with(|r| r.borrow_mut().insert(id, request));
    }

    pub fn answer(ids: &[u64], allow: bool) {
        REQUESTS.with(|r| {
            let mut requests = r.borrow_mut();
            for id in ids {
                if let Some(request) = requests.remove(id) {
                    if allow {
                        request.allow();
                    } else {
                        request.deny();
                    }
                }
            }
        });
    }
}

#[cfg(not(target_os = "linux"))]
pub mod pending {
    pub fn answer(_ids: &[u64], _allow: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn classifies_requests() {
        assert_eq!(media_kind(true, false), Some(MediaKind::Microphone));
        assert_eq!(media_kind(false, true), Some(MediaKind::Camera));
        assert_eq!(media_kind(true, true), Some(MediaKind::MicrophoneAndCamera));
        assert_eq!(media_kind(false, false), None);
    }

    #[test]
    fn follows_the_stored_permission() {
        let mic = Some(MediaKind::Microphone);
        assert_eq!(decide(MediaPermission::Ask, mic), Decision::Ask);
        assert_eq!(decide(MediaPermission::Allow, mic), Decision::Allow);
        assert_eq!(decide(MediaPermission::Deny, mic), Decision::Deny);
        // Requests that are not for the microphone or camera are never allowed.
        assert_eq!(decide(MediaPermission::Allow, None), Decision::Deny);
        assert_eq!(decide(MediaPermission::Ask, None), Decision::Deny);
    }

    #[test]
    fn keeps_open_prompts_until_answered() {
        let requests = MediaRequests::default();
        let a = requests.open("s1", MediaKind::Camera, "meet.example");
        let b = requests.open("s2", MediaKind::Microphone, "chat.example");
        let c = requests.open("s1", MediaKind::Microphone, "meet.example");
        assert_eq!((a.id, b.id, c.id), (1, 2, 3));
        assert_eq!(requests.list().len(), 3);

        assert_eq!(requests.take(b.id).unwrap(), b);
        assert!(matches!(
            requests.take(b.id),
            Err(AppError::PermissionRequestNotFound(2))
        ));
        let d = requests.open("s1", MediaKind::Camera, "other.example");
        assert_eq!(requests.take_for_origin("s1", "meet.example"), vec![a, c]);
        assert_eq!(requests.take_for_service("s1"), vec![d]);
        assert!(requests.list().is_empty());
    }

    #[test]
    fn serializes_prompts_for_the_ui() {
        let requests = MediaRequests::default();
        let prompt = requests.open("s1", MediaKind::MicrophoneAndCamera, "meet.example");
        assert_eq!(
            serde_json::to_value(prompt).unwrap(),
            json!({ "id": 1, "serviceId": "s1", "kind": "microphoneAndCamera", "origin": "meet.example" })
        );
    }
}
