//! Phase 4: Windows screen text capture via GDI BitBlt + Windows.Media.Ocr.

#![cfg(target_os = "windows")]

use anyhow::{anyhow, Context};
use windows::core::Interface;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{Buffer, IBuffer};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    SRCCOPY,
};
use windows::Win32::System::WinRT::IBufferByteAccess;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// Take a screenshot of the primary monitor and run Windows.Media.Ocr on it.
/// Returns the recognized text. Empty string is allowed (no text on screen).
pub async fn capture_and_ocr() -> anyhow::Result<String> {
    // GDI capture and OCR are blocking; run on the blocking pool so we don't
    // stall the tokio runtime. `RecognizeAsync().get()` in particular waits
    // ~hundreds of ms for the OCR to complete.
    tokio::task::spawn_blocking(|| -> anyhow::Result<String> {
        let (width, height, bgra) = unsafe { capture_screen_bgra() }?;
        let bitmap = bgra_to_software_bitmap(width, height, &bgra)?;
        ocr_software_bitmap(&bitmap)
    })
    .await
    .map_err(|e| anyhow!("OCR blocking task panicked: {e}"))?
}

/// Grab the primary screen as a BGRA byte buffer (top-down, 32 bpp).
unsafe fn capture_screen_bgra() -> anyhow::Result<(i32, i32, Vec<u8>)> {
    let width = GetSystemMetrics(SM_CXSCREEN);
    let height = GetSystemMetrics(SM_CYSCREEN);
    if width <= 0 || height <= 0 {
        return Err(anyhow!("invalid screen dimensions {width}x{height}"));
    }

    let screen_dc: HDC = GetDC(Some(HWND::default()));
    if screen_dc.is_invalid() {
        return Err(anyhow!("GetDC failed"));
    }

    let mem_dc = CreateCompatibleDC(Some(screen_dc));
    if mem_dc.is_invalid() {
        let _ = ReleaseDC(Some(HWND::default()), screen_dc);
        return Err(anyhow!("CreateCompatibleDC failed"));
    }

    let bitmap: HBITMAP = CreateCompatibleBitmap(screen_dc, width, height);
    if bitmap.is_invalid() {
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(Some(HWND::default()), screen_dc);
        return Err(anyhow!("CreateCompatibleBitmap failed"));
    }

    let prev = SelectObject(mem_dc, bitmap.into());

    let blt_ok = BitBlt(mem_dc, 0, 0, width, height, Some(screen_dc), 0, 0, SRCCOPY).is_ok();
    if !blt_ok {
        SelectObject(mem_dc, prev);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(Some(HWND::default()), screen_dc);
        return Err(anyhow!("BitBlt failed"));
    }

    let mut bmp_info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // negative = top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
    let lines = GetDIBits(
        mem_dc,
        bitmap,
        0,
        height as u32,
        Some(pixels.as_mut_ptr() as *mut _),
        &mut bmp_info,
        DIB_RGB_COLORS,
    );

    SelectObject(mem_dc, prev);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(mem_dc);
    let _ = ReleaseDC(Some(HWND::default()), screen_dc);

    if lines == 0 {
        return Err(anyhow!("GetDIBits returned 0 lines"));
    }

    Ok((width, height, pixels))
}

/// Wrap a BGRA byte slice in a `SoftwareBitmap` for Windows.Media.Ocr.
fn bgra_to_software_bitmap(
    width: i32,
    height: i32,
    bgra: &[u8],
) -> anyhow::Result<SoftwareBitmap> {
    // The OCR engine accepts Bgra8 / Premultiplied alpha. Our pixels from
    // GDI have garbage in the alpha channel, but the OCR pipeline only reads
    // color channels, so this works fine.
    let bitmap = SoftwareBitmap::CreateWithAlpha(
        BitmapPixelFormat::Bgra8,
        width,
        height,
        BitmapAlphaMode::Premultiplied,
    )
    .context("SoftwareBitmap::CreateWithAlpha failed")?;

    let buffer: Buffer = Buffer::Create(bgra.len() as u32)?;
    let ibuffer: IBuffer = buffer.cast()?;
    ibuffer.SetLength(bgra.len() as u32)?;

    // Copy BGRA bytes into the IBuffer's underlying memory via the COM
    // IBufferByteAccess interface.
    let access: IBufferByteAccess = ibuffer.cast()?;
    unsafe {
        let ptr: *mut u8 = access.Buffer()?;
        if ptr.is_null() {
            return Err(anyhow!("IBufferByteAccess returned null pointer"));
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), ptr, bgra.len());
    }

    bitmap.CopyFromBuffer(&ibuffer)?;
    Ok(bitmap)
}

/// Run Windows.Media.Ocr against a `SoftwareBitmap` and return the joined text.
fn ocr_software_bitmap(bitmap: &SoftwareBitmap) -> anyhow::Result<String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().context(
        "OcrEngine::TryCreateFromUserProfileLanguages failed (no OCR language pack installed?)",
    )?;
    let result = engine
        .RecognizeAsync(bitmap)?
        .get()
        .context("OCR RecognizeAsync wait failed")?;
    let text = result.Text()?;
    Ok(text.to_string_lossy())
}
