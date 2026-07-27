use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Internal application errors (never sent directly to frontend)
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Provider error: {0}")]
    Provider(#[from] ProviderError),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Secret service error: {0}")]
    Secret(String),

    #[error("Capture error: {0}")]
    Capture(String),

    #[error("OCR error: {0}")]
    Ocr(String),

    #[error("Clipboard error: {0}")]
    Clipboard(String),

    #[error("Encryption error: {0}")]
    Encryption(String),

    #[error("Platform error: {0}")]
    Platform(String),

    #[error("Configuration error: {0}")]
    Configuration(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("URL error: {0}")]
    Url(String),

    #[error("Cancelled")]
    Cancelled,

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

/// Provider-specific errors
#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("Invalid API key")]
    InvalidApiKey,

    #[error("Rate limited: {message}")]
    RateLimited { message: String, retry_after_secs: Option<u64> },

    #[error("Model not available: {model}")]
    ModelNotAvailable { model: String },

    #[error("Provider unavailable: {message}")]
    ProviderUnavailable { message: String },

    #[error("Invalid request: {message}")]
    InvalidRequest { message: String },

    #[error("Unsupported capability: {capability}")]
    UnsupportedCapability { capability: String },

    #[error("Authentication failed: {message}")]
    AuthenticationFailed { message: String },

    #[error("Network error: {message}")]
    Network { message: String },

    #[error("Streaming error: {message}")]
    Streaming { message: String },

    #[error("Cancelled")]
    Cancelled,

    #[error("Unknown provider error: {message}")]
    Unknown { message: String, code: Option<String> },
}

/// Public error sent to frontend (no internal details)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicError {
    pub code: String,
    pub title: String,
    pub message: String,
    pub retryable: bool,
    pub suggested_action: Option<String>,
}

impl PublicError {
    pub fn new(
        code: impl Into<String>,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            title: title.into(),
            message: message.into(),
            retryable: false,
            suggested_action: None,
        }
    }

    pub fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }

    pub fn with_action(mut self, action: impl Into<String>) -> Self {
        self.suggested_action = Some(action.into());
        self
    }
}

impl From<AppError> for PublicError {
    fn from(err: AppError) -> Self {
        match err {
            AppError::Provider(e) => e.into(),
            AppError::Database(_) => PublicError::new(
                "DATABASE_ERROR",
                "Storage Error",
                "A local database error occurred. Please try again.",
            )
            .retryable(),
            AppError::Secret(_) => PublicError::new(
                "SECRET_SERVICE_ERROR",
                "Secure Storage Error",
                "Could not access the secure credential store.",
            ),
            AppError::Capture(_) => PublicError::new(
                "CAPTURE_ERROR",
                "Capture Failed",
                "Screen capture failed. Check screen recording permissions.",
            )
            .with_action("Open System Settings → Privacy → Screen Recording"),
            AppError::Ocr(_) => PublicError::new(
                "OCR_ERROR",
                "Text Recognition Failed",
                "Could not extract text from the image.",
            )
            .retryable(),
            AppError::Clipboard(_) => PublicError::new(
                "CLIPBOARD_ERROR",
                "Clipboard Error",
                "Could not access clipboard.",
            ),
            AppError::Encryption(_) => PublicError::new(
                "ENCRYPTION_ERROR",
                "Encryption Error",
                "A data encryption error occurred.",
            ),
            AppError::Platform(_) => PublicError::new(
                "PLATFORM_ERROR",
                "Platform Error",
                "A platform integration error occurred.",
            ),
            AppError::Configuration(msg) => PublicError::new(
                "CONFIGURATION_ERROR",
                "Configuration Error",
                msg,
            ),
            AppError::PermissionDenied(msg) => PublicError::new(
                "PERMISSION_DENIED",
                "Permission Denied",
                msg,
            )
            .with_action("Open Settings to grant the required permission"),
            AppError::Cancelled => PublicError::new(
                "REQUEST_CANCELLED",
                "Cancelled",
                "The request was cancelled.",
            ),
            AppError::NotFound(item) => PublicError::new(
                "NOT_FOUND",
                "Not Found",
                format!("{item} was not found."),
            ),
            AppError::Url(_) => PublicError::new(
                "INVALID_URL",
                "Invalid URL",
                "The provided URL is not valid or is not allowed.",
            ),
            AppError::Io(_) | AppError::Json(_) | AppError::Internal(_) => PublicError::new(
                "INTERNAL_ERROR",
                "Unexpected Error",
                "An unexpected error occurred. Please try again.",
            )
            .retryable(),
        }
    }
}

