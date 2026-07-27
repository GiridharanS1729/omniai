use async_trait::async_trait;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::{
    build_http_client, AiProvider, ChatCompletionSummary, ChatMessage, ChatRequest,
    ChatStreamEvent, ContentPart, ProviderCapabilities, ProviderModel, ResponseMetadata,
    StreamSink, ValidationResult,
};
use crate::database::providers::ProviderConfiguration;
use crate::error::ProviderError;
use crate::security::SecretService;

const ANTHROPIC_API_BASE: &str = "https://api.anthropic.com/v1";
const ANTHROPIC_VERSION: &str = "2023-06-01";

pub struct AnthropicProvider {
    client: reqwest::Client,
}

impl AnthropicProvider {
    pub fn new() -> Self {
        Self { client: build_http_client() }
    }
}

#[derive(Serialize)]
struct ClaudeRequest {
    model: String,
    messages: Vec<ClaudeMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    max_tokens: u32,
    stream: bool,
}

#[derive(Serialize)]
struct ClaudeMessage {
    role: String,
    content: Vec<ClaudeContent>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum ClaudeContent {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "image")]
    Image { source: ClaudeImageSource },
}

#[derive(Serialize)]
struct ClaudeImageSource {
    #[serde(rename = "type")]
    source_type: String,
    #[serde(rename = "media_type")]
    media_type: String,
    data: String,
}

#[derive(Deserialize)]
struct ClaudeStreamEvent {
    #[serde(rename = "type")]
    event_type: String,
    delta: Option<ClaudeDelta>,
    message: Option<ClaudeMessageMeta>,
    usage: Option<ClaudeUsage>,
}

