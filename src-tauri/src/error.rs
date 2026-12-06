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
            AppError::InvalidOrder(_) => "invalid_order",
            AppError::ForbiddenCaller(_) => "forbidden_caller",
            AppError::Webview(_) => "webview_error",
            AppError::OpenExternal(_) => "open_external_failed",
            AppError::LogoTooLarge(_) => "logo_too_large",
            AppError::LogoUnsupported => "logo_unsupported",
            AppError::LogoEncoding => "logo_encoding",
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
