use anyhow::{anyhow, Context};
use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::llm::provider::LlmProvider;
use crate::llm::types::{ChatRequest, ChatResponse, Message, Role};

const ENDPOINT: &str = "https://api.anthropic.com/v1/messages";
const DEFAULT_MODEL: &str = "claude-haiku-4-5";
const ANTHROPIC_VERSION: &str = "2023-06-01";

pub struct AnthropicProvider {
    api_key: Option<String>,
    model: String,
    http: Client,
}

impl AnthropicProvider {
    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("ANTHROPIC_API_KEY")
                .ok()
                .filter(|s| !s.is_empty()),
            model: std::env::var("ANTHROPIC_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string()),
            http: Client::new(),
        }
    }
}

#[derive(Serialize)]
struct AnthMessage {
    role: &'static str,
    content: String,
}

#[derive(Serialize)]
struct AnthRequest {
    model: String,
    max_tokens: u32,
    messages: Vec<AnthMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

#[derive(Deserialize)]
struct AnthResponse {
    content: Vec<AnthContentBlock>,
}

#[derive(Deserialize)]
struct AnthContentBlock {
    #[serde(default, rename = "type")]
    block_type: String,
    #[serde(default)]
    text: String,
}

#[async_trait]
impl LlmProvider for AnthropicProvider {
    fn id(&self) -> &'static str {
        "anthropic"
    }

    fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    async fn complete(&self, req: &ChatRequest) -> anyhow::Result<ChatResponse> {
        let api_key = self
            .api_key
            .as_ref()
            .ok_or_else(|| anyhow!("ANTHROPIC_API_KEY not set"))?;

        // Anthropic's `messages` array accepts only `user` and `assistant`.
        // System prompt goes in a top-level `system` field. We collapse leading
        // system messages into that field.
        let mut system: Option<String> = req.system_prompt.clone();
        let mut messages = Vec::with_capacity(req.messages.len());
        for Message { role, content } in &req.messages {
            match role {
                Role::System => {
                    let s = system.unwrap_or_default();
                    let combined = if s.is_empty() {
                        content.clone()
                    } else {
                        format!("{s}\n\n{content}")
                    };
                    system = Some(combined);
                }
                Role::User => messages.push(AnthMessage {
                    role: "user",
                    content: content.clone(),
                }),
                Role::Assistant => messages.push(AnthMessage {
                    role: "assistant",
                    content: content.clone(),
                }),
            }
        }

        let body = AnthRequest {
            model: self.model.clone(),
            max_tokens: req.max_tokens.unwrap_or(1024),
            messages,
            system,
            temperature: req.temperature,
        };

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert("x-api-key", HeaderValue::from_str(api_key)?);
        headers.insert(
            "anthropic-version",
            HeaderValue::from_static(ANTHROPIC_VERSION),
        );

        let resp = self
            .http
            .post(ENDPOINT)
            .headers(headers)
            .json(&body)
            .send()
            .await
            .context("anthropic request failed")?;
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("anthropic http {status}: {raw}"));
        }
        let parsed: AnthResponse =
            serde_json::from_str(&raw).context("anthropic response parse error")?;

        let text = parsed
            .content
            .into_iter()
            .filter(|b| b.block_type == "text")
            .map(|b| b.text)
            .collect::<Vec<_>>()
            .join("");
        if text.is_empty() {
            return Err(anyhow!("anthropic returned no text content"));
        }
        Ok(ChatResponse {
            content: text,
            provider: self.id().to_string(),
            model: self.model.clone(),
        })
    }
}
