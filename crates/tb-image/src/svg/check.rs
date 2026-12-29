//! What is refused before the parser builds shapes. The parser copies what a `use`, a clip path or
//! a mask names, and reads inherited values again for every shape, so a small file can ask for
//! billions. None of that can be stopped once it has started.

use std::collections::HashMap;

use resvg::usvg::roxmltree::{Attribute, Document, Node, NodeId};

use super::css::{self, Rule};
use crate::ImageError;

/// Elements after every `use`, clip path and mask has been copied out.
const MAX_EXPANDED: u64 = 20_000;
/// Bytes of attributes and text after the same copying.
const MAX_EXPANDED_BYTES: u64 = 16 * 1024 * 1024;
const MAX_DEPTH: usize = 64;
const MAX_CLIPS_AND_MASKS: usize = 64;
/// `=` signs in one tag. The XML parser compares every attribute with all before it.
const MAX_ATTRIBUTES: usize = 1_000;
const MAX_VALUE: usize = 1024;
const MAX_STYLE_ATTRIBUTE: usize = 4 * 1024;
const MAX_CLASS: usize = 256;
const MAX_STYLE_BYTES: usize = 64 * 1024;
const MAX_TEXT_BYTES: usize = 64 * 1024;
/// Stops and other children of a gradient, and gradients in a row that take them from each other.
const MAX_STOPS: usize = 256;
const MAX_GRADIENT_CHAIN: usize = 16;
/// Units of style sheet work, see [`Rule::weight`]: for one element, and for all of them.
const MAX_SHEET_WEIGHT: u64 = 1_000_000;
const MAX_STYLE_WORK: u64 = 50_000_000;

const XLINK: &str = "http://www.w3.org/1999/xlink";
const SVG: &str = "http://www.w3.org/2000/svg";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

fn too_complex<T>(why: &'static str) -> Result<T, ImageError> {
    Err(ImageError::TooComplex(why))
}

/// Refuses what would already keep the XML parser busy.
pub(super) fn text(text: &str) -> Result<(), ImageError> {
    // Entities can expand without end.
    if text.contains("<!ENTITY") {
        return Err(ImageError::Svg(
            "entity declarations are not supported".into(),
        ));
    }
    // `<` cannot be written inside a tag, so each piece holds the attributes of one at most.
    let crowded = |tag: &str| tag.bytes().filter(|&b| b == b'=').count() > MAX_ATTRIBUTES;
    if text.split('<').any(crowded) {
        return too_complex("an element has too many attributes");
    }
    Ok(())
}

/// The elements each `id` names. `None` when it names more than one.
type Ids<'a> = HashMap<&'a str, Option<Node<'a, 'a>>>;

fn named<'a>(ids: &Ids<'a>, id: &str) -> Result<Option<Node<'a, 'a>>, ImageError> {
    match ids.get(id) {
        Some(Some(node)) => Ok(Some(*node)),
        Some(None) => Err(ImageError::Svg("two elements share an id".into())),
        None => Ok(None),
    }
}

/// Whether the parser reads this attribute.
fn read(attribute: &Attribute<'_, '_>) -> bool {
    matches!(attribute.namespace(), None | Some(SVG | XLINK | XML))
}

