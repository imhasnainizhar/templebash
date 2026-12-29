//! SVG, without scripts, text, embedded pictures or anything outside the file.
//!
//! The work an SVG can ask for is far larger than the file, so it is bounded before it is parsed
//! into shapes (elements, nesting, copies made by `use`) and before it is drawn.

mod check;
mod css;

use image::RgbaImage;
use resvg::tiny_skia;
use resvg::usvg::roxmltree::{Document, ParsingOptions};
use resvg::usvg::{self, Group, ImageHrefResolver, Options, Paint, Resolvers, Tree};

use crate::ImageError;

/// Longest side of the drawing, in pixels: enough for the widest piece.
const CANVAS: f32 = 640.0;
/// A picture that says it is larger than this is refused.
const MAX_DECLARED: f32 = 10_000.0;
const MAX_ELEMENTS: u32 = 100_000;
const MAX_DEPTH: u32 = 128;
/// Units of drawing work, see [`cost`].
const MAX_COST: u64 = 40_000;

pub(crate) fn looks_like(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes.trim_ascii_start().starts_with(b"<") || bytes.starts_with(b"\x1f\x8b")
}

pub(crate) fn render(bytes: &[u8]) -> Result<RgbaImage, ImageError> {
    if bytes.len() > crate::MAX_SVG_BYTES {
        return Err(ImageError::FileTooLarge(
            crate::MAX_SVG_BYTES / (1024 * 1024),
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| ImageError::Svg("it is compressed or not UTF-8 text".into()))?;
    check::text(text)?;
    let xml = Document::parse_with_options(
        text,
        ParsingOptions {
            allow_dtd: true,
            nodes_limit: MAX_ELEMENTS,
            entity_resolver: None,
        },
    )
    .map_err(|e| ImageError::Svg(e.to_string()))?;
    check::document(&xml)?;

    let options = Options {
        max_depth: MAX_DEPTH,
        ..Options::default()
    };
    // The default resolvers read files.
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let tree = Tree::from_xmltree(&xml, &options, &resolvers).map_err(say)?;
    let size = tree.size();
    if size.width().max(size.height()) > MAX_DECLARED {
        return Err(ImageError::PictureTooLarge);
    }
    cost(tree.root(), &mut 0)?;

    let scale = CANVAS / size.width().max(size.height());
    let width = (size.width() * scale).round().max(1.0) as u32;
    let height = (size.height() * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(ImageError::PictureTooLarge)?;
    let transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let mut rgba = Vec::with_capacity(pixmap.data().len());
    for pixel in pixmap.pixels() {
        let c = pixel.demultiply();
        rgba.extend([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    RgbaImage::from_raw(width, height, rgba).ok_or(ImageError::PictureTooLarge)
}

fn say(error: usvg::Error) -> ImageError {
    match error {
        usvg::Error::ElementsLimitReached => ImageError::TooComplex("too many elements"),
        other => ImageError::Svg(other.to_string()),
    }
}

/// Adds up the work of drawing `group`, and stops as soon as it is too much. A clip path or a mask
/// is drawn again each time it is used, over the whole canvas.
fn cost(group: &Group, spent: &mut u64) -> Result<(), ImageError> {
    let spend = |spent: &mut u64, units: u64| {
        *spent = spent.saturating_add(units);
        if *spent > MAX_COST {
            return Err(ImageError::TooComplex("it takes too long to draw"));
        }
        Ok(())
    };
    spend(spent, if group.should_isolate() { 16 } else { 1 })?;
    let mut clip = group.clip_path();
    while let Some(path) = clip {
        spend(spent, 16)?;
        cost(path.root(), spent)?;
        clip = path.clip_path();
    }
    let mut mask = group.mask();
    while let Some(next) = mask {
        spend(spent, 16)?;
        cost(next.root(), spent)?;
        mask = next.mask();
    }
    for node in group.children() {
        match node {
            usvg::Node::Group(inner) => cost(inner, spent)?,
            usvg::Node::Path(path) => {
                let data = path.data();
                let mut edges = data.verbs().len() as u64;
                // Each dash is a shape of its own, with four sides.
                if let Some(dashes) = path.stroke().and_then(|s| s.dasharray()) {
                    let period: f32 = dashes.iter().sum();
                    let length: f32 = data
                        .points()
                        .windows(2)
                        .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
                        .sum();
                    let dashes = (length / period.max(f32::EPSILON)) as u64;
                    edges = edges.saturating_add(dashes.saturating_mul(4));
                }
                // Edges that cross are sorted again on every line of pixels.
                let mut units = 1 + edges / 16 + edges.saturating_mul(edges) / 65_536;
                let fill = path.fill().map(|f| f.paint());
                let stroke = path.stroke().map(|s| s.paint());
                for paint in fill.into_iter().chain(stroke) {
                    units = units.saturating_add(shading(paint));
                }
                spend(spent, units)?;
            }
            // Text needs fonts and pictures are not loaded: neither is in the tree.
            _ => spend(spent, 1)?,
        }
    }
    Ok(())
}

/// The extra work of a gradient: its stops are searched one by one for every pixel.
fn shading(paint: &Paint) -> u64 {
    let gradient: &usvg::BaseGradient = match paint {
        Paint::LinearGradient(linear) => linear,
        Paint::RadialGradient(radial) => radial,
        Paint::Color(_) | Paint::Pattern(_) => return 0,
    };
    let stops = gradient.stops().len() as u64;
    match gradient.color_interpolation() {
        usvg::ColorInterpolation::SRGB => stops / 2,
        // Many more stops are put between each pair of these.
        usvg::ColorInterpolation::LinearRGB => stops * 16,
    }
}