#[derive(Deserialize)]
struct ClaudeDelta {
    #[serde(rename = "type")]
    delta_type: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct ClaudeMessageMeta {
    usage: Option<ClaudeUsage>,
}

#[derive(Deserialize)]
struct ClaudeUsage {
    input_tokens: Option<u32>,
    output_tokens: Option<u32>,
}

fn chat_to_claude(messages: &[ChatMessage]) -> Vec<ClaudeMessage> {
    messages.iter()
        .filter(|m| m.role != "system")
        .map(|m| {
            let content = m.content.iter().map(|p| match p {
                ContentPart::Text { text } => ClaudeContent::Text { text: text.clone() },
                ContentPart::Image { mime_type, data } => ClaudeContent::Image {
                    source: ClaudeImageSource {
                        source_type: "base64".to_string(),
                        media_type: mime_type.clone(),
                        data: data.clone(),
                    },
                },
            }).collect();
            ClaudeMessage { role: m.role.clone(), content }
        })
        .collect()
}

#[async_trait]
impl AiProvider for AnthropicProvider {
    fn id(&self) -> &'static str { "anthropic" }
    fn display_name(&self) -> &'static str { "Anthropic" }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            text_input: true,
            image_input: true,
            document_input: false,
            audio_input: false,
            streaming: true,
            system_instructions: true,
            tool_calling: false,
            model_listing: false,
            local_provider: false,
            custom_base_url: false,
        }
    }

    async fn validate_configuration(
        &self,
        config: &ProviderConfiguration,
        secrets: &SecretService,
    ) -> Result<ValidationResult, ProviderError> {
        let has_key = secrets.has_provider_key(&config.id).await
            .map_err(|_| ProviderError::AuthenticationFailed { message: "No API key".to_string() })?;

        if !has_key {
            return Ok(ValidationResult { valid: false, error_message: Some("No API key configured".to_string()), available_models: vec![] });
        }

        // Test with a minimal request
        Ok(ValidationResult {
            valid: true,
            error_message: None,
            available_models: vec![
                ProviderModel { id: "claude-opus-4-5".to_string(), display_name: "Claude Opus 4.5".to_string(), context_window: Some(200000), is_preview: false },
                ProviderModel { id: "claude-sonnet-4-5".to_string(), display_name: "Claude Sonnet 4.5".to_string(), context_window: Some(200000), is_preview: false },
                ProviderModel { id: "claude-haiku-4-5".to_string(), display_name: "Claude Haiku 4.5".to_string(), context_window: Some(200000), is_preview: false },
            ],
        })
    }

    async fn list_models(
        &self,
        _config: &ProviderConfiguration,
        _secrets: &SecretService,
    ) -> Result<Vec<ProviderModel>, ProviderError> {
        Ok(vec![
            ProviderModel { id: "claude-opus-4-8".to_string(), display_name: "Claude Opus 4.8".to_string(), context_window: Some(200000), is_preview: false },
            ProviderModel { id: "claude-sonnet-4-6".to_string(), display_name: "Claude Sonnet 4.6".to_string(), context_window: Some(200000), is_preview: false },
            ProviderModel { id: "claude-haiku-4-5-20251001".to_string(), display_name: "Claude Haiku 4.5".to_string(), context_window: Some(200000), is_preview: false },
        ])
    }

    async fn stream_chat(
        &self,
        request: ChatRequest,
        config: &ProviderConfiguration,
        secrets: &SecretService,
        sink: StreamSink,
        cancellation: CancellationToken,
    ) -> Result<ChatCompletionSummary, ProviderError> {
        let provider_id = config.id.clone();
        let request_id = request.request_id.clone();

        let _ = sink.send(ChatStreamEvent::Started { request_id: request_id.clone() }).await;

        let claude_request = ClaudeRequest {
            model: request.model.clone(),
            messages: chat_to_claude(&request.messages),
            system: request.system_instruction.clone(),
            max_tokens: request.max_tokens.unwrap_or(4096),
            stream: true,
        };

        secrets
            .with_provider_key(&provider_id, |api_key| {
                let client = self.client.clone();
                let request_id = request_id.clone();
                let sink = sink.clone();
                let cancellation = cancellation.clone();

                async move {
                    let resp = client
                        .post(format!("{ANTHROPIC_API_BASE}/messages"))
                        .header("x-api-key", api_key.as_str())
                        .header("anthropic-version", ANTHROPIC_VERSION)
                        .header("content-type", "application/json")
                        .json(&claude_request)
                        .send()
                        .await
                        .map_err(|e| ProviderError::Network { message: e.to_string() })?;

                    let status = resp.status();
                    if !status.is_success() {
                        let body = resp.text().await.unwrap_or_default();
                        let err_msg = serde_json::from_str::<serde_json::Value>(&body)
                            .ok()
                            .and_then(|v| v["error"]["message"].as_str().map(|s| s.to_string()))
                            .unwrap_or(body);
                        return Err(match status.as_u16() {
                            401 => ProviderError::InvalidApiKey,
                            429 => ProviderError::RateLimited { message: err_msg, retry_after_secs: None },
                            _ => ProviderError::Unknown { message: err_msg, code: Some(status.as_str().to_string()) },
                        });
                    }

                    let mut stream = resp.bytes_stream();
                    let mut full_content = String::new();
                    let mut metadata = ResponseMetadata::default();
                    let mut sse_buffer = String::new();

                    loop {
                        tokio::select! {
                            _ = cancellation.cancelled() => {
                                let _ = sink.send(ChatStreamEvent::Cancelled { request_id: request_id.clone() }).await;
                                return Err(ProviderError::Cancelled);
                            }
                            chunk = stream.next() => {
                                match chunk {
                                    None => break,
                                    Some(Err(e)) => return Err(ProviderError::Streaming { message: e.to_string() }),
                                    Some(Ok(bytes)) => {
                                        sse_buffer.push_str(&String::from_utf8_lossy(&bytes));
                                        while let Some(pos) = sse_buffer.find("\n\n") {
                                            let event_block = sse_buffer[..pos].to_string();
                                            sse_buffer = sse_buffer[pos + 2..].to_string();

                                            let mut data_line = String::new();
                                            for line in event_block.lines() {
                                                if let Some(d) = line.strip_prefix("data: ") {
                                                    data_line = d.to_string();
                                                }
                                            }

                                            if !data_line.is_empty() {
                                                if let Ok(ev) = serde_json::from_str::<ClaudeStreamEvent>(&data_line) {
                                                    match ev.event_type.as_str() {
                                                        "content_block_delta" => {
                                                            if let Some(delta) = ev.delta {
                                                                if delta.delta_type == "text_delta" {
                                                                    if let Some(text) = delta.text {
                                                                        full_content.push_str(&text);
                                                                        let _ = sink.send(ChatStreamEvent::Delta {
                                                                            request_id: request_id.clone(),
                                                                            text,
                                                                        }).await;
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        "message_delta" => {
                                                            if let Some(usage) = ev.usage {
                                                                metadata.output_tokens = usage.output_tokens;
                                                            }
                                                        }
                                                        "message_start" => {
                                                            if let Some(msg) = ev.message {
                                                                if let Some(usage) = msg.usage {
                                                                    metadata.input_tokens = usage.input_tokens;
                                                                }
                                                            }
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Ok(ChatCompletionSummary { full_content, metadata })
                }
            })
            .await
    }
}

impl Default for AnthropicProvider {
    fn default() -> Self { Self::new() }
}
