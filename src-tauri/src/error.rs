use serde::{ser::SerializeStruct, Serialize, Serializer};

/// Errors returned to the Portelo UI. Each variant maps to a stable `code`
/// that the frontend translates into a user-facing message.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("the URL is empty")]
    UrlEmpty,
    #[error("the URL is longer than {0} characters")]
    UrlTooLong(usize),
    #[error("the URL could not be parsed: {0}")]
    UrlInvalid(String),
    #[error("unsupported URL scheme: {0}")]
    UrlScheme(String),
    #[error("the URL has no host")]
    UrlNoHost,
    #[error("the URL must not embed credentials")]
    UrlCredentials,
    #[error("port {0} is blocked by web engines")]
    UrlBlockedPort(u16),
    #[error("the name is empty")]
    NameEmpty,
    #[error("the name is longer than {0} characters")]
    NameTooLong(usize),
    #[error("workspace not found: {0}")]
    WorkspaceNotFound(String),
    #[error("cannot delete the last workspace")]
    LastWorkspace,
    #[error("service is disabled: {0}")]
    ServiceDisabled(String),
    #[error("service not found: {0}")]
    ServiceNotFound(String),
    #[error("invalid service order: {0}")]
    InvalidOrder(String),
    #[error("command not allowed from webview '{0}'")]
    ForbiddenCaller(String),
    #[error("webview error: {0}")]
    Webview(String),
    #[error("could not open the external browser: {0}")]
    OpenExternal(String),
    #[error("the logo is larger than {0} KB")]
    LogoTooLarge(usize),
    #[error("the logo is not a PNG, JPEG, GIF, WebP, SVG or ICO image")]
    LogoUnsupported,
    #[error("the logo data is not valid base64")]
    LogoEncoding,
    #[error("download not found: {0}")]
    DownloadNotFound(u64),
    #[error("the downloaded file is no longer available: {0}")]
    DownloadMissing(String),
    #[error("this file type is not opened directly; open it from its folder")]
    DownloadUnsafe,
    #[error("the idle time must be between {0} and {1} minutes")]
    InvalidIdleTime(u32, u32),
    #[error("permission request not found: {0}")]
    PermissionRequestNotFound(u64),
    #[error("invalid proxy address: {0}")]
    ProxyInvalid(String),
    #[error("the user agent must be printable ASCII of at most 512 characters")]
    UserAgentInvalid,
    #[error("no rejected certificate with that fingerprint is waiting for an answer")]
    CertificateNotPending,
    #[error("cannot change the launch at login: {0}")]
    Autostart(String),
    #[error("this installation is updated by its package manager")]
    UpdatesUnsupported,
    #[error("update failed: {0}")]
    Update(String),
    #[error("not a valid Portelo export: {0}")]
    ImportInvalid(String),
    #[error("the export comes from a newer version of Portelo")]
    ImportNewer,
    #[error("the notification hours need at least one day and valid times")]
    InvalidHours,
    #[error("the focus time must be between {0} and {1} minutes")]
    InvalidFocusTime(u32, u32),
    #[error("the break must be between {0} and {1} minutes")]
    InvalidBreakTime(u32, u32),
    #[error("reminder not found: {0}")]
    ReminderNotFound(String),
    #[error("the reminder text is empty")]
    ReminderTextEmpty,
    #[error("the reminder text is longer than {0} characters")]
    ReminderTextTooLong(usize),
    #[error("a repeating reminder needs a date")]
    ReminderRepeatWithoutDate,
    #[error("a reminder can be snoozed for up to a week")]
    InvalidSnooze,
    #[error("the service is not loaded: {0}")]
    ServiceNotLoaded(String),
    #[error("custom CSS or JavaScript is longer than {0} KB")]
    CustomCodeTooLong(usize),
    #[error("the password must have between {0} and {1} characters")]
    LockPasswordLength(usize, usize),
    #[error("wrong password")]
    LockWrongPassword,
    #[error("no password is set")]
    LockNotSet,
    #[error("Portelo is locked")]
    Locked,
    #[error("AI provider not found: {0}")]
    AiProviderNotFound(String),
    #[error("no AI provider is set up")]
    AiNoProvider,
    #[error("invalid AI provider {0}")]
    AiProviderInvalid(String),
    #[error("the AI provider cannot be reached: {0}")]
    AiConnection(String),
    #[error("the AI provider answered with an error: {0}")]
    AiProvider(String),
    #[error("the request to the AI provider was stopped")]
    AiCancelled,
    #[error("the assistant may not do that in this service")]
    AiAccessDenied,
    #[error("the assistant's instructions are longer than {0} characters")]
    AiInstructionsTooLong(usize),
    #[error("the page tool failed: {0}")]
    AiPage(String),
    #[error("the port must be between {0} and {1}")]
    McpPortInvalid(u16, u16),
    #[error("the agent server cannot start: {0}")]
    McpStart(String),
    #[error("agent request not found: {0}")]
    McpApprovalNotFound(u64),
    #[error("configuration storage error: {0}")]
    Storage(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::UrlEmpty => "url_empty",
            AppError::UrlTooLong(_) => "url_too_long",
            AppError::UrlInvalid(_) => "url_invalid",
            AppError::UrlScheme(_) => "url_scheme",
            AppError::UrlNoHost => "url_no_host",
            AppError::UrlCredentials => "url_credentials",
            AppError::UrlBlockedPort(_) => "url_blocked_port",
            AppError::NameEmpty => "name_empty",
            AppError::NameTooLong(_) => "name_too_long",
            AppError::WorkspaceNotFound(_) => "workspace_not_found",
            AppError::LastWorkspace => "last_workspace",
            AppError::ServiceNotFound(_) => "service_not_found",
            AppError::ServiceDisabled(_) => "service_disabled",
            AppError::InvalidOrder(_) => "invalid_order",
            AppError::ForbiddenCaller(_) => "forbidden_caller",
            AppError::Webview(_) => "webview_error",
            AppError::OpenExternal(_) => "open_external_failed",
            AppError::LogoTooLarge(_) => "logo_too_large",
            AppError::LogoUnsupported => "logo_unsupported",
            AppError::LogoEncoding => "logo_encoding",
            AppError::DownloadNotFound(_) => "download_not_found",
            AppError::DownloadMissing(_) => "download_missing",
            AppError::DownloadUnsafe => "download_unsafe",
            AppError::InvalidIdleTime(..) => "invalid_idle_time",
            AppError::PermissionRequestNotFound(_) => "permission_request_not_found",
            AppError::ProxyInvalid(_) => "proxy_invalid",
            AppError::UserAgentInvalid => "user_agent_invalid",
            AppError::CertificateNotPending => "certificate_not_pending",
            AppError::Autostart(_) => "autostart_failed",
            AppError::UpdatesUnsupported => "updates_unsupported",
            AppError::Update(_) => "update_failed",
            AppError::ImportInvalid(_) => "import_invalid",
            AppError::ImportNewer => "import_newer",
            AppError::InvalidHours => "invalid_hours",
            AppError::InvalidFocusTime(..) => "invalid_focus_time",
            AppError::InvalidBreakTime(..) => "invalid_break_time",
            AppError::ReminderNotFound(_) => "reminder_not_found",
            AppError::ReminderTextEmpty => "reminder_text_empty",
            AppError::ReminderTextTooLong(_) => "reminder_text_too_long",
            AppError::ReminderRepeatWithoutDate => "reminder_repeat_without_date",
            AppError::InvalidSnooze => "invalid_snooze",
            AppError::ServiceNotLoaded(_) => "service_not_loaded",
            AppError::CustomCodeTooLong(_) => "custom_code_too_long",
            AppError::LockPasswordLength(..) => "lock_password_length",
            AppError::LockWrongPassword => "lock_wrong_password",
            AppError::LockNotSet => "lock_not_set",
            AppError::Locked => "locked",
            AppError::AiProviderNotFound(_) => "ai_provider_not_found",
            AppError::AiNoProvider => "ai_no_provider",
            AppError::AiProviderInvalid(_) => "ai_provider_invalid",
            AppError::AiConnection(_) => "ai_connection",
            AppError::AiProvider(_) => "ai_provider_error",
            AppError::AiCancelled => "ai_cancelled",
            AppError::AiAccessDenied => "ai_access_denied",
            AppError::AiInstructionsTooLong(_) => "ai_instructions_too_long",
            AppError::AiPage(_) => "ai_page_error",
            AppError::McpPortInvalid(..) => "mcp_port_invalid",
            AppError::McpStart(_) => "mcp_start_failed",
            AppError::McpApprovalNotFound(_) => "mcp_approval_not_found",
            AppError::Storage(_) => "storage_error",
        }
    }
}

