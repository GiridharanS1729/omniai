use async_trait::async_trait;
use futures::StreamExt;
use reqwest::StatusCode;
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

const OPENAI_API_BASE: &str = "https://api.openai.com/v1";
const DEFAULT_MODEL: &str = "gpt-4o-mini";

pub struct OpenAiProvider {
    client: reqwest::Client,
}

impl OpenAiProvider {
    pub fn new() -> Self {
        Self { client: build_http_client() }
    }

    fn base_url(config: &ProviderConfiguration) -> String {
        config.base_url.clone().unwrap_or_else(|| OPENAI_API_BASE.to_string())
    }
}

// ---- Request/response types ----

#[derive(Serialize)]
struct OaiRequest {
    model: String,
    messages: Vec<OaiMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    stream_options: OaiStreamOptions,
}

#[derive(Serialize)]
struct OaiStreamOptions {
    include_usage: bool,
}

#[derive(Serialize)]
struct OaiMessage {
    role: String,
    content: serde_json::Value,
}

#[derive(Deserialize)]
struct OaiStreamChunk {
    choices: Vec<OaiStreamChoice>,
    usage: Option<OaiUsage>,
    model: Option<String>,
}

#[derive(Deserialize)]
struct OaiStreamChoice {
    delta: OaiDelta,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct OaiDelta {
    content: Option<String>,
}

#[derive(Deserialize)]
struct OaiUsage {
    prompt_tokens: Option<u32>,
    completion_tokens: Option<u32>,
}

#[derive(Deserialize)]
struct OaiError {
    error: OaiErrorDetail,
}

#[derive(Deserialize)]
struct OaiErrorDetail {
    message: String,
    #[serde(rename = "type")]
    error_type: Option<String>,
    code: Option<String>,
}

fn chat_messages_to_oai(messages: &[ChatMessage]) -> Vec<OaiMessage> {
    messages.iter().map(|m| {
        // If single text content, send as a plain string (better compatibility)
        if m.content.len() == 1 {
            if let ContentPart::Text { text } = &m.content[0] {
                return OaiMessage {
                    role: m.role.clone(),
                    content: serde_json::Value::String(text.clone()),
                };
            }
        }
        // Multi-part or image content
        let parts: Vec<serde_json::Value> = m.content.iter().map(|part| match part {
            ContentPart::Text { text } => serde_json::json!({ "type": "text", "text": text }),
            ContentPart::Image { mime_type, data } => serde_json::json!({
                "type": "image_url",
                "image_url": { "url": format!("data:{mime_type};base64,{data}") }
            }),
        }).collect();
        OaiMessage { role: m.role.clone(), content: serde_json::json!(parts) }
    }).collect()
}

fn map_oai_error(status: StatusCode, body: &str) -> ProviderError {
    if let Ok(err) = serde_json::from_str::<OaiError>(body) {
        let msg = err.error.message.clone();
        let code = err.error.code.clone().unwrap_or_default();
        match status.as_u16() {
            401 => ProviderError::InvalidApiKey,
            403 => ProviderError::AuthenticationFailed { message: msg },
            429 => ProviderError::RateLimited { message: msg, retry_after_secs: None },
            404 if code.contains("model") => ProviderError::ModelNotAvailable { model: code },
            _ => ProviderError::Unknown { message: msg, code: Some(status.as_str().to_string()) },
        }
    } else {
        ProviderError::Unknown {
            message: format!("HTTP {status}: {body}"),
            code: Some(status.as_str().to_string()),
        }
    }
}

#[async_trait]
impl AiProvider for OpenAiProvider {
    fn id(&self) -> &'static str { "openai" }
    fn display_name(&self) -> &'static str { "OpenAI" }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            text_input: true,
            image_input: true,
            document_input: false,
            audio_input: false,
            streaming: true,
            system_instructions: true,
            tool_calling: false,
            model_listing: true,
            local_provider: false,
            custom_base_url: true,
        }
    }

    async fn validate_configuration(
        &self,
        config: &ProviderConfiguration,
        secrets: &SecretService,
    ) -> Result<ValidationResult, ProviderError> {
        let models = self.list_models(config, secrets).await;
        match models {
            Ok(models) => Ok(ValidationResult { valid: true, error_message: None, available_models: models }),
            Err(e) => Ok(ValidationResult { valid: false, error_message: Some(e.to_string()), available_models: vec![] }),
        }
    }

    async fn list_models(
        &self,
        config: &ProviderConfiguration,
        secrets: &SecretService,
    ) -> Result<Vec<ProviderModel>, ProviderError> {
        let base = Self::base_url(config);
        let provider_id = config.id.clone();

        secrets
            .with_provider_key(&provider_id, |api_key| async move {
                let url = format!("{base}/models");
                let resp = reqwest::Client::new()
                    .get(&url)
                    .bearer_auth(api_key.as_str())
                    .send()
                    .await
                    .map_err(|e| ProviderError::Network { message: e.to_string() })?;

                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                if !status.is_success() {
                    return Err(map_oai_error(status, &body));
                }

                #[derive(Deserialize)]
                struct ModelsResponse { data: Vec<ModelItem> }
                #[derive(Deserialize)]
                struct ModelItem { id: String }

                let parsed: ModelsResponse = serde_json::from_str(&body)
                    .map_err(|e| ProviderError::Unknown { message: e.to_string(), code: None })?;

                Ok(parsed.data.into_iter()
                    .filter(|m| m.id.starts_with("gpt") || m.id.starts_with("o1") || m.id.starts_with("o3"))
                    .map(|m| {
                        let is_preview = m.id.contains("preview");
                        ProviderModel { id: m.id.clone(), display_name: m.id, context_window: None, is_preview }
                    })
                    .collect())
            })
            .await
    }

    async fn stream_chat(
        &self,
        request: ChatRequest,
        config: &ProviderConfiguration,
        secrets: &SecretService,
        sink: StreamSink,
        cancellation: CancellationToken,
    ) -> Result<ChatCompletionSummary, ProviderError> {
        let base = Self::base_url(config);
        let provider_id = config.id.clone();
        let request_id = request.request_id.clone();

        let _ = sink.send(ChatStreamEvent::Started { request_id: request_id.clone() }).await;

        let oai_request = OaiRequest {
            model: request.model.clone(),
            messages: {
                let mut msgs = Vec::new();
                if let Some(sys) = &request.system_instruction {
                    msgs.push(OaiMessage {
                        role: "system".to_string(),
                        content: serde_json::Value::String(sys.clone()),
                    });
                }
                msgs.extend(chat_messages_to_oai(&request.messages));
                msgs
            },
            stream: true,
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            stream_options: OaiStreamOptions { include_usage: true },
        };

        secrets
            .with_provider_key(&provider_id, |api_key| {
                let client = self.client.clone();
                let base = base.clone();
                let request_id = request_id.clone();
                let sink = sink.clone();
                let cancellation = cancellation.clone();

                async move {
                    let url = format!("{base}/chat/completions");
                    let resp = client
                        .post(&url)
                        .bearer_auth(api_key.as_str())
                        .json(&oai_request)
                        .send()
                        .await
                        .map_err(|e| ProviderError::Network { message: e.to_string() })?;

                    let status = resp.status();
                    if !status.is_success() {
                        let body = resp.text().await.unwrap_or_default();
                        return Err(map_oai_error(status, &body));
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
                                            let event = sse_buffer[..pos].to_string();
                                            sse_buffer = sse_buffer[pos + 2..].to_string();
                                            for line in event.lines() {
                                                if let Some(data) = line.strip_prefix("data: ") {
                                                    if data == "[DONE]" { continue; }
                                                    if let Ok(chunk) = serde_json::from_str::<OaiStreamChunk>(data) {
                                                        if let Some(usage) = chunk.usage {
                                                            metadata.input_tokens = usage.prompt_tokens;
                                                            metadata.output_tokens = usage.completion_tokens;
                                                        }
                                                        if let Some(model) = chunk.model {
                                                            metadata.model = Some(model);
                                                        }
                                                        for choice in chunk.choices {
                                                            if let Some(text) = choice.delta.content {
                                                                if !text.is_empty() {
                                                                    full_content.push_str(&text);
                                                                    let _ = sink.send(ChatStreamEvent::Delta {
                                                                        request_id: request_id.clone(),
                                                                        text,
                                                                    }).await;
                                                                }
                                                            }
                                                            if let Some(finish) = choice.finish_reason {
                                                                metadata.finish_reason = Some(finish);
                                                            }
                                                        }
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

impl Default for OpenAiProvider {
    fn default() -> Self { Self::new() }
}
