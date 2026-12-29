//! As much CSS as it takes to know what a style sheet sets and on which elements, without ever
//! seeing less than the parser does. Anything it cannot be sure about is refused.

use resvg::usvg::roxmltree::Node;

use crate::ImageError;

const UNSUPPORTED: ImageError = ImageError::TooComplex("the style sheet is not supported");
/// One rule's declarations. They are copied to every element the rule matches.
const MAX_BODY: usize = 2 * 1024;
/// Combinators in a selector. The parser tries every ancestor for each.
const MAX_COMBINATORS: u32 = 2;

/// One selector of a rule, and the rule's declarations.
pub(super) struct Rule<'a> {
    /// The compound that the element itself has to match. What stands before it is ignored, so a
    /// rule matches here at least where it does in the parser.
    last: &'a str,
    combinators: u32,
    pub(super) body: &'a str,
}

impl Rule<'_> {
    pub(super) fn matches(&self, node: Node<'_, '_>) -> bool {
        let compound = self.last.split(':').next().unwrap_or_default();
        let name_end = compound.find(['.', '#']).unwrap_or(compound.len());
        let (name, mut rest) = compound.split_at(name_end);
        if !matches!(name, "" | "*") && name != node.tag_name().name() {
            return false;
        }
        while !rest.is_empty() {
            let (mark, tail) = rest.split_at(1);
            let end = tail.find(['.', '#']).unwrap_or(tail.len());
            let (word, tail) = tail.split_at(end);
            let found = if mark == "#" {
                node.attribute("id") == Some(word)
            } else {
                node.attribute("class")
                    .is_some_and(|c| c.split(' ').any(|c| c == word))
            };
            if !found {
                return false;
            }
            rest = tail;
        }
        true
    }

    /// The work of trying the rule on one element of a document `depth` deep.
    pub(super) fn weight(&self, depth: u64) -> u64 {
        let parts = self.last.matches(['.', '#']).count();
        let declarations = self.body.matches(':').count();
        // `font` stands for a dozen properties.
        let fonts = self.body.matches("font").count();
        let units = 1 + parts + declarations + 16 * fonts + self.body.len() / 32;
        (units as u64).saturating_mul(depth.saturating_pow(self.combinators))
    }
}

/// The sheet with a space for each comment, and whether one held a `;`. Afterwards every brace in it
/// opens or closes a block: one inside a comment, a string or brackets is refused.
pub(super) fn without_comments(css: &str) -> Result<(String, bool), ImageError> {
    let mut plain = String::with_capacity(css.len());
    let mut semicolon = false;
    let (mut quote, mut bracket) = (None, false);
    let mut rest = css;
    while let Some(c) = rest.chars().next() {
        if c == '\\' {
            return Err(UNSUPPORTED);
        }
        let opens_comment = rest.starts_with("/*");
        if quote.is_some() || bracket {
            // Brackets end at the first `)` for the parser, even one in a string.
            let ends_early = quote.is_some() && bracket && c == ')';
            if matches!(c, '{' | '}') || opens_comment || ends_early {
                return Err(UNSUPPORTED);
            }
        } else if opens_comment {
            let end = rest[2..].find("*/").ok_or(UNSUPPORTED)? + 2;
            let comment = &rest[..end];
            if comment.contains(['{', '}']) {
                return Err(UNSUPPORTED);
            }
            plain.push(' ');
            semicolon |= comment.contains(';');
            rest = &rest[end + 2..];
            continue;
        }
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '(' => bracket = true,
            None if c == ')' => bracket = false,
            None => {}
        }
        plain.push(c);
        rest = &rest[c.len_utf8()..];
    }
    if quote.is_some() {
        return Err(UNSUPPORTED);
    }
    Ok((plain, semicolon))
}

/// The rules of a sheet from [`without_comments`]. `@` rules are skipped, as the parser does.
pub(super) fn rules<'a>(
    sheet: &'a str,
    semicolon_in_comment: bool,
    rules: &mut Vec<Rule<'a>>,
) -> Result<(), ImageError> {
    let mut rest = sheet;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ';');
        if let Some(name) = rest.strip_prefix('@') {
            // Without a name the parser reads on as if the `@` were not there.
            let name = name.strip_prefix('-').unwrap_or(name);
            if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
                return Err(UNSUPPORTED);
            }
            // The parser ends one of these at a `;` even in a comment.
            if semicolon_in_comment {
                return Err(UNSUPPORTED);
            }
            rest = after_at_rule(rest)?;
            continue;
        }
        // What is left has no block, so it sets nothing.
        let Some((selectors, tail)) = rest.split_once('{') else {
            return Ok(());
        };
        let (body, tail) = tail.split_once('}').ok_or(UNSUPPORTED)?;
        if body.contains('{') || body.len() > MAX_BODY {
            return Err(UNSUPPORTED);
        }
        for selector in selectors.split(',') {
            if let Some(rule) = rule(selector, body)? {
                rules.push(rule);
            }
        }
        rest = tail;
    }
}

fn rule<'a>(selector: &'a str, body: &'a str) -> Result<Option<Rule<'a>>, ImageError> {
    let mut last = None;
    let mut compounds = 0;
    for compound in selector.split(|c: char| c.is_ascii_whitespace() || c == '>') {
        if compound.is_empty() {
            continue;
        }
        let plain = |c: char| c.is_ascii_alphanumeric() || "-_.#*:".contains(c) || !c.is_ascii();
        if !compound.chars().all(plain) || compound.contains(":first-child") {
            return Err(UNSUPPORTED);
        }
        compounds += 1;
        if compounds > MAX_COMBINATORS + 1 {
            return Err(UNSUPPORTED);
        }
        last = Some(compound);
    }
    Ok(last.map(|last| Rule {
        last,
        combinators: compounds - 1,
        body,
    }))
}

fn after_at_rule(rest: &str) -> Result<&str, ImageError> {
    let start = rest.find([';', '{']).ok_or(UNSUPPORTED)?;
    if rest[start..].starts_with(';') {
        return Ok(&rest[start + 1..]);
    }
    let mut open = 0usize;
    for (i, c) in rest[start..].char_indices() {
        match c {
            '{' => open += 1,
            '}' => {
                open -= 1;
                if open == 0 {
                    return Ok(&rest[start + i + 1..]);
                }
            }
            _ => {}
        }
    }
    Err(UNSUPPORTED)
}
