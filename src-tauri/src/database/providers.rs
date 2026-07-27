use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::AppError;
use super::map_db_error;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfiguration {
    pub id: String,
    #[sqlx(rename = "provider_type")]
    pub provider_type: String,
    #[sqlx(rename = "display_name")]
    pub display_name: String,
    #[sqlx(rename = "base_url")]
    pub base_url: Option<String>,
    #[sqlx(rename = "selected_model")]
    pub selected_model: Option<String>,
    #[sqlx(rename = "options_json")]
    options_json: String,
    #[sqlx(rename = "has_api_key")]
    pub has_api_key: bool,
    #[sqlx(rename = "last_validated_at")]
    pub last_validated_at: Option<String>,
    #[sqlx(rename = "is_active")]
    pub is_active: bool,
    #[sqlx(rename = "created_at")]
    pub created_at: String,
    #[sqlx(rename = "updated_at")]
    pub updated_at: String,
}

impl ProviderConfiguration {
    pub fn options(&self) -> serde_json::Value {
        serde_json::from_str(&self.options_json).unwrap_or(serde_json::json!({}))
    }
}

pub async fn list_providers(pool: &SqlitePool) -> Result<Vec<ProviderConfiguration>, AppError> {
    sqlx::query_as::<_, ProviderConfiguration>(
        "SELECT id, provider_type, display_name, base_url, selected_model, options_json, has_api_key, last_validated_at, is_active, created_at, updated_at
         FROM provider_configurations ORDER BY created_at ASC"
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_error)
}

pub async fn get_provider(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<ProviderConfiguration>, AppError> {
    sqlx::query_as::<_, ProviderConfiguration>(
        "SELECT id, provider_type, display_name, base_url, selected_model, options_json, has_api_key, last_validated_at, is_active, created_at, updated_at
         FROM provider_configurations WHERE id = ?"
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)
}

pub async fn get_provider_by_type(
    pool: &SqlitePool,
    provider_type: &str,
) -> Result<Option<ProviderConfiguration>, AppError> {
    sqlx::query_as::<_, ProviderConfiguration>(
        "SELECT id, provider_type, display_name, base_url, selected_model, options_json, has_api_key, last_validated_at, is_active, created_at, updated_at
         FROM provider_configurations WHERE provider_type = ? LIMIT 1"
    )
    .bind(provider_type)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)
}

pub async fn upsert_provider(
    pool: &SqlitePool,
    provider_type: &str,
    display_name: &str,
    base_url: Option<&str>,
    model: Option<&str>,
    options: &serde_json::Value,
) -> Result<ProviderConfiguration, AppError> {
    if let Some(existing) = get_provider_by_type(pool, provider_type).await? {
        update_provider_config(pool, &existing.id, base_url, model, options).await?;
        get_provider(pool, &existing.id).await?.ok_or_else(|| AppError::NotFound("provider".to_string()))
    } else {
        create_provider(pool, provider_type, display_name, base_url, model, options).await
    }
}

pub async fn create_provider(
    pool: &SqlitePool,
    provider_type: &str,
    display_name: &str,
    base_url: Option<&str>,
    model: Option<&str>,
    options: &serde_json::Value,
) -> Result<ProviderConfiguration, AppError> {
    let id = if provider_type == "gemini" {
        "gemini-default".to_string()
    } else {
        Uuid::new_v4().to_string()
    };
    let now = chrono::Utc::now().to_rfc3339();
    let options_json = serde_json::to_string(options).unwrap_or_else(|_| "{}".to_string());

    sqlx::query(
        "INSERT OR REPLACE INTO provider_configurations (id, provider_type, display_name, base_url, selected_model, options_json, has_api_key, is_active, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, 0, 1, ?, ?)"
    )
    .bind(&id)
    .bind(provider_type)
    .bind(display_name)
    .bind(base_url)
    .bind(model)
    .bind(&options_json)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(map_db_error)?;

    Ok(ProviderConfiguration {
        id,
        provider_type: provider_type.to_string(),
        display_name: display_name.to_string(),
        base_url: base_url.map(|s| s.to_string()),
        selected_model: model.map(|s| s.to_string()),
        options_json,
        has_api_key: false,
        last_validated_at: None,
        is_active: true,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub async fn update_provider_config(
    pool: &SqlitePool,
    id: &str,
    base_url: Option<&str>,
    model: Option<&str>,
    options: &serde_json::Value,
) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    let options_json = serde_json::to_string(options).unwrap_or_else(|_| "{}".to_string());
    sqlx::query(
        "UPDATE provider_configurations SET base_url = ?, selected_model = ?, options_json = ?, updated_at = ? WHERE id = ?"
    )
    .bind(base_url)
    .bind(model)
    .bind(&options_json)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

pub async fn set_provider_has_api_key(
    pool: &SqlitePool,
    id: &str,
    has_key: bool,
) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE provider_configurations SET has_api_key = ?, last_validated_at = ?, updated_at = ? WHERE id = ?"
    )
    .bind(has_key)
    .bind(&now)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

pub async fn delete_provider(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM provider_configurations WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}
