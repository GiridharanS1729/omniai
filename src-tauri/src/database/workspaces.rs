use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::AppError;
use super::map_db_error;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: Option<String>,
    #[sqlx(rename = "default_provider_id")]
    pub default_provider_id: Option<String>,
    #[sqlx(rename = "default_model")]
    pub default_model: Option<String>,
    #[sqlx(rename = "system_instruction")]
    pub system_instruction: Option<String>,
    #[sqlx(rename = "enabled_context_sources_json")]
    enabled_context_sources_json: String,
    #[sqlx(rename = "is_default")]
    pub is_default: bool,
    #[sqlx(rename = "created_at")]
    pub created_at: String,
    #[sqlx(rename = "updated_at")]
    pub updated_at: String,
}

impl Workspace {
    pub fn enabled_context_sources(&self) -> Vec<String> {
        serde_json::from_str(&self.enabled_context_sources_json).unwrap_or_default()
    }
}

pub async fn list_workspaces(pool: &SqlitePool) -> Result<Vec<Workspace>, AppError> {
    sqlx::query_as::<_, Workspace>(
        "SELECT id, name, icon, description, default_provider_id, default_model, system_instruction, enabled_context_sources_json, is_default, created_at, updated_at
         FROM workspaces ORDER BY name ASC"
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_error)
}

pub async fn get_workspace(pool: &SqlitePool, id: &str) -> Result<Option<Workspace>, AppError> {
    sqlx::query_as::<_, Workspace>(
        "SELECT id, name, icon, description, default_provider_id, default_model, system_instruction, enabled_context_sources_json, is_default, created_at, updated_at
         FROM workspaces WHERE id = ?"
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)
}
