//! Theme files, and the colours that follow from other colours.

use serde::Serialize;
use serde_json::{Map, Value};

use tb_core::builtin;
use tb_core::change::{ColorGroup, ColorSlot};
use tb_core::color::Rgb;
use tb_core::id::{ArtId, TemplateId, ThemeId};
use tb_core::theme::{CursorShape, CursorStyle, Theme, ThemeColors};

use crate::ThemeFileError;

const MAX_BYTES: usize = 64 * 1024;
const VERSION: u64 = 1;
pub(crate) const MAX_THEME_NAME: usize = 24;
const BLACK: Rgb = Rgb::hex(0x000000);
const WHITE: Rgb = Rgb::hex(0xffffff);

fn is_light(background: Rgb) -> bool {
    background.luminance() > 0.45
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let channel = |a: u8, b: u8| {
        let (a, b) = (f64::from(a), f64::from(b));
        // The cast saturates, and the value is between a and b.
        (a + (b - a) * t).round() as u8
    };
    Rgb {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
    }
}

fn surfaces(background: Rgb, text: Rgb) -> (Rgb, Rgb) {
    let (low, high) = if is_light(background) {
        (0.06, 0.125)
    } else {
        (0.085, 0.17)
    };
    (mix(background, text, low), mix(background, text, high))
}

fn accent_text(background: Rgb, accent: Rgb) -> Rgb {
    if background.contrast_ratio(accent) >= 4.5 {
        background
    } else if BLACK.contrast_ratio(accent) >= WHITE.contrast_ratio(accent) {
        BLACK
    } else {
        WHITE
    }
}

/// The accent, lightened until it reads on the dark Settings window.
fn settings_accent(accent: Rgb) -> Rgb {
    let dark = Rgb::hex(0x0b0b0b);
    let (mut color, mut t) = (accent, 0.0);
    while color.contrast_ratio(dark) < 4.5 && t < 1.0 {
        t += 0.05;
        color = mix(accent, WHITE, t);
    }
    color
}

/// Recomputes what depends on the colour that was just edited.
pub(crate) fn follow(c: &mut ThemeColors, edited: ColorSlot) {
    if matches!(edited, ColorSlot::Background | ColorSlot::Text) {
        (c.surface, c.surface_high) = surfaces(c.background, c.text);
    }
    if matches!(edited, ColorSlot::Background | ColorSlot::Accent) {
        c.accent_text = accent_text(c.background, c.accent);
    }
    if edited == ColorSlot::Accent {
        c.settings_accent = settings_accent(c.accent);
    }
}

/// Puts back what [`follow`] works out from `edited`.
pub(crate) fn follow_back(c: &mut ThemeColors, edited: ColorSlot, was: &ColorGroup) {
    if matches!(edited, ColorSlot::Background | ColorSlot::Text) {
        (c.surface, c.surface_high) = (was.surface, was.surface_high);
    }
    if matches!(edited, ColorSlot::Background | ColorSlot::Accent) {
        c.accent_text = was.accent_text;
    }
    if edited == ColorSlot::Accent {
        c.settings_accent = was.settings_accent;
    }
}

/// Sixteen colours for a file that has none: Midnight's six hues, and greys from the theme.
fn ansi_for(background: Rgb, text: Rgb, dim: Rgb, surface_high: Rgb) -> [Rgb; 16] {
    let light = is_light(background);
    let toward = if light { BLACK } else { WHITE };
    let hues = builtin::default_theme().colors.ansi;
    let mut ansi = [dim; 16];
    ansi[0] = if light { text } else { surface_high };
    ansi[7] = if light { surface_high } else { text };
    for i in 1..=6 {
        ansi[i] = hues[i];
        ansi[i + 8] = mix(hues[i], toward, 0.22);
    }
    ansi[15] = toward;
    ansi
}

/// No control characters, trimmed, at most `max` characters.
pub(crate) fn clean_name(name: &str, max: usize) -> String {
    let printable: String = name.chars().filter(|c| !c.is_control()).collect();
    let short: String = printable.trim().chars().take(max).collect();
    short.trim_end().to_owned()
}

#[derive(Serialize)]
struct FileOut<'a> {
    #[serde(rename = "templebash-theme")]
    version: u64,
    name: &'a str,
    template: &'a TemplateId,
    art: &'a ArtId,
    cursor: CursorStyle,
    colors: ColorsOut<'a>,
}

#[derive(Serialize)]
struct ColorsOut<'a> {
    background: Rgb,
    text: Rgb,
    dim: Rgb,
    accent: Rgb,
    border: Rgb,
    cursor: Rgb,
    selection: Rgb,
    ansi: &'a [Rgb; 16],
}

