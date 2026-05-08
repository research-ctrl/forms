//! Phase 4 + 5: screen text capture and meeting audio capture.

pub mod audio;
pub mod manager;
pub mod transcription;

#[cfg(target_os = "macos")]
pub mod screen_macos;

#[cfg(target_os = "windows")]
pub mod screen_windows;

pub use manager::CaptureManager;

/// Read the current screen and OCR it. Returns the recognized text, which
/// may be empty if no text was found. Implemented per platform.
pub async fn capture_screen_text() -> anyhow::Result<String> {
    #[cfg(target_os = "windows")]
    {
        screen_windows::capture_and_ocr().await
    }
    #[cfg(target_os = "macos")]
    {
        screen_macos::capture_and_ocr().await
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Err(anyhow::anyhow!(
            "screen capture is not implemented on this platform"
        ))
    }
}
