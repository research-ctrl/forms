//! Phase 4: macOS screen text capture (stub).
//!
//! TODO: real implementation should:
//!   1. Take a screenshot of the active display via `CGWindowListCreateImage`
//!      (CoreGraphics) or `SCStream` (ScreenCaptureKit, macOS 12.3+).
//!   2. Wrap the CGImage in a `VNImageRequestHandler` (Vision).
//!   3. Run `VNRecognizeTextRequest`, accumulate `VNRecognizedTextObservation`
//!      strings.
//!
//! Implement via `objc2` + `objc2-foundation` (already in Cargo.toml) plus
//! the Vision and CoreGraphics framework wrappers.
//!
//! macOS also requires the user to grant the app "Screen Recording" permission
//! in System Settings → Privacy & Security; we'll prompt for that in Phase 8.

pub async fn capture_and_ocr() -> anyhow::Result<String> {
    Err(anyhow::anyhow!(
        "macOS screen OCR not yet implemented \u{2014} see screen_macos.rs TODO"
    ))
}
