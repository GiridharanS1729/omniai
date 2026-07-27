use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::AppError;
use super::map_db_error;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub workspace_id: String,
    pub title: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    #[sqlx(rename = "is_pinned")]
    pub is_pinned: bool,
    #[sqlx(rename = "is_archived")]
    pub is_archived: bool,
    #[sqlx(rename = "message_count")]
    pub message_count: i64,
    #[sqlx(rename = "last_message_at")]
    pub last_message_at: Option<String>,
    #[sqlx(rename = "created_at")]
    pub created_at: String,
    #[sqlx(rename = "updated_at")]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateConversationRequest {
    pub workspace_id: Option<String>,
    pub title: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
}

pub async fn create_conversation(
    pool: &SqlitePool,
    req: CreateConversationRequest,
) -> Result<Conversation, AppError> {
    let id = Uuid::new_v4().to_string();
    let workspace_id = req.workspace_id.unwrap_or_else(|| "general".to_string());
    let title = req.title.unwrap_or_else(|| "New Conversation".to_string());
    let now = chrono::Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO conversations (id, workspace_id, title, provider_id, model, is_pinned, is_archived, message_count, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, 0, 0, 0, ?, ?)"
    )
    .bind(&id)
    .bind(&workspace_id)
    .bind(&title)
    .bind(&req.provider_id)
    .bind(&req.model)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(map_db_error)?;

    Ok(Conversation {
        id,
        workspace_id,
        title,
        provider_id: req.provider_id,
        model: req.model,
        is_pinned: false,
        is_archived: false,
        message_count: 0,
        last_message_at: None,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub async fn get_conversation(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<Conversation>, AppError> {
    sqlx::query_as::<_, Conversation>(
        "SELECT id, workspace_id, title, provider_id, model, is_pinned, is_archived, message_count, last_message_at, created_at, updated_at
         FROM conversations WHERE id = ?"
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_error)
}

pub async fn list_conversations(
    pool: &SqlitePool,
    workspace_id: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Conversation>, AppError> {
    if let Some(ws) = workspace_id {
        sqlx::query_as::<_, Conversation>(
            "SELECT id, workspace_id, title, provider_id, model, is_pinned, is_archived, message_count, last_message_at, created_at, updated_at
             FROM conversations WHERE workspace_id = ? AND is_archived = 0
             ORDER BY is_pinned DESC, COALESCE(last_message_at, created_at) DESC
             LIMIT ? OFFSET ?"
        )
        .bind(ws)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_db_error)
    } else {
        sqlx::query_as::<_, Conversation>(
            "SELECT id, workspace_id, title, provider_id, model, is_pinned, is_archived, message_count, last_message_at, created_at, updated_at
             FROM conversations WHERE is_archived = 0
             ORDER BY is_pinned DESC, COALESCE(last_message_at, created_at) DESC
             LIMIT ? OFFSET ?"
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_db_error)
    }
}

pub async fn update_conversation_title(
    pool: &SqlitePool,
    id: &str,
    title: &str,
) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query("UPDATE conversations SET title = ?, updated_at = ? WHERE id = ?")
        .bind(title)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}

pub async fn update_conversation_provider(
    pool: &SqlitePool,
    id: &str,
    provider_id: &str,
    model: &str,
) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query("UPDATE conversations SET provider_id = ?, model = ?, updated_at = ? WHERE id = ?")
        .bind(provider_id)
        .bind(model)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}

pub async fn increment_message_count(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE conversations SET message_count = message_count + 1, last_message_at = ?, updated_at = ? WHERE id = ?"
    )
    .bind(&now)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

pub async fn delete_conversation(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM conversations WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}

pub async fn search_conversations(
    pool: &SqlitePool,
    query: &str,
    limit: i64,
) -> Result<Vec<Conversation>, AppError> {
    // Simple LIKE-based search (FTS5 is set up via triggers but query syntax differs)
    let pattern = format!("%{query}%");
    sqlx::query_as::<_, Conversation>(
        "SELECT id, workspace_id, title, provider_id, model, is_pinned, is_archived, message_count, last_message_at, created_at, updated_at
         FROM conversations WHERE title LIKE ? AND is_archived = 0
         ORDER BY updated_at DESC LIMIT ?"
    )
    .bind(&pattern)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)
}
