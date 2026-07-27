use std::time::Duration;

use tauri::{AppHandle, Emitter, State};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::app_state::AppState;
use crate::database::{conversations, messages, providers};
use crate::error::PublicError;
use crate::providers::{ChatMessage, ChatRequest, ChatStreamEvent, ContentPart};

const STREAM_CHANNEL_SIZE: usize = 256;

/// Create a new conversation
#[tauri::command]
pub async fn create_conversation(
    workspace_id: Option<String>,
    provider_id: Option<String>,
    model: Option<String>,
    state: State<'_, AppState>,
) -> Result<conversations::Conversation, PublicError> {
    conversations::create_conversation(
        &state.db,
        conversations::CreateConversationRequest { workspace_id, title: None, provider_id, model },
    )
    .await
    .map_err(PublicError::from)
}

/// List conversations, optionally filtered by workspace
#[tauri::command]
pub async fn list_conversations(
    workspace_id: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<conversations::Conversation>, PublicError> {
    conversations::list_conversations(
        &state.db,
        workspace_id.as_deref(),
        limit.unwrap_or(50),
        offset.unwrap_or(0),
    )
    .await
    .map_err(PublicError::from)
}

/// Get a single conversation
#[tauri::command]
pub async fn get_conversation(
    id: String,
    state: State<'_, AppState>,
) -> Result<Option<conversations::Conversation>, PublicError> {
    conversations::get_conversation(&state.db, &id)
        .await
        .map_err(PublicError::from)
}

/// Load messages for a conversation
#[tauri::command]
pub async fn get_messages(
    conversation_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<messages::Message>, PublicError> {
    messages::list_messages(&state.db, &conversation_id)
        .await
        .map_err(PublicError::from)
}

#[tauri::command]
pub async fn update_message(
    id: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    if content.trim().is_empty() {
        return Err(PublicError::new("VALIDATION_ERROR", "Invalid Message", "Message cannot be empty."));
    }
    messages::update_message(&state.db, &id, content.trim())
        .await
        .map_err(PublicError::from)
}

#[tauri::command]
pub async fn delete_message(
    id: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    messages::delete_message(&state.db, &id)
        .await
        .map_err(PublicError::from)
}

/// Update conversation title
#[tauri::command]
pub async fn rename_conversation(
    id: String,
    title: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    if title.trim().is_empty() {
        return Err(PublicError::new("VALIDATION_ERROR", "Invalid Title", "Title cannot be empty."));
    }
    conversations::update_conversation_title(&state.db, &id, title.trim())
        .await
        .map_err(PublicError::from)
}

/// Delete a conversation and all its messages
#[tauri::command]
pub async fn delete_conversation(
    id: String,
    state: State<'_, AppState>,
) -> Result<(), PublicError> {
    conversations::delete_conversation(&state.db, &id)
        .await
        .map_err(PublicError::from)
}

/// Search conversations by title
#[tauri::command]
pub async fn search_conversations(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<conversations::Conversation>, PublicError> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    conversations::search_conversations(&state.db, query.trim(), 20)
        .await
        .map_err(PublicError::from)
}

/// Send a user message and stream the AI response.
/// Returns the request_id immediately; events are emitted via `chat-stream`.
#[tauri::command]
pub async fn send_message(
    conversation_id: String,
    content: String,
    provider_id: Option<String>,
    model: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, PublicError> {
    let request_id = Uuid::new_v4().to_string();

    // Resolve conversation
    let conv = conversations::get_conversation(&state.db, &conversation_id)
        .await
        .map_err(|e: crate::error::AppError| PublicError::from(e))?
        .ok_or_else(|| PublicError::new("NOT_FOUND", "Conversation Not Found", "Conversation does not exist."))?;

    let effective_provider_id = provider_id
        .or(conv.provider_id.clone())
        .unwrap_or_else(|| "gemini-default".to_string());

    let config = providers::get_provider(&state.db, &effective_provider_id)
        .await
        .map_err(|e: crate::error::AppError| PublicError::from(e))?
        .ok_or_else(|| PublicError::new(
            "NOT_FOUND",
            "Provider Not Found",
            "No provider is configured. Please add a provider in Settings.",
        ))?;

    let effective_model = model
        .or(conv.model.clone())
        .or(config.selected_model.clone())
        .unwrap_or_else(|| "gemini-2.5-flash".to_string());

    let provider = state
        .providers
        .get(&config.provider_type)
        .ok_or_else(|| PublicError::new("NOT_FOUND", "Provider Not Found", format!("Provider type '{}' is not installed.", config.provider_type)))?;

    // Save user message
    messages::create_message(
        &state.db,
        &conversation_id,
        "user",
        &content,
        Some(&effective_provider_id),
        Some(&effective_model),
    )
    .await
    .map_err(|e: crate::error::AppError| PublicError::from(e))?;

    // Create pending assistant message
    let assistant_msg = messages::create_pending_message(
        &state.db,
        &conversation_id,
        "assistant",
        Some(&effective_provider_id),
        Some(&effective_model),
    )
    .await
    .map_err(|e: crate::error::AppError| PublicError::from(e))?;

    // Increment message counts
    let _ = conversations::increment_message_count(&state.db, &conversation_id).await;
    let _ = conversations::increment_message_count(&state.db, &conversation_id).await;

    // Load history for context
    let history = messages::list_messages(&state.db, &conversation_id)
        .await
        .map_err(|e: crate::error::AppError| PublicError::from(e))?;

    let chat_messages: Vec<ChatMessage> = history
        .iter()
        .filter(|m| m.id != assistant_msg.id)
        .map(|m| ChatMessage {
            role: m.role.clone(),
            content: vec![ContentPart::text(m.content.clone())],
        })
        .collect();

    let chat_request = ChatRequest {
        request_id: request_id.clone(),
        conversation_id: conversation_id.clone(),
        messages: chat_messages,
        system_instruction: None,
        model: effective_model.clone(),
        max_tokens: Some(8192),
        temperature: None,
    };

    let (tx, mut rx) = mpsc::channel::<ChatStreamEvent>(STREAM_CHANNEL_SIZE);

    // Register cancellation token
    let cancellation = state.register_request(request_id.clone()).await;

    // Forward events to frontend
    let app_emit = app.clone();
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            let _ = app_emit.emit("chat-stream", &event);
        }
    });

    // Stream in background, then persist
    let db_pool = state.db.clone();
    let secrets = state.secrets.clone();
    let active_requests = state.active_requests.clone();
    let req_id = request_id.clone();
    let msg_id = assistant_msg.id.clone();

    tokio::spawn(async move {
        let result = tokio::time::timeout(
            Duration::from_secs(130),
            provider.stream_chat(chat_request, &config, &secrets, tx.clone(), cancellation),
        )
        .await
        .unwrap_or_else(|_| {
            Err(crate::error::ProviderError::Network {
                message: "The provider request timed out.".to_string(),
            })
        });

        match result {
            Ok(summary) => {
                let _ = messages::complete_message(
                    &db_pool,
                    &msg_id,
                    &summary.full_content,
                    summary.metadata.input_tokens.map(|t| t as i64),
                    summary.metadata.output_tokens.map(|t| t as i64),
                )
                .await;

                let _ = tx.send(ChatStreamEvent::Completed {
                    request_id: req_id.clone(),
                    message_id: msg_id.clone(),
                })
                .await;
            }
            Err(crate::error::ProviderError::Cancelled) => {
                let _ = messages::cancel_message(&db_pool, &msg_id).await;
                let _ = tx.send(ChatStreamEvent::Cancelled { request_id: req_id.clone() }).await;
            }
            Err(e) => {
                let public_err: PublicError = crate::error::AppError::Provider(e).into();
                let _ = messages::error_message(&db_pool, &msg_id, &public_err.code, &public_err.message).await;
                let _ = tx.send(ChatStreamEvent::Error {
                    request_id: req_id.clone(),
                    error: public_err,
                })
                .await;
            }
        }

        active_requests.lock().await.remove(&req_id);
    });

    Ok(request_id)
}

/// Cancel an in-progress streaming request
#[tauri::command]
pub async fn cancel_request(
    request_id: String,
    state: State<'_, AppState>,
) -> Result<bool, PublicError> {
    Ok(state.cancel_request(&request_id).await)
}