impl From<ProviderError> for PublicError {
    fn from(err: ProviderError) -> Self {
        match err {
            ProviderError::InvalidApiKey => PublicError::new(
                "PROVIDER_INVALID_API_KEY",
                "Invalid API Key",
                "The API key is invalid or has been revoked.",
            )
            .with_action("Go to Settings → Providers to update your API key"),
            ProviderError::RateLimited { .. } => PublicError::new(
                "PROVIDER_RATE_LIMITED",
                "Rate Limited",
                "Too many requests. Please wait a moment before trying again.",
            )
            .retryable(),
            ProviderError::ModelNotAvailable { model } => PublicError::new(
                "MODEL_NOT_AVAILABLE",
                "Model Not Available",
                format!("The model '{model}' is not available with your current API key."),
            )
            .with_action("Select a different model in the conversation header"),
            ProviderError::ProviderUnavailable { message } => PublicError::new(
                "PROVIDER_UNAVAILABLE",
                "Provider Unavailable",
                message,
            )
            .retryable(),
            ProviderError::InvalidRequest { message } => PublicError::new(
                "PROVIDER_INVALID_REQUEST",
                "Invalid Request",
                message,
            ),
            ProviderError::UnsupportedCapability { capability } => PublicError::new(
                "UNSUPPORTED_CAPABILITY",
                "Not Supported",
                format!("This provider does not support: {capability}"),
            ),
            ProviderError::AuthenticationFailed { message } => PublicError::new(
                "PROVIDER_AUTH_FAILED",
                "Authentication Failed",
                message,
            )
            .with_action("Check your API key in Settings → Providers"),
            ProviderError::Network { message } => PublicError::new(
                "PROVIDER_NETWORK_ERROR",
                "Network Error",
                message,
            )
            .retryable(),
            ProviderError::Streaming { message } => PublicError::new(
                "PROVIDER_STREAMING_ERROR",
                "Streaming Error",
                message,
            )
            .retryable(),
            ProviderError::Cancelled => PublicError::new(
                "REQUEST_CANCELLED",
                "Cancelled",
                "The request was cancelled.",
            ),
            ProviderError::Unknown { message, .. } => PublicError::new(
                "PROVIDER_UNKNOWN_ERROR",
                "Provider Error",
                message,
            )
            .retryable(),
        }
    }
}

// Allow AppError to be returned from Tauri commands
impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let public: PublicError = match self {
            AppError::Provider(e) => PublicError::from(e.clone()),
            other => PublicError::from(other.to_string()),
        };
        public.serialize(serializer)
    }
}

impl Clone for ProviderError {
    fn clone(&self) -> Self {
        match self {
            Self::InvalidApiKey => Self::InvalidApiKey,
            Self::RateLimited { message, retry_after_secs } => Self::RateLimited {
                message: message.clone(),
                retry_after_secs: *retry_after_secs,
            },
            Self::ModelNotAvailable { model } => Self::ModelNotAvailable { model: model.clone() },
            Self::ProviderUnavailable { message } => {
                Self::ProviderUnavailable { message: message.clone() }
            }
            Self::InvalidRequest { message } => Self::InvalidRequest { message: message.clone() },
            Self::UnsupportedCapability { capability } => {
                Self::UnsupportedCapability { capability: capability.clone() }
            }
            Self::AuthenticationFailed { message } => {
                Self::AuthenticationFailed { message: message.clone() }
            }
            Self::Network { message } => Self::Network { message: message.clone() },
            Self::Streaming { message } => Self::Streaming { message: message.clone() },
            Self::Cancelled => Self::Cancelled,
            Self::Unknown { message, code } => {
                Self::Unknown { message: message.clone(), code: code.clone() }
            }
        }
    }
}

impl From<String> for PublicError {
    fn from(msg: String) -> Self {
        PublicError::new("INTERNAL_ERROR", "Unexpected Error", msg)
    }
}

impl From<AppError> for ProviderError {
    fn from(err: AppError) -> Self {
        match err {
            AppError::Provider(e) => e,
            AppError::Secret(_) => ProviderError::AuthenticationFailed {
                message: "No API key configured".to_string(),
            },
            AppError::Cancelled => ProviderError::Cancelled,
            other => ProviderError::Unknown { message: other.to_string(), code: None },
        }
    }
}