/// The text of a theme file.
pub fn export_theme(theme: &Theme) -> String {
    let c = &theme.colors;
    let file = FileOut {
        version: VERSION,
        name: &theme.name,
        template: &theme.template,
        art: &theme.art,
        cursor: theme.cursor,
        colors: ColorsOut {
            background: c.background,
            text: c.text,
            dim: c.dim,
            accent: c.accent,
            border: c.faint,
            cursor: c.cursor,
            selection: c.selection,
            ansi: &c.ansi,
        },
    };
    serde_json::to_string_pretty(&file).expect("strings, numbers and booleans always serialize")
}

/// Reads a theme file. Add the result with `Change::AddTheme`.
pub fn import_theme(text: &str) -> Result<Theme, ThemeFileError> {
    if text.len() > MAX_BYTES {
        return Err(ThemeFileError::TooLarge);
    }
    let file: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    match file.get("templebash-theme").and_then(Value::as_u64) {
        Some(VERSION) => {}
        Some(_) => return Err(ThemeFileError::Version),
        None => return Err(ThemeFileError::NotATheme),
    }
    let colors = file
        .get("colors")
        .and_then(Value::as_object)
        .ok_or(ThemeFileError::NotATheme)?;
    let string = |key: &str| file.get(key).and_then(Value::as_str);

    let name = clean_name(string("name").unwrap_or_default(), MAX_THEME_NAME);
    Ok(Theme {
        // `Change::AddTheme` makes the id and the name unique.
        id: ThemeId::new("imported"),
        name: if name.is_empty() {
            "Imported theme".into()
        } else {
            name
        },
        description: "your theme".into(),
        colors: colors_from(colors)?,
        template: TemplateId::new(string("template").unwrap_or(builtin::DEFAULT_TEMPLATE)),
        art: library_art(string("art").unwrap_or(builtin::DEFAULT_THEME)),
        cursor: cursor_from(file.get("cursor")),
    })
}

/// A theme file may name a drawn shape; this is the library piece of each.
fn library_art(name: &str) -> ArtId {
    ArtId::new(match name {
        "daylight" => "daylight-sun",
        "midnight" => "midnight-moon",
        "organic" => "organic-leaf",
        "mars" => "mars-planet",
        "forest" => "forest-pine",
        "temple" => "temple-small",
        other => other,
    })
}

fn color(value: Option<&Value>, what: &str) -> Result<Rgb, ThemeFileError> {
    value
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| ThemeFileError::Color(what.to_owned()))
}

fn colors_from(file: &Map<String, Value>) -> Result<ThemeColors, ThemeFileError> {
    let get = |key: &str| color(file.get(key), key);
    let background = get("background")?;
    let text = get("text")?;
    let dim = get("dim")?;
    let accent = get("accent")?;
    let (surface, surface_high) = surfaces(background, text);

    let selection = match file.get("selection") {
        None | Some(Value::Null) => mix(
            background,
            accent,
            if is_light(background) { 0.22 } else { 0.3 },
        ),
        given => color(given, "selection")?,
    };
    let ansi = match file.get("ansi") {
        None | Some(Value::Null) => ansi_for(background, text, dim, surface_high),
        Some(given) => {
            let bad = || ThemeFileError::Color("ansi".into());
            let list = given.as_array().filter(|a| a.len() == 16).ok_or_else(bad)?;
            let mut ansi = [BLACK; 16];
            for (slot, value) in ansi.iter_mut().zip(list) {
                *slot = color(Some(value), "ansi")?;
            }
            ansi
        }
    };

    Ok(ThemeColors {
        background,
        surface,
        surface_high,
        text,
        dim,
        faint: get("border")?,
        accent,
        accent_text: accent_text(background, accent),
        cursor: get("cursor")?,
        selection,
        settings_accent: settings_accent(accent),
        ansi,
    })
}

fn cursor_from(value: Option<&Value>) -> CursorStyle {
    let flag = |key: &str, missing: bool| {
        value
            .and_then(|c| c.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(missing)
    };
    let shape = value
        .and_then(|c| c.get("shape"))
        .and_then(Value::as_str)
        .map(|s| match s {
            "bar" => CursorShape::Bar,
            "underline" => CursorShape::Underline,
            "slanted" => CursorShape::Slanted,
            _ => CursorShape::Block,
        });
    CursorStyle {
        shape: shape.unwrap_or_default(),
        blink: flag("blink", true),
        glide: flag("glide", true),
        trail: flag("trail", false),
    }
}
