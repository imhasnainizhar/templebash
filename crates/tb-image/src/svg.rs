//! SVG, without scripts, text, embedded pictures or anything outside the file.
//!
//! The work an SVG can ask for is far larger than the file, so it is bounded before it is parsed
//! into shapes (elements, nesting, copies made by `use`) and before it is drawn.

use std::collections::HashMap;

use image::RgbaImage;
use resvg::tiny_skia;
use resvg::usvg::roxmltree::{Document, Node, NodeId, ParsingOptions};
use resvg::usvg::{self, Group, ImageHrefResolver, Options, Resolvers, Tree};

use crate::ImageError;

/// Longest side of the drawing, in pixels: enough for the widest piece.
const CANVAS: f32 = 640.0;
/// A picture that says it is larger than this is refused.
const MAX_DECLARED: f32 = 10_000.0;
const MAX_ELEMENTS: u32 = 100_000;
/// Elements after every `use` has been copied out.
const MAX_EXPANDED: u64 = 20_000;
const MAX_DEPTH: usize = 64;
const MAX_CLIPS_AND_MASKS: usize = 64;
const MAX_STYLE_BYTES: usize = 64 * 1024;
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
    // Entities can expand without end.
    if text.contains("<!ENTITY") {
        return Err(ImageError::Svg(
            "entity declarations are not supported".into(),
        ));
    }
    let xml = Document::parse_with_options(
        text,
        ParsingOptions {
            allow_dtd: true,
            nodes_limit: MAX_ELEMENTS,
            entity_resolver: None,
        },
    )
    .map_err(|e| ImageError::Svg(e.to_string()))?;
    check(&xml)?;

    let options = Options {
        max_depth: MAX_DEPTH as u32 * 2,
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

/// Whether `value` of a `href` or a `url(...)` stays inside the file. `data:` is not loaded.
fn inside(value: &str) -> bool {
    let value = value.trim().trim_start_matches(['"', '\'']).trim_start();
    value.is_empty() || value.starts_with('#') || value.starts_with("data:")
}

fn css_stays_inside(css: &str) -> bool {
    let css = css.to_ascii_lowercase();
    !css.contains("@import") && css.split("url(").skip(1).all(inside)
}

/// Refuses what reaches outside the file, and what would take too long to parse or draw.
fn check(xml: &Document<'_>) -> Result<(), ImageError> {
    let mut ids = HashMap::new();
    let mut clips = 0;
    let mut style = 0;
    for node in xml.descendants() {
        if node.is_text()
            && node
                .parent()
                .is_some_and(|p| p.tag_name().name() == "style")
        {
            let css = node.text().unwrap_or_default();
            style += css.len();
            if !css_stays_inside(css) {
                return Err(ImageError::Outside);
            }
        }
        if !node.is_element() {
            continue;
        }
        if node.ancestors().count() > MAX_DEPTH {
            return Err(ImageError::TooComplex("elements are nested too deeply"));
        }
        match node.tag_name().name() {
            // Each of these can multiply the drawing without bound.
            "filter" => return Err(ImageError::TooComplex("filter effects are not supported")),
            "pattern" => return Err(ImageError::TooComplex("patterns are not supported")),
            "marker" => return Err(ImageError::TooComplex("markers are not supported")),
            "clipPath" | "mask" => clips += 1,
            _ => {}
        }
        for attribute in node.attributes() {
            let value = attribute.value();
            // A link is followed by a person, not loaded.
            if attribute.name() == "href" && node.tag_name().name() != "a" && !inside(value) {
                return Err(ImageError::Outside);
            }
            if !css_stays_inside(value) {
                return Err(ImageError::Outside);
            }
        }
        if let Some(id) = node.attribute("id") {
            ids.entry(id).or_insert(node);
        }
    }
    if clips > MAX_CLIPS_AND_MASKS {
        return Err(ImageError::TooComplex("too many clip paths and masks"));
    }
    if style > MAX_STYLE_BYTES {
        return Err(ImageError::TooComplex("the style sheet is too long"));
    }
    expanded(xml.root_element(), &ids, &mut HashMap::new(), 0)?;
    Ok(())
}

/// How many elements `node` becomes when every `use` is replaced by what it names. `None` in
/// `seen` marks one that is being counted: a loop, which the parser drops.
fn expanded<'a>(
    node: Node<'a, 'a>,
    ids: &HashMap<&'a str, Node<'a, 'a>>,
    seen: &mut HashMap<NodeId, Option<u64>>,
    depth: usize,
) -> Result<u64, ImageError> {
    if let Some(count) = seen.get(&node.id()) {
        return Ok(count.unwrap_or(0));
    }
    if depth > MAX_DEPTH {
        return Err(ImageError::TooComplex("elements are nested too deeply"));
    }
    seen.insert(node.id(), None);
    let mut count = 1u64;
    let mut add = |more: u64| {
        count = count.saturating_add(more);
        if count > MAX_EXPANDED {
            return Err(ImageError::TooComplex("too many elements"));
        }
        Ok(())
    };
    for child in node.children().filter(Node::is_element) {
        add(expanded(child, ids, seen, depth + 1)?)?;
    }
    if node.tag_name().name() == "use" {
        let target = node
            .attributes()
            .find(|a| a.name() == "href")
            .and_then(|a| ids.get(a.value().trim().strip_prefix('#')?));
        if let Some(&target) = target {
            add(expanded(target, ids, seen, depth + 1)?)?;
        }
    }
    seen.insert(node.id(), Some(count));
    Ok(count)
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
                let mut units = 1 + data.verbs().len() as u64 / 16;
                // Each dash is a shape of its own.
                if let Some(dashes) = path.stroke().and_then(|s| s.dasharray()) {
                    let period: f32 = dashes.iter().sum();
                    let length: f32 = data
                        .points()
                        .windows(2)
                        .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
                        .sum();
                    units = units.saturating_add((length / period.max(f32::EPSILON)) as u64 / 8);
                }
                spend(spent, units)?;
            }
            // Text needs fonts and pictures are not loaded: neither is in the tree.
            _ => spend(spent, 1)?,
        }
    }
    Ok(())
}
