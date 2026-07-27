pub mod anthropic;
pub mod gemini;
pub mod ollama;
pub mod openai;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::database::providers::ProviderConfiguration;
use crate::error::{ProviderError, PublicError};
use crate::security::SecretService;

/// Events emitted during streaming
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChatStreamEvent {
    Started {
        #[serde(rename = "requestId")]
        request_id: String,
    },
    Delta {
        #[serde(rename = "requestId")]
        request_id: String,
        text: String,
    },
    Metadata {
        #[serde(rename = "requestId")]
        request_id: String,
        data: ResponseMetadata,
    },
    Completed {
        #[serde(rename = "requestId")]
        request_id: String,
        #[serde(rename = "messageId")]
        message_id: String,
    },
    Cancelled {
        #[serde(rename = "requestId")]
        request_id: String,
    },
    Error {
        #[serde(rename = "requestId")]
        request_id: String,
        error: PublicError,
    },
}

/// Token/usage metadata from the provider
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMetadata {
    pub input_tokens: Option<u32>,
    pub output_tokens: Option<u32>,
    pub model: Option<String>,
    pub finish_reason: Option<String>,
}

/// A single message in a chat request
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: Vec<ContentPart>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ContentPart {
    Text { text: String },
    Image { mime_type: String, data: String }, // base64 data
}

impl ContentPart {
    pub fn text(s: impl Into<String>) -> Self {
        ContentPart::Text { text: s.into() }
    }
}

/// Full chat request sent to a provider
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatRequest {
    pub request_id: String,
    pub conversation_id: String,
    pub messages: Vec<ChatMessage>,
    pub system_instruction: Option<String>,
    pub model: String,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

/// Summary returned after streaming completes
#[derive(Debug, Clone)]
pub struct ChatCompletionSummary {
    pub full_content: String,
    pub metadata: ResponseMetadata,
}

/// Capabilities a provider supports
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub text_input: bool,
    pub image_input: bool,
    pub document_input: bool,
    pub audio_input: bool,
    pub streaming: bool,
    pub system_instructions: bool,
    pub tool_calling: bool,
    pub model_listing: bool,
    pub local_provider: bool,
    pub custom_base_url: bool,
}

/// A model returned from the provider
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModel {
    pub id: String,
    pub display_name: String,
    pub context_window: Option<u32>,
    pub is_preview: bool,
}

/// Result of validating provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationResult {
    pub valid: bool,
    pub error_message: Option<String>,
    pub available_models: Vec<ProviderModel>,
}

pub type StreamSink = mpsc::Sender<ChatStreamEvent>;

/// The core AI provider trait
#[async_trait]
pub trait AiProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn capabilities(&self) -> ProviderCapabilities;

    async fn validate_configuration(
        &self,
        config: &ProviderConfiguration,
        secrets: &SecretService,
    ) -> Result<ValidationResult, ProviderError>;

    async fn list_models(
        &self,
        config: &ProviderConfiguration,
        secrets: &SecretService,
    ) -> Result<Vec<ProviderModel>, ProviderError>;

    async fn stream_chat(
        &self,
        request: ChatRequest,
        config: &ProviderConfiguration,
        secrets: &SecretService,
        sink: StreamSink,
        cancellation: CancellationToken,
    ) -> Result<ChatCompletionSummary, ProviderError>;
}

/// Registry of all available providers
pub struct ProviderRegistry {
    providers: HashMap<String, Arc<dyn AiProvider>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        let mut providers: HashMap<String, Arc<dyn AiProvider>> = HashMap::new();

        let gemini = Arc::new(gemini::GeminiProvider::new());
        providers.insert(gemini.id().to_string(), gemini);

        let openai = Arc::new(openai::OpenAiProvider::new());
        providers.insert(openai.id().to_string(), openai);

        let anthropic = Arc::new(anthropic::AnthropicProvider::new());
        providers.insert(anthropic.id().to_string(), anthropic);

        let ollama = Arc::new(ollama::OllamaProvider::new());
        providers.insert(ollama.id().to_string(), ollama);

        Self { providers }
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn AiProvider>> {
        self.providers.get(id).cloned()
    }

    pub fn list(&self) -> Vec<Arc<dyn AiProvider>> {
        self.providers.values().cloned().collect()
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Build a shared reqwest client (reused across requests)
pub fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("OmniAI/0.1.0")
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .expect("Failed to build HTTP client")
}

/// Log redaction — removes known secret patterns from strings before logging
pub fn redact_for_log(input: &str) -> String {
    use regex::Regex;
    // Match common API key patterns
    let patterns = [
        (r"AIza[A-Za-z0-9_-]{28,}", "AIza[REDACTED]"),
        (r"sk-[A-Za-z0-9]{20,}", "sk-[REDACTED]"),
        (r"xai-[A-Za-z0-9_-]{20,}", "xai-[REDACTED]"),
        (r#""Authorization":\s*"[^"]+""#, r#""Authorization":"[REDACTED]""#),
        (r"Bearer [A-Za-z0-9_\-\.]{10,}", "Bearer [REDACTED]"),
    ];
    let mut result = input.to_string();
    for (pattern, replacement) in &patterns {
        if let Ok(re) = Regex::new(pattern) {
            result = re.replace_all(&result, *replacement).to_string();
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_gemini_key() {
        let input = "Using key AIzaSyTest1234567890123456789012345";
        let redacted = redact_for_log(input);
        assert!(!redacted.contains("AIzaSyTest1234567890123456789012345"));
        assert!(redacted.contains("AIza[REDACTED]"));
    }

    #[test]
    fn test_redact_openai_key() {
        let input = "Authorization: Bearer sk-abcdefghijklmnopqrstu";
        let redacted = redact_for_log(input);
        assert!(!redacted.contains("sk-abcdefghijklmnopqrstu"));
    }

    #[test]
    fn test_redact_preserves_normal_text() {
        let input = "Processing request for conversation abc123";
        let redacted = redact_for_log(input);
        assert_eq!(input, redacted);
    }
}
