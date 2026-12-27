use std::io::Cursor;

use image::{imageops::FilterType, DynamicImage, ImageError, ImageFormat};

const MIN_SIDE: u32 = 100;
const MAX_SIDE: u32 = 10_000;
pub const PNG_MEDIA_TYPE: &str = "image/png";

pub struct CoverImage {
    pub bytes: Vec<u8>,
    pub media_type: &'static str,
    pub converted: bool,
}

/// Keeps the original bytes when they already satisfy V1 and V5. Anything
/// decodable but non-compliant (wrong format, a side out of range) is
/// re-encoded as PNG. `None` means a placeholder is needed.
pub fn into_valid_cover(bytes: Vec<u8>) -> Option<CoverImage> {
    let format = image::guess_format(&bytes).ok()?;
    let decoded = image::load_from_memory_with_format(&bytes, format).ok()?;
    match supported_media_type(format) {
        Some(media_type) if sides_in_range(decoded.width(), decoded.height()) => Some(CoverImage {
            bytes,
            media_type,
            converted: false,
        }),
        _ => convert_to_png(decoded),
    }
}

pub fn encode_png(image: &DynamicImage) -> Result<Vec<u8>, ImageError> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.to_rgba8()).write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}

fn supported_media_type(format: ImageFormat) -> Option<&'static str> {
    match format {
        ImageFormat::Jpeg => Some("image/jpeg"),
        ImageFormat::Png => Some(PNG_MEDIA_TYPE),
        ImageFormat::WebP => Some("image/webp"),
        _ => None,
    }
}

fn convert_to_png(decoded: DynamicImage) -> Option<CoverImage> {
    let (width, height) = fit_into_range(decoded.width(), decoded.height())?;
    let resized = if (width, height) == (decoded.width(), decoded.height()) {
        decoded
    } else {
        decoded.resize_exact(width, height, FilterType::Lanczos3)
    };
    Some(CoverImage {
        bytes: encode_png(&resized).ok()?,
        media_type: PNG_MEDIA_TYPE,
        converted: true,
    })
}

/// Scales uniformly so the longest side fits, or the shortest side reaches
/// the minimum. Extreme aspect ratios cannot satisfy both, so they give `None`.
fn fit_into_range(width: u32, height: u32) -> Option<(u32, u32)> {
    let longest = width.max(height);
    let shortest = width.min(height);
    let scale = if longest > MAX_SIDE {
        f64::from(MAX_SIDE) / f64::from(longest)
    } else if shortest < MIN_SIDE {
        f64::from(MIN_SIDE) / f64::from(shortest)
    } else {
        1.0
    };
    let scaled = (
        (f64::from(width) * scale).round() as u32,
        (f64::from(height) * scale).round() as u32,
    );
    sides_in_range(scaled.0, scaled.1).then_some(scaled)
}

fn sides_in_range(width: u32, height: u32) -> bool {
    (MIN_SIDE..=MAX_SIDE).contains(&width) && (MIN_SIDE..=MAX_SIDE).contains(&height)
}