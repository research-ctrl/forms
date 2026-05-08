use async_trait::async_trait;

use super::types::{ChatRequest, ChatResponse};

#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Human-readable provider id (e.g. "gemini", "openai").
    fn id(&self) -> &'static str;

    /// Whether the provider has the credentials it needs to be callable.
    fn is_configured(&self) -> bool;

    /// Run a non-streaming completion.
    async fn complete(&self, req: &ChatRequest) -> anyhow::Result<ChatResponse>;
}