impl From<tauri::Error> for AppError {
    fn from(err: tauri::Error) -> Self {
        AppError::Webview(err.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("code", self.code())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<AppError> {
        vec![
            AppError::UrlEmpty,
            AppError::UrlTooLong(1),
            AppError::UrlInvalid(String::new()),
            AppError::UrlScheme(String::new()),
            AppError::UrlNoHost,
            AppError::UrlCredentials,
            AppError::UrlBlockedPort(22),
            AppError::NameEmpty,
            AppError::NameTooLong(1),
            AppError::WorkspaceNotFound(String::new()),
            AppError::LastWorkspace,
            AppError::ServiceNotFound(String::new()),
            AppError::ServiceDisabled(String::new()),
            AppError::InvalidOrder(String::new()),
            AppError::ForbiddenCaller(String::new()),
            AppError::Webview(String::new()),
            AppError::OpenExternal(String::new()),
            AppError::LogoTooLarge(512),
            AppError::LogoUnsupported,
            AppError::LogoEncoding,
            AppError::DownloadNotFound(1),
            AppError::DownloadMissing(String::new()),
            AppError::DownloadUnsafe,
            AppError::InvalidIdleTime(5, 1440),
            AppError::PermissionRequestNotFound(1),
            AppError::ProxyInvalid(String::new()),
            AppError::UserAgentInvalid,
            AppError::CertificateNotPending,
            AppError::Autostart(String::new()),
            AppError::UpdatesUnsupported,
            AppError::Update(String::new()),
            AppError::ImportInvalid(String::new()),
            AppError::ImportNewer,
            AppError::InvalidHours,
            AppError::InvalidFocusTime(5, 180),
            AppError::InvalidBreakTime(1, 60),
            AppError::ReminderNotFound(String::new()),
            AppError::ReminderTextEmpty,
            AppError::ReminderTextTooLong(200),
            AppError::ReminderRepeatWithoutDate,
            AppError::InvalidSnooze,
            AppError::ServiceNotLoaded(String::new()),
            AppError::CustomCodeTooLong(64),
            AppError::LockPasswordLength(4, 128),
            AppError::LockWrongPassword,
            AppError::LockNotSet,
            AppError::Locked,
            AppError::AiProviderNotFound(String::new()),
            AppError::AiNoProvider,
            AppError::AiProviderInvalid(String::new()),
            AppError::AiConnection(String::new()),
            AppError::AiProvider(String::new()),
            AppError::AiCancelled,
            AppError::AiAccessDenied,
            AppError::AiInstructionsTooLong(4000),
            AppError::AiPage(String::new()),
            AppError::McpPortInvalid(1024, 65535),
            AppError::McpStart(String::new()),
            AppError::McpApprovalNotFound(1),
            AppError::Storage(String::new()),
        ]
    }

    #[test]
    fn codes_are_unique_and_stable() {
        let codes: Vec<&str> = all().iter().map(AppError::code).collect();
        let unique: std::collections::HashSet<_> = codes.iter().collect();
        assert_eq!(unique.len(), codes.len());
        assert!(codes
            .iter()
            .all(|c| c.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_')));
    }

    #[test]
    fn serializes_code_and_message() {
        let value = serde_json::to_value(AppError::UrlBlockedPort(22)).unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "code": "url_blocked_port", "message": "port 22 is blocked by web engines" })
        );
    }
}
