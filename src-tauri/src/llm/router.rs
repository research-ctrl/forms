//! LLM provider fallback router.
//! Default order: Groq → Gemini → Cerebras → OpenRouter → Anthropic → OpenAI.

use std::sync::Arc;

use anyhow::anyhow;

use super::provider::LlmProvider;
use super::providers::{
    AnthropicProvider, CerebrasProvider, GeminiProvider, GroqProvider, OpenAiProvider,
    OpenRouterProvider,
};
use super::types::{ChatRequest, ChatResponse};

pub struct LlmRouter {
    providers: Vec<Arc<dyn LlmProvider>>,
}

impl LlmRouter {
    /// Build a router from environment variables. Providers without a key
    /// are still constructed but will be skipped at call time.
    pub fn from_env() -> Self {
        let providers: Vec<Arc<dyn LlmProvider>> = vec![
            Arc::new(GroqProvider::from_env()),
            Arc::new(GeminiProvider::from_env()),
            Arc::new(CerebrasProvider::from_env()),
            Arc::new(OpenRouterProvider::from_env()),
            Arc::new(AnthropicProvider::from_env()),
            Arc::new(OpenAiProvider::from_env()),
        ];
        Self { providers }
    }

    /// IDs of providers that have credentials configured, in fallback order.
    pub fn configured_ids(&self) -> Vec<&'static str> {
        self.providers
            .iter()
            .filter(|p| p.is_configured())
            .map(|p| p.id())
            .collect()
    }

    /// Run a completion through the fallback chain. Returns the first
    /// successful response, or an aggregate error if every configured
    /// provider failed.
    pub async fn complete(&self, req: &ChatRequest) -> anyhow::Result<ChatResponse> {
        let mut errors: Vec<String> = Vec::new();
        let mut tried_any = false;

        for provider in &self.providers {
            if !provider.is_configured() {
                continue;
            }
            tried_any = true;
            match provider.complete(req).await {
                Ok(resp) => return Ok(resp),
                Err(err) => {
                    errors.push(format!("{}: {err}", provider.id()));
                    // try next
                }
            }
        }

        if !tried_any {
            return Err(anyhow!(
                "no LLM provider is configured. Set at least one of GEMINI_API_KEY, \
                 CEREBRAS_API_KEY, GROQ_API_KEY, OPENROUTER_API_KEY, ANTHROPIC_API_KEY, \
                 or OPENAI_API_KEY in .env"
            ));
        }

        Err(anyhow!(
            "all configured LLM providers failed:\n  {}",
            errors.join("\n  ")
        ))
    }
}
