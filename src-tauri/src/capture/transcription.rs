//! Phase 5: speech-to-text via Groq's Whisper-large-v3 endpoint.
//!
//! Groq has an OpenAI-compatible `audio/transcriptions` endpoint that runs
//! Whisper-large-v3 at very high speed (~300x realtime). We pick it as the
//! default transcription provider; it shares the GROQ_API_KEY the chat
//! router already uses.

use anyhow::{anyhow, Context};
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use serde::Deserialize;

const ENDPOINT: &str = "https://api.groq.com/openai/v1/audio/transcriptions";
const DEFAULT_MODEL: &str = "whisper-large-v3";

#[derive(Clone)]
pub struct GroqTranscriber {
    api_key: Option<String>,
    model: String,
    http: Client,
}

impl GroqTranscriber {
    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("GROQ_API_KEY").ok().filter(|s| !s.is_empty()),
            model: std::env::var("GROQ_TRANSCRIBE_MODEL")
                .unwrap_or_else(|_| DEFAULT_MODEL.to_string()),
            http: Client::new(),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    /// Transcribe a WAV byte buffer. Returns the recognized text.
    pub async fn transcribe_wav(&self, wav: Vec<u8>, filename: &str) -> anyhow::Result<String> {
        let api_key = self
            .api_key
            .as_ref()
            .ok_or_else(|| anyhow!("GROQ_API_KEY not set (required for transcription)"))?;

        let part = Part::bytes(wav)
            .file_name(filename.to_string())
            .mime_str("audio/wav")?;

        let form = Form::new()
            .part("file", part)
            .text("model", self.model.clone())
            .text("response_format", "json");

        let resp = self
            .http
            .post(ENDPOINT)
            .bearer_auth(api_key)
            .multipart(form)
            .send()
            .await
            .context("groq transcribe request failed")?;
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("groq transcribe http {status}: {raw}"));
        }
        let parsed: Response =
            serde_json::from_str(&raw).context("groq transcribe response parse error")?;
        Ok(parsed.text)
    }
}

#[derive(Deserialize)]
struct Response {
    text: String,
}
