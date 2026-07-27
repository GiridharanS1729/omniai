use tauri::State;

use crate::app_state::AppState;
use crate::error::PublicError;

/// Check if a provider has an API key set. Safe to call from frontend.
#[tauri::command]
pub async fn has_provider_key(
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<bool, PublicError> {
    state
        .secrets
        .has_provider_key(&provider_id)
        .await
        .map_err(|e| e.into())
}

/// Get a masked (safe for display) version of the provider key.
/// Never returns the full key. Returns None if no key is set.
#[tauri::command]
pub async fn get_masked_provider_key(
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, PublicError> {
    state
        .secrets
        .masked_provider_key(&provider_id)
        .await
        .map_err(|e| e.into())
}

/// Set a provider API key. Validates format before storing.
#[tauri::command]
pub async fn set_provider_key(
    provider_id: String,
    key: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    // Basic length validation — don't log the key
    if key.trim().is_empty() {
        return Err(PublicError::new(
            "VALIDATION_ERROR",
            "Invalid Key",
            "API key cannot be empty.",
        ));
    }
    if key.len() < 10 || key.len() > 500 {
        return Err(PublicError::new(
            "VALIDATION_ERROR",
            "Invalid Key",
            "API key length is outside the expected range.",
        ));
    }

    state
        .secrets
        .set_provider_key(&provider_id, key.trim())
        .await
        .map_err(|e| e.into())
}

/// Delete a provider API key.
#[tauri::command]
pub async fn delete_provider_key(
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    state
        .secrets
        .delete_provider_key(&provider_id)
        .await
        .map_err(|e| e.into())
}
