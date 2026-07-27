use async_trait::async_trait;
use futures::StreamExt;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::{
    build_http_client, AiProvider, ChatCompletionSummary, ChatMessage, ChatRequest,
    ChatStreamEvent, ContentPart, ProviderCapabilities, ProviderModel, StreamSink, ValidationResult,
};
use crate::database::providers::ProviderConfiguration;
use crate::error::ProviderError;
use crate::security::SecretService;

const GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const DEFAULT_MODEL: &str = "gemini-2.5-flash";

pub struct GeminiProvider {
    client: reqwest::Client,
}

impl GeminiProvider {
    pub fn new() -> Self {
        Self { client: build_http_client() }
    }

    fn base_url(config: &ProviderConfiguration) -> String {
        config.base_url.clone().unwrap_or_else(|| GEMINI_API_BASE.to_string())
    }
}

// ---- Gemini request/response types ----

#[derive(Serialize)]
struct GeminiRequest {
    contents: Vec<GeminiContent>,
    #[serde(rename = "systemInstruction", skip_serializing_if = "Option::is_none")]
    system_instruction: Option<GeminiSystemInstruction>,
    #[serde(rename = "generationConfig")]
    generation_config: GeminiGenerationConfig,
}

#[derive(Serialize)]
struct GeminiContent {
    role: String,
    parts: Vec<GeminiPart>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum GeminiPart {
    Text { text: String },
    InlineData { #[serde(rename = "inlineData")] inline_data: GeminiInlineData },
}

#[derive(Serialize)]
struct GeminiInlineData {
    #[serde(rename = "mimeType")]
    mime_type: String,
    data: String,
}

#[derive(Serialize)]
struct GeminiSystemInstruction {
    parts: Vec<GeminiPart>,
}

#[derive(Serialize)]
struct GeminiGenerationConfig {
    #[serde(rename = "maxOutputTokens", skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

#[derive(Deserialize)]
struct GeminiStreamChunk {
    candidates: Option<Vec<GeminiCandidate>>,
    #[serde(rename = "usageMetadata")]
    usage_metadata: Option<GeminiUsageMetadata>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiCandidateContent>,
    #[serde(rename = "finishReason")]
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct GeminiCandidateContent {
    parts: Option<Vec<GeminiResponsePart>>,
}

#[derive(Deserialize)]
struct GeminiResponsePart {
    text: Option<String>,
}

#[derive(Deserialize)]
struct GeminiUsageMetadata {
    #[serde(rename = "promptTokenCount")]
    prompt_token_count: Option<u32>,
    #[serde(rename = "candidatesTokenCount")]
    candidates_token_count: Option<u32>,
}

#[derive(Deserialize)]
struct GeminiError {
    error: GeminiErrorDetail,
}

#[derive(Deserialize)]
struct GeminiErrorDetail {
    code: u32,
    message: String,
    status: Option<String>,
}

#[derive(Deserialize)]
struct GeminiModelsResponse {
    models: Option<Vec<GeminiModelInfo>>,
}

#[derive(Deserialize)]
struct GeminiModelInfo {
    name: String,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "inputTokenLimit")]
    input_token_limit: Option<u32>,
    description: Option<String>,
}

// ---- Conversion helpers ----

fn chat_messages_to_gemini(messages: &[ChatMessage]) -> Vec<GeminiContent> {
    messages
        .iter()
        .filter(|m| m.role != "system")
        .map(|m| {
            let role = if m.role == "assistant" { "model" } else { "user" };
            let parts = m.content.iter().map(content_part_to_gemini).collect();
            GeminiContent { role: role.to_string(), parts }
        })
        .collect()
}

fn content_part_to_gemini(part: &ContentPart) -> GeminiPart {
    match part {
        ContentPart::Text { text } => GeminiPart::Text { text: text.clone() },
        ContentPart::Image { mime_type, data } => GeminiPart::InlineData {
            inline_data: GeminiInlineData {
                mime_type: mime_type.clone(),
                data: data.clone(),
            },
        },
    }
}

fn map_gemini_error(status: StatusCode, body: &str) -> ProviderError {
    if let Ok(err) = serde_json::from_str::<GeminiError>(body) {
        let msg = err.error.message.clone();
        match err.error.code {
            400 => ProviderError::InvalidRequest { message: msg },
            401 | 403 => {
                if msg.to_lowercase().contains("api key") {
                    ProviderError::InvalidApiKey
                } else {
                    ProviderError::AuthenticationFailed { message: msg }
                }
            }
            429 => ProviderError::RateLimited { message: msg, retry_after_secs: None },
            404 => ProviderError::ModelNotAvailable {
                model: err.error.status.unwrap_or_default(),
            },
            503 => ProviderError::ProviderUnavailable { message: msg },
            _ => ProviderError::Unknown { message: msg, code: Some(err.error.code.to_string()) },
        }
    } else {
        ProviderError::Unknown {
            message: format!("HTTP {status}: {body}"),
            code: Some(status.as_str().to_string()),
        }
    }
}

#[async_trait]
impl AiProvider for GeminiProvider {
    fn id(&self) -> &'static str {
        "gemini"
    }

    fn display_name(&self) -> &'static str {
        "Gemini"
    }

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
            custom_base_url: false,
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
            Err(ProviderError::InvalidApiKey) => Ok(ValidationResult {
                valid: false,
                error_message: Some("Invalid API key".to_string()),
                available_models: vec![],
            }),
            Err(e) => Ok(ValidationResult {
                valid: false,
                error_message: Some(e.to_string()),
                available_models: vec![],
            }),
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
                let url = format!("{base}/models?key={}", api_key.as_str());
                let resp = reqwest::Client::new()
                    .get(&url)
                    .send()
                    .await
                    .map_err(|e| ProviderError::Network { message: e.to_string() })?;

                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();

