//! Phase 6: text embeddings via Gemini's free embedding endpoint.

use anyhow::{anyhow, Context};
use reqwest::Client;
use serde::{Deserialize, Serialize};

const DEFAULT_MODEL: &str = "text-embedding-004";
/// Dimension of `text-embedding-004` output. Exposed for schema validation.
#[allow(dead_code)]
pub const EMBEDDING_DIM: usize = 768;

#[derive(Clone)]
pub struct EmbeddingsClient {
    api_key: Option<String>,
    model: String,
    http: Client,
}

impl EmbeddingsClient {
    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("GEMINI_API_KEY").ok().filter(|s| !s.is_empty()),
            model: std::env::var("GEMINI_EMBEDDING_MODEL")
                .unwrap_or_else(|_| DEFAULT_MODEL.to_string()),
            http: Client::new(),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    pub async fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>> {
        let api_key = self
            .api_key
            .as_ref()
            .ok_or_else(|| anyhow!("GEMINI_API_KEY not set (required for embeddings)"))?;

        let body = EmbedRequest {
            content: EmbedContent {
                parts: vec![EmbedPart { text: text.into() }],
            },
        };

        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:embedContent?key={}",
            self.model, api_key
        );
        let resp = self
            .http
            .post(url)
            .json(&body)
            .send()
            .await
            .context("gemini embed request failed")?;
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("gemini embed http {status}: {raw}"));
        }
        let parsed: EmbedResponse =
            serde_json::from_str(&raw).context("gemini embed response parse error")?;
        Ok(parsed.embedding.values)
    }
}

#[derive(Serialize)]
struct EmbedRequest {
    content: EmbedContent,
}

#[derive(Serialize)]
struct EmbedContent {
    parts: Vec<EmbedPart>,
}

#[derive(Serialize)]
struct EmbedPart {
    text: String,
}

#[derive(Deserialize)]
struct EmbedResponse {
    embedding: EmbedVec,
}

#[derive(Deserialize)]
struct EmbedVec {
    values: Vec<f32>,
}