/// What a `href` of `node` names: the plain one wins over `xlink:href`, as in the parser.
fn link<'a>(node: Node<'a, 'a>, ids: &Ids<'a>) -> Result<Option<Node<'a, 'a>>, ImageError> {
    let href = |namespace| {
        node.attributes()
            .find(|a| a.name() == "href" && a.namespace() == namespace)
    };
    let id = href(None).or_else(|| href(Some(XLINK))).and_then(|a| {
        let value = a.value().trim_matches([' ', '\t', '\r', '\n']);
        value.strip_prefix('#')?.split(' ').next()
    });
    match id {
        Some(id) => named(ids, id),
        None => Ok(None),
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

fn skip_blank(mut css: &str) -> &str {
    loop {
        css = css.trim_start();
        match css.strip_prefix("/*").and_then(|c| c.split_once("*/")) {
            Some((_, rest)) => css = rest,
            None => return css,
        }
    }
}

/// Where each value of `property` starts in some CSS. Every mention followed by a colon counts,
/// wherever it stands, so none that the parser finds is missed.
fn values<'a>(css: &'a str, property: &'static str) -> impl Iterator<Item = &'a str> {
    let lower = css.to_ascii_lowercase();
    let found: Vec<usize> = lower.match_indices(property).map(|(i, _)| i).collect();
    found.into_iter().filter_map(move |i| {
        // `-webkit-mask` is another property.
        if css[..i].ends_with('-') {
            return None;
        }
        let value = skip_blank(&css[i + property.len()..]).strip_prefix(':')?;
        Some(skip_blank(value))
    })
}

/// A value without what may follow it.
fn word(value: &str) -> &str {
    value
        .split([';', '!', '/', '}'])
        .next()
        .unwrap_or_default()
        .trim()
}

fn is_none(value: &str) -> bool {
    word(value).eq_ignore_ascii_case("none")
}

/// The id in a `url(#id)` at the start of `value`.
fn url_id(value: &str) -> Option<&str> {
    let value = value.trim_start().strip_prefix("url(")?.trim_start();
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
    let value = match quote {
        Some(_) => value[1..].trim_start(),
        None => value,
    };
    let value = value.strip_prefix('#')?;
    match quote {
        Some(quote) => value.split(quote).next().map(str::trim_end),
        None => value.split([' ', ')']).next(),
    }
}

/// The clip paths and masks that an element may use: `None` where it sets no such property.
#[derive(Default)]
struct Uses<'a> {
    clip: Option<Vec<Node<'a, 'a>>>,
    mask: Option<Vec<Node<'a, 'a>>>,
}

impl<'a> Uses<'a> {
    fn declared(&mut self, css: &'a str, ids: &Ids<'a>) -> Result<(), ImageError> {
        for value in values(css, "clip-path") {
            used(&mut self.clip, "clipPath", value, ids)?;
        }
        for value in values(css, "mask") {
            used(&mut self.mask, "mask", value, ids)?;
        }
        Ok(())
    }

    fn of(node: Node<'a, 'a>, rules: &[&Rule<'a>], ids: &Ids<'a>) -> Result<Self, ImageError> {
        let mut uses = Self::default();
        for attribute in node.attributes() {
            let value = attribute.value();
            match attribute.name() {
                "clip-path" if read(&attribute) => used(&mut uses.clip, "clipPath", value, ids)?,
                "mask" if read(&attribute) => used(&mut uses.mask, "mask", value, ids)?,
                "style" => uses.declared(value, ids)?,
                _ => {}
            }
        }
        for rule in rules.iter().filter(|r| r.matches(node)) {
            uses.declared(rule.body, ids)?;
        }
        Ok(uses)
    }
}

/// Adds what one value of `clip-path` or `mask` names to `list`.
fn used<'a>(
    list: &mut Option<Vec<Node<'a, 'a>>>,
    tag: &str,
    value: &str,
    ids: &Ids<'a>,
) -> Result<(), ImageError> {
    if is_none(value) {
        return Ok(());
    }
    // The parent's would be copied without being counted.
    if word(value).starts_with("inherit") {
        return too_complex("inherited masks and clip paths are not supported");
    }
    let list = list.get_or_insert_default();
    let Some(id) = url_id(value) else {
        return Ok(());
    };
    if let Some(target) = named(ids, id)?
        && target.tag_name().name() == tag
        && !list.contains(&target)
    {
        list.push(target);
    }
    Ok(())
}

/// How much an element is once everything in it is copied out.
#[derive(Clone, Copy, Default)]
struct Size {
    elements: u64,
    bytes: u64,
}

impl Size {
    fn add(&mut self, more: Size) -> Result<(), ImageError> {
        self.elements = self.elements.saturating_add(more.elements);
        self.bytes = self.bytes.saturating_add(more.bytes);
        if self.elements > MAX_EXPANDED {
            return too_complex("too many elements");
        }
        if self.bytes > MAX_EXPANDED_BYTES {
            return too_complex("it copies too much");
        }
        Ok(())
    }
}

struct Copies<'a, 'u> {
    ids: &'u Ids<'a>,
    uses: &'u HashMap<NodeId, Uses<'a>>,
    /// `None` marks an element that is being counted.
    seen: HashMap<NodeId, Option<Size>>,
}

impl<'a> Copies<'a, '_> {
    fn size(&mut self, node: Node<'a, 'a>, depth: usize) -> Result<Size, ImageError> {
        if let Some(size) = self.seen.get(&node.id()) {
            // The parser follows such a loop for millions of elements.
            return size.ok_or(ImageError::TooComplex("an element refers to itself"));
        }
        if depth > MAX_DEPTH {
            return too_complex("elements are nested too deeply");
        }
        self.seen.insert(node.id(), None);
        let values = node.attributes().filter(read).map(|a| a.value().len());
        let mut size = Size {
            elements: 1,
            bytes: values.sum::<usize>() as u64,
        };
        let in_text = node.ancestors().any(|n| n.tag_name().name() == "text");
        for child in node.children() {
            if child.is_element() {
                size.add(self.size(child, depth + 1)?)?;
            } else if child.is_text() && in_text {
                size.add(Size {
                    elements: 1,
                    bytes: child.text().map_or(0, str::len) as u64,
                })?;
            }
        }
        if node.tag_name().name() == "use"
            && let Some(target) = link(node, self.ids)?
        {
            size.add(self.size(target, depth + 1)?)?;
        }
        // A clip path or a mask is built again for every element that uses it.
        let uses = self.uses;
        if let Some(uses) = uses.get(&node.id()) {
            for list in [&uses.clip, &uses.mask] {
                let mut largest = Size::default();
                for &target in list.iter().flatten() {
                    let found = self.size(target, depth + 1)?;
                    largest.elements = largest.elements.max(found.elements);
                    largest.bytes = largest.bytes.max(found.bytes);
                }
                size.add(largest)?;
            }
        }
        self.seen.insert(node.id(), Some(size));
        Ok(size)
    }
}

