//! Turns the user's images into text art (BH-start-07). Files are untrusted: sizes are capped,
//! nothing outside the given bytes is read, and every failure is an [`ImageError`].

mod draw;
mod raster;
mod svg;

use std::panic;

use image::RgbaImage;
use tb_core::art::{MAX_PICTURE_WIDTH, MIN_PICTURE_WIDTH, TextArt};
use thiserror::Error;

/// The largest image file that is read.
pub const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
/// The largest SVG file that is read.
pub const MAX_SVG_BYTES: usize = 2 * 1024 * 1024;
/// The widest piece that is made, in cells.
pub const MAX_WIDTH: u16 = MAX_PICTURE_WIDTH;
pub const MIN_WIDTH: u16 = MIN_PICTURE_WIDTH;
/// The tallest piece that is made. A taller picture is made narrower.
pub const MAX_ROWS: u16 = 40;

/// The characters a picture is drawn with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Style {
    /// ` .:-=+*#%@`
    #[default]
    Symbols,
    /// ` ░▒▓█`
    Blocks,
    Braille,
}

/// Which theme colours the characters take.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Paint {
    /// The theme colour nearest to each part of the picture.
    #[default]
    Theme,
    Accent,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Cells across, [`MIN_WIDTH`] to [`MAX_WIDTH`].
    pub width: u16,
    pub style: Style,
    /// The piece is drawn on a light background, so dark parts get the dense characters.
    pub light_background: bool,
    /// Swaps which parts are dense.
    pub invert: bool,
    /// Percent; 100 leaves the picture as it is.
    pub contrast: u16,
    /// Percent; parts fainter than this stay blank.
    pub threshold: u8,
    pub paint: Paint,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            width: 60,
            style: Style::Symbols,
            light_background: false,
            invert: false,
            contrast: 100,
            threshold: 10,
            paint: Paint::Theme,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImageError {
    #[error("the file is larger than {0} MB")]
    FileTooLarge(usize),
    #[error("it is not an SVG, PNG, JPEG, WebP, GIF or BMP image")]
    Unknown,
    #[error("the picture is too large")]
    PictureTooLarge,
    #[error("the image is damaged or cut short: {0}")]
    Damaged(String),
    #[error("the SVG cannot be read: {0}")]
    Svg(String),
    #[error("the SVG refers to a file or address outside itself")]
    Outside,
    #[error("the SVG is too complex: {0}")]
    TooComplex(&'static str),
    #[error("there is nothing to draw in it at these settings")]
    Blank,
}

/// The picture as pixels, no side longer than a few times the widest piece needs.
fn load(bytes: &[u8]) -> Result<RgbaImage, ImageError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ImageError::FileTooLarge(MAX_FILE_BYTES / (1024 * 1024)));
    }
    if svg::looks_like(bytes) {
        svg::render(bytes)
    } else {
        raster::decode(bytes)
    }
}

/// The picture as text art: the piece of `options.width` first, then the smaller versions it falls
/// back to where it does not fit (BR-start-09). The first is `id`, the others `id.large` and
/// `id.small`.
pub fn convert(
    bytes: &[u8],
    id: &str,
    name: &str,
    options: &Options,
) -> Result<Vec<TextArt>, ImageError> {
    // A decoder that panics on a crafted file must not take the program with it.
    panic::catch_unwind(|| draw::pieces(load(bytes)?, id, name, options))
        .unwrap_or_else(|_| Err(ImageError::Damaged("it cannot be decoded".into())))
}