                if !status.is_success() {
                    return Err(map_gemini_error(status, &body));
                }

                let parsed: GeminiModelsResponse = serde_json::from_str(&body)
                    .map_err(|e| ProviderError::Unknown {
                        message: format!("Failed to parse model list: {e}"),
                        code: None,
                    })?;

                let models = parsed.models.unwrap_or_default()
                    .into_iter()
                    .filter(|m| {
                        let name = m.name.to_lowercase();
                        name.contains("gemini") && !name.contains("embedding") && !name.contains("vision")
                    })
                    .map(|m| {
                        let id = m.name.replace("models/", "");
                        let display = m.display_name.unwrap_or_else(|| id.clone());
                        let is_preview = display.to_lowercase().contains("preview")
                            || display.to_lowercase().contains("exp");
                        ProviderModel {
                            id,
                            display_name: display,
                            context_window: m.input_token_limit,
                            is_preview,
                        }
                    })
                    .collect();

                Ok(models)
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
        let model = request.model.clone();
        let provider_id = config.id.clone();
        let request_id = request.request_id.clone();

        let _ = sink.send(ChatStreamEvent::Started { request_id: request_id.clone() }).await;

        let gemini_request = GeminiRequest {
            contents: chat_messages_to_gemini(&request.messages),
            system_instruction: request.system_instruction.as_ref().map(|s| GeminiSystemInstruction {
                parts: vec![GeminiPart::Text { text: s.clone() }],
            }),
            generation_config: GeminiGenerationConfig {
                max_output_tokens: request.max_tokens,
                temperature: request.temperature,
            },
        };

        secrets
            .with_provider_key(&provider_id, |api_key| {
                let client = self.client.clone();
                let base = base.clone();
                let model = model.clone();
                let request_id = request_id.clone();
                let sink = sink.clone();
                let cancellation = cancellation.clone();

                async move {
                    let url = format!(
                        "{base}/models/{model}:streamGenerateContent?alt=sse&key={}",
                        api_key.as_str()
                    );

                    let resp = client
                        .post(&url)
                        .json(&gemini_request)
                        .send()
                        .await
                        .map_err(|e| ProviderError::Network { message: e.to_string() })?;

                    let status = resp.status();
                    if !status.is_success() {
                        let body = resp.text().await.unwrap_or_default();
                        return Err(map_gemini_error(status, &body));
                    }

                    let mut stream = resp.bytes_stream();
                    let mut full_content = String::new();
                    let mut metadata = super::ResponseMetadata::default();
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
                                    Some(Err(e)) => {
                                        return Err(ProviderError::Streaming { message: e.to_string() });
                                    }
                                    Some(Ok(bytes)) => {
                                        sse_buffer.push_str(&String::from_utf8_lossy(&bytes));
                                        sse_buffer = sse_buffer.replace("\r\n", "\n");

                                        // Process complete SSE events
                                        while let Some(pos) = sse_buffer.find("\n\n") {
                                            let event = sse_buffer[..pos].to_string();
                                            sse_buffer = sse_buffer[pos + 2..].to_string();

                                            for line in event.lines() {
                                                if let Some(data) = line.strip_prefix("data: ") {
                                                    if data == "[DONE]" {
                                                        continue;
                                                    }
                                                    if let Ok(chunk) = serde_json::from_str::<GeminiStreamChunk>(data) {
                                                        // Handle usage metadata
                                                        if let Some(usage) = chunk.usage_metadata {
                                                            metadata.input_tokens = usage.prompt_token_count;
                                                            metadata.output_tokens = usage.candidates_token_count;
                                                        }

                                                        // Handle text deltas
                                                        if let Some(candidates) = chunk.candidates {
                                                            for candidate in candidates {
                                                                if let Some(content) = candidate.content {
                                                                    if let Some(parts) = content.parts {
                                                                        for part in parts {
                                                                            if let Some(text) = part.text {
                                                                                if !text.is_empty() {
                                                                                    full_content.push_str(&text);
                                                                                    let _ = sink.send(ChatStreamEvent::Delta {
                                                                                        request_id: request_id.clone(),
                                                                                        text,
                                                                                    }).await;
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                                if let Some(finish) = candidate.finish_reason {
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
                    }

                    if full_content.is_empty() {
                        return Err(ProviderError::Streaming {
                            message: "Gemini returned an empty response.".to_string(),
                        });
                    }

                    metadata.model = Some(model.clone());
                    Ok(ChatCompletionSummary { full_content, metadata })
                }
            })
            .await
    }
}

impl Default for GeminiProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chat_messages_to_gemini_filters_system() {
        let messages = vec![
            ChatMessage { role: "system".to_string(), content: vec![ContentPart::text("sys")] },
            ChatMessage { role: "user".to_string(), content: vec![ContentPart::text("hello")] },
        ];
        let converted = chat_messages_to_gemini(&messages);
        assert_eq!(converted.len(), 1);
        assert_eq!(converted[0].role, "user");
    }

    #[test]
    fn test_assistant_role_converted_to_model() {
        let messages = vec![
            ChatMessage { role: "assistant".to_string(), content: vec![ContentPart::text("hi")] },
        ];
        let converted = chat_messages_to_gemini(&messages);
        assert_eq!(converted[0].role, "model");
    }

    #[test]
    fn test_error_mapping_invalid_key() {
        let body = r#"{"error":{"code":400,"message":"API key not valid","status":"INVALID_ARGUMENT"}}"#;
        let err = map_gemini_error(StatusCode::BAD_REQUEST, body);
        assert!(matches!(err, ProviderError::InvalidRequest { .. }));
    }
}
