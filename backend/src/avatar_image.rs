//! Resize and re-encode profile avatars to save database space.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader};

use crate::error::{AppError, AppResult};

/// Longest edge after resize (keeps aspect ratio).
const AVATAR_MAX_EDGE: u32 = 512;
/// Reject decompression bombs before full decode (B21).
const AVATAR_MAX_DECODE_EDGE: u32 = 4096;
const AVATAR_MAX_PIXELS: u64 = 16_000_000;
/// JPEG quality (1–100); good balance of size and visual quality for small avatars.
const AVATAR_JPEG_QUALITY: u8 = 82;

fn read_dimensions(raw: &[u8]) -> AppResult<(u32, u32)> {
    let reader = ImageReader::new(Cursor::new(raw))
        .with_guessed_format()
        .map_err(|e| {
            AppError::Validation(format!(
                "Bild konnte nicht gelesen werden (JPEG, PNG, WebP oder GIF): {e}"
            ))
        })?;
    let decoder = reader.into_decoder().map_err(|e| {
        AppError::Validation(format!(
            "Bild konnte nicht gelesen werden (JPEG, PNG, WebP oder GIF): {e}"
        ))
    })?;
    Ok(decoder.dimensions())
}

/// Decode uploaded image, scale down if needed, encode as JPEG.
pub fn normalize_avatar_image(raw: &[u8]) -> AppResult<(Vec<u8>, &'static str)> {
    if raw.is_empty() {
        return Err(AppError::Validation("Leere Datei.".to_string()));
    }

    let (width, height) = read_dimensions(raw)?;
    if width > AVATAR_MAX_DECODE_EDGE || height > AVATAR_MAX_DECODE_EDGE {
        return Err(AppError::Validation(format!(
            "Bildaufloesung zu gross (max. {AVATAR_MAX_DECODE_EDGE} px pro Kante)."
        )));
    }
    let pixels = u64::from(width) * u64::from(height);
    if pixels > AVATAR_MAX_PIXELS {
        return Err(AppError::Validation("Bild hat zu viele Pixel.".to_string()));
    }

    let img = image::load_from_memory(raw).map_err(|e| {
        AppError::Validation(format!(
            "Bild konnte nicht gelesen werden (JPEG, PNG, WebP oder GIF): {e}"
        ))
    })?;

    let img = img.thumbnail(AVATAR_MAX_EDGE, AVATAR_MAX_EDGE);
    let rgb = img.to_rgb8();

    let mut out = Vec::new();
    let enc = JpegEncoder::new_with_quality(&mut out, AVATAR_JPEG_QUALITY);
    enc.write_image(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        ExtendedColorType::Rgb8,
    )
    .map_err(|e| AppError::Internal(format!("JPEG-Kodierung: {e}")))?;

    Ok((out, "image/jpeg"))
}
