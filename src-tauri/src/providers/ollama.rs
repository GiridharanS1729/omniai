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

const OLLAMA_DEFAULT_BASE: &str = "http://127.0.0.1:11434";

pub struct OllamaProvider {
    client: reqwest::Client,
}

impl OllamaProvider {
    pub fn new() -> Self {
        Self { client: build_http_client() }
    }

    fn base_url(config: &ProviderConfiguration) -> String {
        config.base_url.clone().unwrap_or_else(|| OLLAMA_DEFAULT_BASE.to_string())
    }
}

#[derive(Serialize)]
struct OllamaChatRequest {
    model: String,
    messages: Vec<OllamaMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
}

#[derive(Serialize)]
struct OllamaMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct OllamaStreamChunk {
    message: Option<OllamaMessageChunk>,
    done: bool,
    #[serde(rename = "prompt_eval_count")]
    prompt_eval_count: Option<u32>,
    #[serde(rename = "eval_count")]
    eval_count: Option<u32>,
}

#[derive(Deserialize)]
struct OllamaMessageChunk {
    content: String,
}

#[derive(Deserialize)]
struct OllamaModelsResponse {
    models: Vec<OllamaModelInfo>,
}

#[derive(Deserialize)]
struct OllamaModelInfo {
    name: String,
}

fn chat_to_ollama(messages: &[ChatMessage]) -> Vec<OllamaMessage> {
    messages.iter().filter(|m| m.role != "system").map(|m| {
        let content = m.content.iter()
            .filter_map(|p| if let ContentPart::Text { text } = p { Some(text.clone()) } else { None })
            .collect::<Vec<_>>()
            .join("\n");
        OllamaMessage { role: m.role.clone(), content }
    }).collect()
}

#[async_trait]
impl AiProvider for OllamaProvider {
    fn id(&self) -> &'static str { "ollama" }
    fn display_name(&self) -> &'static str { "Ollama (Local)" }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            text_input: true,
            image_input: false,
            document_input: false,
            audio_input: false,
            streaming: true,
            system_instructions: true,
            tool_calling: false,
            model_listing: true,
            local_provider: true,
            custom_base_url: true,
        }
    }

    async fn validate_configuration(
        &self,
        config: &ProviderConfiguration,
        _secrets: &SecretService,
    ) -> Result<ValidationResult, ProviderError> {
        let base = Self::base_url(config);
        let resp = reqwest::Client::new()
            .get(format!("{base}/api/tags"))
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => {
                let models = self.list_models(config, _secrets).await.unwrap_or_default();
                Ok(ValidationResult { valid: true, error_message: None, available_models: models })
            }
            Ok(r) => Ok(ValidationResult {
                valid: false,
                error_message: Some(format!("Ollama returned HTTP {}", r.status())),
                available_models: vec![],
            }),
            Err(_) => Ok(ValidationResult {
                valid: false,
                error_message: Some(format!("Cannot connect to Ollama at {base}. Is it running?")),
                available_models: vec![],
            }),
        }
    }

    async fn list_models(
        &self,
        config: &ProviderConfiguration,
        _secrets: &SecretService,
    ) -> Result<Vec<ProviderModel>, ProviderError> {
        let base = Self::base_url(config);
        let resp = reqwest::Client::new()
            .get(format!("{base}/api/tags"))
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
            .map_err(|e| ProviderError::Network { message: format!("Cannot reach Ollama: {e}") })?;

        let status = resp.status();
        if !status.is_success() {
            return Err(ProviderError::ProviderUnavailable {
                message: format!("Ollama returned HTTP {status}"),
            });
        }

        let parsed: OllamaModelsResponse = resp.json().await
            .map_err(|e| ProviderError::Unknown { message: e.to_string(), code: None })?;

        Ok(parsed.models.into_iter()
            .map(|m| ProviderModel { id: m.name.clone(), display_name: m.name, context_window: None, is_preview: false })
            .collect())
    }

    async fn stream_chat(
        &self,
        request: ChatRequest,
        config: &ProviderConfiguration,
        _secrets: &SecretService,
        sink: StreamSink,
        cancellation: CancellationToken,
    ) -> Result<ChatCompletionSummary, ProviderError> {
        let base = Self::base_url(config);
        let request_id = request.request_id.clone();

        let _ = sink.send(ChatStreamEvent::Started { request_id: request_id.clone() }).await;

        let ollama_req = OllamaChatRequest {
            model: request.model.clone(),
            messages: chat_to_ollama(&request.messages),
            stream: true,
            system: request.system_instruction.clone(),
        };

        let resp = self.client
            .post(format!("{base}/api/chat"))
            .json(&ollama_req)
            .send()
            .await
            .map_err(|e| ProviderError::Network { message: format!("Cannot reach Ollama: {e}") })?;

        let status = resp.status();
        if !status.is_success() {
            return Err(ProviderError::ProviderUnavailable {
                message: format!("Ollama error: HTTP {status}"),
            });
        }

        let mut stream = resp.bytes_stream();
        let mut full_content = String::new();
        let mut metadata = ResponseMetadata::default();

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
                            let text = String::from_utf8_lossy(&bytes);
                            for line in text.lines() {
                                if line.is_empty() { continue; }
                                if let Ok(ev) = serde_json::from_str::<OllamaStreamChunk>(line) {
                                    if let Some(msg) = ev.message {
                                        if !msg.content.is_empty() {
                                            full_content.push_str(&msg.content);
                                            let _ = sink.send(ChatStreamEvent::Delta {
                                                request_id: request_id.clone(),
                                                text: msg.content,
                                            }).await;
                                        }
                                    }
                                    if ev.done {
                                        metadata.input_tokens = ev.prompt_eval_count;
                                        metadata.output_tokens = ev.eval_count;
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
}

impl Default for OllamaProvider {
    fn default() -> Self { Self::new() }
}
