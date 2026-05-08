use anyhow::anyhow;
use async_trait::async_trait;
use reqwest::Client;

use super::openai_compat;
use crate::llm::provider::LlmProvider;
use crate::llm::types::{ChatRequest, ChatResponse};

const ENDPOINT: &str = "https://api.cerebras.ai/v1/chat/completions";
const DEFAULT_MODEL: &str = "llama-3.3-70b";

pub struct CerebrasProvider {
    api_key: Option<String>,
    model: String,
    http: Client,
}

impl CerebrasProvider {
    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("CEREBRAS_API_KEY")
                .ok()
                .filter(|s| !s.is_empty()),
            model: std::env::var("CEREBRAS_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string()),
            http: Client::new(),
        }
    }
}

#[async_trait]
impl LlmProvider for CerebrasProvider {
    fn id(&self) -> &'static str {
        "cerebras"
    }

    fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    async fn complete(&self, req: &ChatRequest) -> anyhow::Result<ChatResponse> {
        let api_key = self
            .api_key
            .as_ref()
            .ok_or_else(|| anyhow!("CEREBRAS_API_KEY not set"))?;
        let content =
            openai_compat::complete(&self.http, ENDPOINT, &self.model, api_key, req).await?;
        Ok(ChatResponse {
            content,
            provider: self.id().to_string(),
            model: self.model.clone(),
        })
    }
}
