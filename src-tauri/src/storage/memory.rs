//! Phase 6: memory store backed by Supabase Postgres + pgvector.

use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::supabase::SupabaseClient;
use crate::llm::EmbeddingsClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryRow {
    /// Free-form text content of the memory (e.g. an OCR snippet, a transcript chunk).
    pub content: String,
    /// `"screen"`, `"audio"`, or `"manual"`.
    pub source: String,
    /// Arbitrary metadata blob (e.g. window title, app name, timestamps).
    #[serde(default)]
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryHit {
    pub id: String,
    pub content: String,
    pub source: String,
    pub similarity: f32,
}

#[derive(Clone)]
pub struct MemoryStore {
    embeddings: EmbeddingsClient,
    supabase: Option<SupabaseClient>,
}

impl MemoryStore {
    pub fn new(embeddings: EmbeddingsClient, supabase: Option<SupabaseClient>) -> Self {
        Self { embeddings, supabase }
    }

    pub fn from_env() -> Self {
        Self::new(EmbeddingsClient::from_env(), SupabaseClient::from_env())
    }

    pub fn is_configured(&self) -> bool {
        self.embeddings.is_configured() && self.supabase.is_some()
    }

    /// Embed and insert a memory row for the given user.
    pub async fn index(&self, user_id: &str, mem: &MemoryRow) -> anyhow::Result<()> {
        let supabase = self
            .supabase
            .as_ref()
            .ok_or_else(|| anyhow!("Supabase not configured"))?;

        let embedding = self.embeddings.embed(&mem.content).await?;

        let row = json!({
            "user_id": user_id,
            "content": mem.content,
            "source": mem.source,
            "metadata": mem.metadata,
            "embedding": embedding,
        });
        supabase
            .insert("memories", &row)
            .await
            .context("memory insert failed")?;
        Ok(())
    }

    /// Embed a query and return the top `limit` similar memories above `threshold`.
    pub async fn search(
        &self,
        user_id: &str,
        query: &str,
        threshold: f32,
        limit: u32,
    ) -> anyhow::Result<Vec<MemoryHit>> {
        let supabase = self
            .supabase
            .as_ref()
            .ok_or_else(|| anyhow!("Supabase not configured"))?;

        let embedding = self.embeddings.embed(query).await?;

        let body = json!({
            "query_embedding": embedding,
            "match_threshold": threshold,
            "match_count": limit,
            "for_user_id": user_id,
        });

        let raw = supabase
            .rpc("match_memories", &body)
            .await
            .context("memory search rpc failed")?;

        let hits: Vec<MemoryHit> =
            serde_json::from_value(raw).context("match_memories response parse error")?;
        Ok(hits)
    }
}
