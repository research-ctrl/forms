//! Shared transport for OpenAI-compatible chat completion endpoints.
//! Used by OpenAI, OpenRouter, Cerebras, and Groq.

use anyhow::{anyhow, Context};
use reqwest::header::{HeaderMap, AUTHORIZATION, CONTENT_TYPE};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::llm::types::{ChatRequest, Message, Role};

#[derive(Serialize)]
struct OaMessage {
    role: &'static str,
    content: String,
}

#[derive(Serialize)]
struct OaRequest {
    model: String,
    messages: Vec<OaMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

#[derive(Deserialize)]
struct OaResponse {
    choices: Vec<OaChoice>,
}

#[derive(Deserialize)]
struct OaChoice {
    message: OaResponseMessage,
}

#[derive(Deserialize)]
struct OaResponseMessage {
    #[serde(default)]
    content: String,
}

fn map_role(role: Role) -> &'static str {
    match role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

fn build_messages(req: &ChatRequest) -> Vec<OaMessage> {
    let mut out = Vec::with_capacity(req.messages.len() + 1);
    if let Some(sys) = &req.system_prompt {
        if !sys.is_empty() {
            out.push(OaMessage {
                role: "system",
                content: sys.clone(),
            });
        }
    }
    for Message { role, content } in &req.messages {
        out.push(OaMessage {
            role: map_role(*role),
            content: content.clone(),
        });
    }
    out
}

/// Run a chat completion against an OpenAI-compatible endpoint.
/// Returns the assistant's reply text.
pub async fn complete(
    http: &Client,
    endpoint: &str,
    model: &str,
    api_key: &str,
    req: &ChatRequest,
) -> anyhow::Result<String> {
    let body = OaRequest {
        model: model.to_string(),
        messages: build_messages(req),
        temperature: req.temperature,
        max_tokens: req.max_tokens,
    };

    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, "application/json".parse().unwrap());
    headers.insert(
        AUTHORIZATION,
        format!("Bearer {api_key}").parse().unwrap(),
    );

    let resp = http
        .post(endpoint)
        .headers(headers)
        .json(&body)
        .send()
        .await
        .context("openai-compat request failed")?;

    let status = resp.status();
    let raw = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(anyhow!("openai-compat http {status}: {raw}"));
    }

    let parsed: OaResponse =
        serde_json::from_str(&raw).context("openai-compat response parse error")?;
    let content = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .ok_or_else(|| anyhow!("openai-compat returned no choices"))?;
    Ok(content)
}