/// What one element may say.
fn element(node: Node<'_, '_>) -> Result<(), ImageError> {
    // The parser drops the others with all that is in them.
    let drawn = matches!(node.tag_name().namespace(), None | Some(SVG));
    match node.tag_name().name() {
        // Each of these can multiply the drawing without bound.
        "filter" => return too_complex("filter effects are not supported"),
        "pattern" => return too_complex("patterns are not supported"),
        "marker" => return too_complex("markers are not supported"),
        "tref" => return too_complex("text references are not supported"),
        "linearGradient" | "radialGradient"
            if node.children().filter(Node::is_element).count() > MAX_STOPS =>
        {
            return too_complex("too many gradient stops");
        }
        _ => {}
    }
    for attribute in node.attributes() {
        let (name, value) = (attribute.name(), attribute.value());
        // A link is followed by a person, not loaded.
        if name == "href" && node.tag_name().name() != "a" && !inside(value) {
            return Err(ImageError::Outside);
        }
        if !css_stays_inside(value) {
            return Err(ImageError::Outside);
        }
        let filtered = match name {
            "filter" => read(&attribute) && !is_none(value),
            "style" => values(value, "filter").any(|v| !is_none(v)),
            _ => false,
        };
        if filtered {
            return too_complex("filter effects are not supported");
        }
        let limit = match name {
            // Shapes and embedded data: counted by size where they are copied.
            "d" | "points" | "href" => continue,
            _ if name.starts_with("data-") => continue,
            "style" => MAX_STYLE_ATTRIBUTE,
            "class" => MAX_CLASS,
            _ => MAX_VALUE,
        };
        if drawn && read(&attribute) && value.len() > limit {
            return too_complex("an attribute is too long");
        }
    }
    Ok(())
}

