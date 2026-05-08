//! Phase 4: cross-platform screen-capture loop.
//!
//! The manager owns a single optional background task. `start()` spawns a
//! tokio task that periodically captures + OCRs the primary screen and
//! indexes the recognized text into the memory store. `stop()` cancels it.
//!
//! Platform-specific OCR lives in `screen_windows` / `screen_macos`.

use std::sync::Arc;

use serde_json::json;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio::time::{sleep, Duration};

use super::capture_screen_text;
use crate::storage::{MemoryRow, MemoryStore};

const DEFAULT_INTERVAL_SECS: u64 = 30;

#[derive(Default)]
pub struct CaptureManager {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    handle: Option<JoinHandle<()>>,
    paused: bool,
}

impl CaptureManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn is_running(&self) -> bool {
        let g = self.inner.lock().await;
        g.handle.as_ref().is_some_and(|h| !h.is_finished())
    }

    pub async fn is_paused(&self) -> bool {
        let g = self.inner.lock().await;
        g.paused
    }

    pub async fn set_paused(&self, paused: bool) {
        let mut g = self.inner.lock().await;
        g.paused = paused;
    }

    /// Start the capture loop for the given user. If a loop is already
    /// running it's stopped first.
    pub async fn start(
        self: &Arc<Self>,
        user_id: String,
        memory: Arc<MemoryStore>,
        interval_secs: Option<u64>,
    ) {
        self.stop().await;

        let interval = Duration::from_secs(interval_secs.unwrap_or(DEFAULT_INTERVAL_SECS));
        let me = Arc::clone(self);
        let handle = tokio::spawn(async move {
            // Track the previous OCR snapshot so we don't index duplicates.
            let mut last: Option<String> = None;
            loop {
                if me.is_paused().await {
                    sleep(interval).await;
                    continue;
                }

                match capture_screen_text().await {
                    Ok(text) => {
                        let trimmed = text.trim().to_string();
                        if !trimmed.is_empty() && Some(&trimmed) != last.as_ref() {
                            let row = MemoryRow {
                                content: trimmed.clone(),
                                source: "screen".into(),
                                metadata: json!({
                                    "captured_at": chrono::Utc::now().to_rfc3339(),
                                }),
                            };
                            if let Err(e) = memory.index(&user_id, &row).await {
                                eprintln!("[capture] memory.index failed: {e:#}");
                            }
                            last = Some(trimmed);
                        }
                    }
                    Err(e) => {
                        eprintln!("[capture] capture_screen_text failed: {e:#}");
                    }
                }

                sleep(interval).await;
            }
        });

        let mut g = self.inner.lock().await;
        g.handle = Some(handle);
        g.paused = false;
    }

    pub async fn stop(&self) {
        let mut g = self.inner.lock().await;
        if let Some(h) = g.handle.take() {
            h.abort();
        }
        g.paused = false;
    }
}
