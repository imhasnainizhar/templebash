//! PNG, JPEG, WebP, GIF (its first frame) and BMP.

use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageError as Decoding, ImageReader, Limits, RgbaImage};

use crate::ImageError;

const MAX_SIDE: u32 = 16_384;
const MAX_PIXELS: u64 = 40_000_000;
const MAX_ALLOC: u64 = 256 * 1024 * 1024;
/// Larger pictures are scaled down to this before they are worked on.
pub(crate) const WORK_SIDE: u32 = 1024;

fn say(error: Decoding) -> ImageError {
    match error {
        Decoding::Limits(_) => ImageError::PictureTooLarge,
        Decoding::Unsupported(_) => ImageError::Unknown,
        other => ImageError::Damaged(other.to_string()),
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<RgbaImage, ImageError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| ImageError::Damaged(e.to_string()))?;
    if reader.format().is_none() {
        return Err(ImageError::Unknown);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(say)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS || decoder.total_bytes() > MAX_ALLOC {
        return Err(ImageError::PictureTooLarge);
    }
    // Phone photos say which way is up.
    let orientation = decoder.orientation().map_err(say)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(say)?;
    picture.apply_orientation(orientation);
    if picture.width().max(picture.height()) > WORK_SIDE {
        picture = picture.thumbnail(WORK_SIDE, WORK_SIDE);
    }
    Ok(picture.into_rgba8())
}
