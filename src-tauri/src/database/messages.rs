use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::AppError;
use super::map_db_error;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

impl MessageRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::System => "system",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MessageStatus {
    Pending,
    Streaming,
    Completed,
    Error,
    Cancelled,
}

impl MessageStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Streaming => "streaming",
            Self::Completed => "completed",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "pending" => Self::Pending,
            "streaming" => Self::Streaming,
            "error" => Self::Error,
            "cancelled" => Self::Cancelled,
            _ => Self::Completed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    #[sqlx(rename = "conversation_id")]
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    #[sqlx(rename = "provider_id")]
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub status: String,
    #[sqlx(rename = "error_code")]
    pub error_code: Option<String>,
    #[sqlx(rename = "error_message")]
    pub error_message: Option<String>,
    #[sqlx(rename = "token_count_input")]
    pub token_count_input: Option<i64>,
    #[sqlx(rename = "token_count_output")]
    pub token_count_output: Option<i64>,
    #[sqlx(rename = "parent_message_id")]
    pub parent_message_id: Option<String>,
    #[sqlx(rename = "created_at")]
    pub created_at: String,
    #[sqlx(rename = "updated_at")]
    pub updated_at: String,
}

pub async fn create_message(
    pool: &SqlitePool,
    conversation_id: &str,
    role: &str,
    content: &str,
    provider_id: Option<&str>,
    model: Option<&str>,
) -> Result<Message, AppError> {
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO messages (id, conversation_id, role, content, provider_id, model, status, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, 'completed', ?, ?)"
    )
    .bind(&id)
    .bind(conversation_id)
    .bind(role)
    .bind(content)
    .bind(provider_id)
    .bind(model)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(map_db_error)?;

    Ok(Message {
        id,
        conversation_id: conversation_id.to_string(),
        role: role.to_string(),
        content: content.to_string(),
        provider_id: provider_id.map(|s| s.to_string()),
        model: model.map(|s| s.to_string()),
        status: "completed".to_string(),
        error_code: None,
        error_message: None,
        token_count_input: None,
        token_count_output: None,
        parent_message_id: None,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub async fn create_pending_message(
    pool: &SqlitePool,
    conversation_id: &str,
    role: &str,
    provider_id: Option<&str>,
    model: Option<&str>,
) -> Result<Message, AppError> {
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO messages (id, conversation_id, role, content, provider_id, model, status, created_at, updated_at)
         VALUES (?, ?, ?, '', ?, ?, 'pending', ?, ?)"
    )
    .bind(&id)
    .bind(conversation_id)
    .bind(role)
    .bind(provider_id)
    .bind(model)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .map_err(map_db_error)?;

    Ok(Message {
        id,
        conversation_id: conversation_id.to_string(),
        role: role.to_string(),
        content: String::new(),
        provider_id: provider_id.map(|s| s.to_string()),
        model: model.map(|s| s.to_string()),
        status: "pending".to_string(),
        error_code: None,
        error_message: None,
        token_count_input: None,
        token_count_output: None,
        parent_message_id: None,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub async fn complete_message(
    pool: &SqlitePool,
    id: &str,
    content: &str,
    token_count_input: Option<i64>,
    token_count_output: Option<i64>,
) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE messages SET content = ?, status = 'completed', token_count_input = ?, token_count_output = ?, updated_at = ? WHERE id = ?"
    )
    .bind(content)
    .bind(token_count_input)
    .bind(token_count_output)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

pub async fn error_message(
    pool: &SqlitePool,
    id: &str,
    error_code: &str,
    error_message: &str,
) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE messages SET status = 'error', error_code = ?, error_message = ?, updated_at = ? WHERE id = ?"
    )
    .bind(error_code)
    .bind(error_message)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

pub async fn cancel_message(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query("UPDATE messages SET status = 'cancelled', updated_at = ? WHERE id = ?")
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}

pub async fn list_messages(
    pool: &SqlitePool,
    conversation_id: &str,
) -> Result<Vec<Message>, AppError> {
    sqlx::query_as::<_, Message>(
        "SELECT id, conversation_id, role, content, provider_id, model, status, error_code, error_message, token_count_input, token_count_output, parent_message_id, created_at, updated_at
         FROM messages WHERE conversation_id = ? ORDER BY created_at ASC"
    )
    .bind(conversation_id)
    .fetch_all(pool)
    .await
    .map_err(map_db_error)
}

pub async fn update_message(
    pool: &SqlitePool,
    id: &str,
    content: &str,
) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query("UPDATE messages SET content = ?, updated_at = ? WHERE id = ?")
        .bind(content)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}

pub async fn delete_message(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM messages WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}

pub async fn delete_conversation_messages(
    pool: &SqlitePool,
    conversation_id: &str,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM messages WHERE conversation_id = ?")
        .bind(conversation_id)
        .execute(pool)
        .await
        .map_err(map_db_error)?;
    Ok(())
}
