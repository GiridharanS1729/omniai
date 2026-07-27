use tauri::State;

use crate::app_state::AppState;
use crate::database::settings;
use crate::error::PublicError;

/// Get a settings value
#[tauri::command]
pub async fn get_setting(
    key: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, PublicError> {
    settings::get_setting(&state.db, &key).await.map_err(|e| e.into())
}

/// Set a settings value (non-sensitive values only)
#[tauri::command]
pub async fn set_setting(
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    let forbidden = ["api_key", "secret", "password", "token", "credential"];
    if forbidden.iter().any(|f| key.to_lowercase().contains(f)) {
        return Err(PublicError::new(
            "FORBIDDEN",
            "Forbidden Key",
            "Sensitive values must be stored through the secure credential service.",
        ));
    }
    settings::set_setting(&state.db, &key, &value).await.map_err(|e| e.into())
}

/// Get multiple settings at once
#[tauri::command]
pub async fn get_settings(
    keys: Vec<String>,
    state: State<'_, AppState>,
) -> Result<std::collections::HashMap<String, String>, PublicError> {
    let mut result = std::collections::HashMap::new();
    for key in keys {
        if let Ok(Some(value)) = settings::get_setting(&state.db, &key).await {
            result.insert(key, value);
        }
    }
    Ok(result)
}
