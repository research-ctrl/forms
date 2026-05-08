use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::capture::audio::{probe_default_input, AudioDeviceInfo, AudioRecorder};
use crate::capture::CaptureManager;
use crate::llm::{ChatRequest, ChatResponse, LlmRouter, Message};
use crate::storage::{MemoryHit, MemoryRow, MemoryStore};

#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

#[derive(Serialize)]
pub struct AppStatus {
    pub llm_providers: Vec<String>,
    pub memory_configured: bool,
    pub capture_running: bool,
    pub capture_paused: bool,
    pub recording: bool,
}

/// One-shot status check used by the Settings page and tray.
#[tauri::command]
pub async fn app_status(
    router: State<'_, Arc<LlmRouter>>,
    memory: State<'_, Arc<MemoryStore>>,
    capture: State<'_, Arc<CaptureManager>>,
    audio: State<'_, Arc<AudioRecorder>>,
) -> Result<AppStatus, String> {
    Ok(AppStatus {
        llm_providers: router
            .configured_ids()
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
        memory_configured: memory.is_configured(),
        capture_running: capture.is_running().await,
        capture_paused: capture.is_paused().await,
        recording: audio.is_recording(),
    })
}

#[tauri::command]
pub fn llm_configured_providers(router: State<'_, Arc<LlmRouter>>) -> Vec<String> {
    router
        .configured_ids()
        .into_iter()
        .map(|s| s.to_string())
        .collect()
}

#[tauri::command]
pub fn memory_configured(store: State<'_, Arc<MemoryStore>>) -> bool {
    store.is_configured()
}

#[tauri::command]
pub async fn chat_complete(
    messages: Vec<Message>,
    system_prompt: Option<String>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    router: State<'_, Arc<LlmRouter>>,
) -> Result<ChatResponse, String> {
    let req = ChatRequest {
        messages,
        system_prompt,
        temperature,
        max_tokens,
    };
    router.complete(&req).await.map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn index_memory(
    user_id: String,
    memory: MemoryRow,
    store: State<'_, Arc<MemoryStore>>,
) -> Result<(), String> {
    store
        .index(&user_id, &memory)
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn search_memory(
    user_id: String,
    query: String,
    threshold: Option<f32>,
    limit: Option<u32>,
    store: State<'_, Arc<MemoryStore>>,
) -> Result<Vec<MemoryHit>, String> {
    store
        .search(
            &user_id,
            &query,
            threshold.unwrap_or(0.5),
            limit.unwrap_or(5),
        )
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn capture_start(
    user_id: String,
    interval_secs: Option<u64>,
    capture: State<'_, Arc<CaptureManager>>,
    memory: State<'_, Arc<MemoryStore>>,
) -> Result<(), String> {
    capture
        .start(user_id, Arc::clone(&memory), interval_secs)
        .await;
    Ok(())
}

#[tauri::command]
pub async fn capture_stop(capture: State<'_, Arc<CaptureManager>>) -> Result<(), String> {
    capture.stop().await;
    Ok(())
}

#[tauri::command]
pub async fn capture_set_paused(
    paused: bool,
    capture: State<'_, Arc<CaptureManager>>,
) -> Result<(), String> {
    capture.set_paused(paused).await;
    Ok(())
}

#[tauri::command]
pub fn audio_probe() -> AudioDeviceInfo {
    probe_default_input()
}

#[tauri::command]
pub async fn recording_start(
    meeting_id: String,
    audio: State<'_, Arc<AudioRecorder>>,
) -> Result<(), String> {
    audio
        .start(&meeting_id)
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn recording_stop(audio: State<'_, Arc<AudioRecorder>>) -> Result<String, String> {
    audio.stop().await.map_err(|e| format!("{e:#}"))
}
