//! Phase 2: backend Supabase client.
//!
//! Used by the capture pipeline (Phase 4 + 5) to write rows directly via
//! PostgREST using the service-role key. The frontend uses `@supabase/supabase-js`
//! for auth + UI queries; this client is for headless writes.

#![allow(dead_code)] // capture pipeline (Phase 4 + 5) will exercise these

use anyhow::{anyhow, Context};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use reqwest::Client;
use serde::Serialize;

#[derive(Clone)]
pub struct SupabaseClient {
    base_url: String,
    service_key: String,
    http: Client,
}

impl SupabaseClient {
    /// Build from env. Returns None if SUPABASE_URL or SUPABASE_SERVICE_KEY is unset.
    pub fn from_env() -> Option<Self> {
        let base_url = std::env::var("SUPABASE_URL").ok()?;
        let service_key = std::env::var("SUPABASE_SERVICE_KEY").ok()?;
        if base_url.is_empty() || service_key.is_empty() {
            return None;
        }
        Some(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            service_key,
            http: Client::new(),
        })
    }

    fn auth_headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let bearer = HeaderValue::from_str(&format!("Bearer {}", self.service_key))
            .expect("service key contains invalid header bytes");
        h.insert(AUTHORIZATION, bearer.clone());
        h.insert(
            "apikey",
            HeaderValue::from_str(&self.service_key)
                .expect("service key contains invalid header bytes"),
        );
        h
    }

    /// Insert a row into `table`. Returns the inserted row's JSON value.
    pub async fn insert<T: Serialize>(&self, table: &str, row: &T) -> anyhow::Result<serde_json::Value> {
        let url = format!("{}/rest/v1/{}", self.base_url, table);
        let mut headers = self.auth_headers();
        headers.insert("Prefer", HeaderValue::from_static("return=representation"));

        let resp = self
            .http
            .post(&url)
            .headers(headers)
            .json(row)
            .send()
            .await
            .context("supabase insert failed")?;
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("supabase insert {table}: http {status}: {raw}"));
        }
        let parsed: serde_json::Value =
            serde_json::from_str(&raw).context("supabase insert response parse error")?;
        Ok(parsed)
    }

    /// Run a free-form PostgREST SELECT against `table` with a query string.
    /// Example: `select("memories", "select=*&user_id=eq.abc")`
    pub async fn select(&self, table: &str, query: &str) -> anyhow::Result<serde_json::Value> {
        let url = format!("{}/rest/v1/{}?{}", self.base_url, table, query);
        let resp = self
            .http
            .get(&url)
            .headers(self.auth_headers())
            .send()
            .await
            .context("supabase select failed")?;
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("supabase select {table}: http {status}: {raw}"));
        }
        let parsed: serde_json::Value =
            serde_json::from_str(&raw).context("supabase select response parse error")?;
        Ok(parsed)
    }

    /// Call a Postgres RPC (database function). Used for pgvector similarity
    /// search in Phase 6.
    pub async fn rpc<T: Serialize>(
        &self,
        function: &str,
        body: &T,
    ) -> anyhow::Result<serde_json::Value> {
        let url = format!("{}/rest/v1/rpc/{}", self.base_url, function);
        let resp = self
            .http
            .post(&url)
            .headers(self.auth_headers())
            .json(body)
            .send()
            .await
            .context("supabase rpc failed")?;
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("supabase rpc {function}: http {status}: {raw}"));
        }
        let parsed: serde_json::Value =
            serde_json::from_str(&raw).context("supabase rpc response parse error")?;
        Ok(parsed)
    }
}
