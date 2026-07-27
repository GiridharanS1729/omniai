use tauri::State;

use crate::app_state::AppState;
use crate::database::providers::{
    self, ProviderConfiguration,
};
use crate::error::PublicError;
use crate::providers::{ProviderCapabilities, ProviderModel, ValidationResult};

/// List all configured providers
#[tauri::command]
pub async fn list_providers(
    state: State<'_, AppState>,
) -> Result<Vec<ProviderConfiguration>, PublicError> {
    providers::list_providers(&state.db).await.map_err(PublicError::from)
}

/// Get a single provider configuration
#[tauri::command]
pub async fn get_provider(
    id: String,
    state: State<'_, AppState>,
) -> Result<Option<ProviderConfiguration>, PublicError> {
    providers::get_provider(&state.db, &id).await.map_err(PublicError::from)
}

/// Validate a provider's configuration and API key
#[tauri::command]
pub async fn validate_provider(
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<ValidationResult, PublicError> {
    let config = providers::get_provider(&state.db, &provider_id)
        .await
        .map_err(|e: crate::error::AppError| PublicError::from(e))?
        .ok_or_else(|| PublicError::new("NOT_FOUND", "Provider Not Found", "Provider configuration not found."))?;

    let provider = state
        .providers
        .get(&config.provider_type)
        .ok_or_else(|| PublicError::new("NOT_FOUND", "Provider Not Found", format!("Provider type '{}' is not supported.", config.provider_type)))?;

    provider
        .validate_configuration(&config, &state.secrets)
        .await
        .map_err(|e| crate::error::AppError::Provider(e).into())
}

/// List available models for a provider
#[tauri::command]
pub async fn list_provider_models(
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ProviderModel>, PublicError> {
    let config = providers::get_provider(&state.db, &provider_id)
        .await
        .map_err(|e: crate::error::AppError| PublicError::from(e))?
        .ok_or_else(|| PublicError::new("NOT_FOUND", "Provider Not Found", "Provider configuration not found."))?;

    let provider = state
        .providers
        .get(&config.provider_type)
        .ok_or_else(|| PublicError::new("NOT_FOUND", "Provider Not Found", "Provider type not supported."))?;

    provider
        .list_models(&config, &state.secrets)
        .await
        .map_err(|e| crate::error::AppError::Provider(e).into())
}

/// Save/update a provider configuration
#[tauri::command]
pub async fn save_provider(
    provider_type: String,
    display_name: String,
    base_url: Option<String>,
    selected_model: Option<String>,
    options: Option<serde_json::Value>,
    state: State<'_, AppState>,
) -> Result<ProviderConfiguration, PublicError> {
    if let Some(ref url) = base_url {
        validate_provider_url(url)?;
    }

    let opts = options.unwrap_or(serde_json::json!({}));
    providers::upsert_provider(
        &state.db,
        &provider_type,
        &display_name,
        base_url.as_deref(),
        selected_model.as_deref(),
        &opts,
    )
    .await
    .map_err(PublicError::from)
}

/// Mark a provider as validated (key was accepted)
#[tauri::command]
pub async fn mark_provider_validated(
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    providers::set_provider_has_api_key(&state.db, &provider_id, true)
        .await
        .map_err(PublicError::from)
}

/// Delete a provider and its API key
#[tauri::command]
pub async fn delete_provider(
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    let _ = state.secrets.delete_provider_key(&provider_id).await;
    providers::delete_provider(&state.db, &provider_id)
        .await
        .map_err(PublicError::from)
}

/// Get capabilities for a provider type
#[tauri::command]
pub async fn get_provider_capabilities(
    provider_type: String,
    state: State<'_, AppState>,
) -> Result<Option<ProviderCapabilities>, PublicError> {
    Ok(state.providers.get(&provider_type).map(|p| p.capabilities()))
}

fn validate_provider_url(url: &str) -> Result<(), PublicError> {
    let parsed = url::Url::parse(url).map_err(|_| {
        PublicError::new("INVALID_URL", "Invalid URL", "The provider URL is not a valid URL.")
    })?;

    let scheme = parsed.scheme();
    if scheme == "https" {
        return Ok(());
    }

    if scheme == "http" {
        let host = parsed.host_str().unwrap_or("");
        if host == "localhost" || host == "127.0.0.1" || host == "::1" {
            return Ok(());
        }
        return Err(PublicError::new(
            "INVALID_URL",
            "Insecure URL",
            "HTTP is only allowed for localhost. Use HTTPS for remote providers.",
        ));
    }

    Err(PublicError::new(
        "INVALID_URL",
        "Invalid URL Scheme",
        "Only HTTPS URLs are allowed for remote providers.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_https_url() {
        assert!(validate_provider_url("https://api.example.com/v1").is_ok());
    }

    #[test]
    fn test_validate_localhost_http() {
        assert!(validate_provider_url("http://127.0.0.1:11434").is_ok());
        assert!(validate_provider_url("http://localhost:11434").is_ok());
    }

    #[test]
    fn test_reject_http_non_localhost() {
        assert!(validate_provider_url("http://example.com/v1").is_err());
    }

    #[test]
    fn test_reject_file_url() {
        assert!(validate_provider_url("file:///etc/passwd").is_err());
    }
}