/// Refuses what reaches outside the file, and what would take too long to parse.
pub(super) fn document<'a>(xml: &'a Document<'a>) -> Result<(), ImageError> {
    let mut ids = Ids::new();
    let mut sheets = Vec::new();
    let mut elements = Vec::new();
    let (mut style_bytes, mut text_bytes, mut deepest) = (0, 0, 1);
    for node in xml.descendants() {
        if node.is_text() {
            if node.ancestors().any(|n| n.tag_name().name() == "text") {
                text_bytes += node.text().map_or(0, str::len);
            }
            continue;
        }
        if !node.is_element() {
            continue;
        }
        let depth = node.ancestors().count();
        if depth > MAX_DEPTH {
            return too_complex("elements are nested too deeply");
        }
        deepest = deepest.max(depth as u64);
        if elements.len() as u64 >= MAX_EXPANDED {
            return too_complex("too many elements");
        }
        elements.push(node);
        element(node)?;
        for attribute in node.attributes().filter(|a| a.name() == "id") {
            let named = ids.entry(attribute.value()).or_insert(Some(node));
            if *named != Some(node) {
                *named = None;
            }
        }
        if node.tag_name().name() == "style" {
            // The parser joins the text, however comments and CDATA cut it up.
            let css: String = node
                .children()
                .filter(Node::is_text)
                .filter_map(|c| c.text())
                .collect();
            style_bytes += css.len();
            if style_bytes > MAX_STYLE_BYTES {
                return too_complex("the style sheet is too long");
            }
            if !css_stays_inside(&css) {
                return Err(ImageError::Outside);
            }
            if values(&css, "filter").any(|v| !is_none(v)) {
                return too_complex("filter effects are not supported");
            }
            sheets.push(css::without_comments(&css)?);
        }
    }
    if text_bytes > MAX_TEXT_BYTES {
        return too_complex("it has too much text");
    }
    let resources = |n: &&Node<'_, '_>| matches!(n.tag_name().name(), "clipPath" | "mask");
    if elements.iter().filter(resources).count() > MAX_CLIPS_AND_MASKS {
        return too_complex("too many clip paths and masks");
    }

    let mut rules = Vec::new();
    for (sheet, semicolon_in_comment) in &sheets {
        css::rules(sheet, *semicolon_in_comment, &mut rules)?;
    }
    let weight = rules
        .iter()
        .fold(0u64, |sum, r| sum.saturating_add(r.weight(deepest)));
    let style_work = |elements: u64| {
        if weight > MAX_SHEET_WEIGHT || weight.saturating_mul(elements) > MAX_STYLE_WORK {
            return too_complex("the style sheet takes too long to apply");
        }
        Ok(())
    };
    style_work(elements.len() as u64)?;

    for &node in &elements {
        if matches!(node.tag_name().name(), "linearGradient" | "radialGradient") {
            gradient_chain(node, &ids)?;
        }
    }

    // Only rules that set one of the two need to be tried here.
    let setting: Vec<&Rule<'_>> = rules
        .iter()
        .filter(|r| {
            values(r.body, "clip-path")
                .chain(values(r.body, "mask"))
                .any(|v| !is_none(v))
        })
        .collect();
    let mut uses = HashMap::new();
    for &node in &elements {
        let found = Uses::of(node, &setting, &ids)?;
        if found.clip.is_some() || found.mask.is_some() {
            uses.insert(node.id(), found);
        }
    }
    not_nested(
        elements.iter().filter(resources).copied().collect(),
        &ids,
        &uses,
    )?;

    let mut copies = Copies {
        ids: &ids,
        uses: &uses,
        seen: HashMap::new(),
    };
    let size = copies.size(xml.root_element(), 0)?;
    style_work(size.elements)
}

fn gradient_chain<'a>(mut node: Node<'a, 'a>, ids: &Ids<'a>) -> Result<(), ImageError> {
    for _ in 0..MAX_GRADIENT_CHAIN {
        match link(node, ids)? {
            Some(next) if next.tag_name().name().ends_with("Gradient") => node = next,
            _ => return Ok(()),
        }
    }
    too_complex("gradients refer to each other too often")
}

/// Refuses a clip path or a mask used by anything a clip path or a mask is made of: the parser
/// builds the inner one again for every use, so each level multiplies the one before.
fn not_nested<'a>(
    mut inside: Vec<Node<'a, 'a>>,
    ids: &Ids<'a>,
    uses: &HashMap<NodeId, Uses<'a>>,
) -> Result<(), ImageError> {
    let mut visited = std::collections::HashSet::new();
    while let Some(node) = inside.pop() {
        if !visited.insert(node.id()) {
            continue;
        }
        if uses.contains_key(&node.id()) {
            return too_complex("masks and clip paths inside each other are not supported");
        }
        inside.extend(node.children().filter(Node::is_element));
        if node.tag_name().name() == "use" {
            inside.extend(link(node, ids)?);
        }
    }
    Ok(())
}
