//! Phase 2: Supabase (Postgres + pgvector) and Cloudflare R2 wiring.
//! Phase 6: vector memory store on top of Supabase + embeddings.

#![allow(unused_imports)]

pub mod memory;
pub mod r2;
pub mod supabase;

pub use memory::{MemoryHit, MemoryRow, MemoryStore};
pub use r2::R2Client;
pub use supabase::SupabaseClient;
