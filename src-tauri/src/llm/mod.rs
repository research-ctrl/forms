//! Phase 3: LLM router with provider fallback chain.
//! Phase 6: embeddings client (in `embeddings`).

#![allow(unused_imports)]

pub mod embeddings;
pub mod provider;
pub mod providers;
pub mod router;
pub mod types;

pub use embeddings::{EmbeddingsClient, EMBEDDING_DIM};
pub use provider::LlmProvider;
pub use router::LlmRouter;
pub use types::{ChatRequest, ChatResponse, Message, Role};
