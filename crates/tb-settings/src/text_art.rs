//! Text art: the library, the user's own pictures, and which piece the start screen shows. Every
//! picture here is drawn with characters in the colours of the theme (BR-start-06).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use egui::{FontId, Frame, Margin, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use tb_core::art::{
    self, ArtSize, Focus, MAX_PICTURE_NAME, MAX_PICTURE_WIDTH, MIN_PICTURE_WIDTH, Technique,
    TextArt,
};
use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::color::ColorRole;
use tb_core::geom::CELL_ADVANCE;
use tb_core::id::{ArtId, PieceId};
use tb_core::settings::Settings;
use tb_core::template::{
    ArtColor, ArtSource, Charset, Crop, Piece, PieceKind, SizeClass, Template,
};
use tb_core::theme::ThemeColors;

use crate::art_filter::{Filter, THEMES};
use crate::kit::{self, color};
use crate::layout_screen as screen;
use crate::{Request, Section, SettingsUi, themes};

/// Pictures waiting to be added at one time.
const MOST_PENDING: usize = 32;
/// The id the program gives a picture it converts for the preview; adding renames it.
pub const PREVIEW_ID: &str = "new";
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ArtStyle {
    #[default]
    Symbols,
    Blocks,
    Braille,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ArtPaint {
    #[default]
    Theme,
    Accent,
    Text,
}

/// How a picture is to be turned into characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtOptions {
    /// Cells across.
    pub width: u16,
    pub style: ArtStyle,
    pub paint: ArtPaint,
    /// The theme in use has a light background.
    pub light_background: bool,
    pub invert: bool,
    /// Percent.
    pub contrast: u16,
    /// Percent; fainter parts stay blank.
    pub threshold: u8,
}

impl Default for ArtOptions {
    fn default() -> Self {
        Self {
            width: 60,
            style: ArtStyle::Symbols,
            paint: ArtPaint::Theme,
            light_background: false,
            invert: false,
            contrast: 100,
            threshold: 10,
        }
    }
}

/// The pictures to convert for the preview. A new `revision` replaces the one before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtJob {
    pub revision: u64,
    pub files: Vec<PathBuf>,
    pub options: ArtOptions,
}

/// The pieces of one picture, the widest first, or why there are none.
type Converted = Result<Vec<TextArt>, String>;

#[derive(Debug)]
struct Pending {
    file: PathBuf,
    name: String,
    focus: Focus,
}

/// The nine places that the best point of a picture can be put at.
const POINTS: [(Focus, &str); 9] = [
    (Focus { x: 0, y: 0 }, "Top left"),
    (Focus { x: 50, y: 0 }, "Top"),
    (Focus { x: 100, y: 0 }, "Top right"),
    (Focus { x: 0, y: 50 }, "Left"),
    (Focus::MIDDLE, "Middle"),
    (Focus { x: 100, y: 50 }, "Right"),
    (Focus { x: 0, y: 100 }, "Bottom left"),
    (Focus { x: 50, y: 100 }, "Bottom"),
    (Focus { x: 100, y: 100 }, "Bottom right"),
];

/// The part of a picture that stays in view when a narrow window crops it (BH-start-46).
fn best_point(ui: &mut Ui, name: &str, focus: &mut Focus) {
    ui.label("Keep in view");
    kit::select(ui, name, focus, &POINTS);
}

#[derive(Debug, Default)]
pub(crate) struct State {
    path: String,
    options: ArtOptions,
    pending: Vec<Pending>,
    converted: HashMap<PathBuf, Converted>,
    revision: u64,
    converted_revision: u64,
    /// What the user's pictures and the library are narrowed to.
    filter: Filter,
}

impl SettingsUi {
    /// The image file or folder typed in the Text art section.
    pub fn art_path(&self) -> &str {
        &self.art.path
    }

    /// Takes image files to preview and add, and shows the section for it.
    pub fn add_images(&mut self, files: Vec<PathBuf>) {
        self.section = Section::TextArt;
        self.message = None;
        self.art.path.clear();
        for file in files {
            if self.art.pending.iter().any(|p| p.file == file) {
                continue;
            }
            if self.art.pending.len() >= MOST_PENDING {
                self.say(format!("Only {MOST_PENDING} pictures at a time."), true);
                break;
            }
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            let name = stem
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_PICTURE_NAME);
            let name = name.collect();
            let focus = Focus::MIDDLE;
            self.art.pending.push(Pending { file, name, focus });
        }
        self.art.revision += 1;
    }

    /// What should be converted, or `None` when no picture waits.
    pub fn art_job(&self) -> Option<ArtJob> {
        (!self.art.pending.is_empty()).then(|| ArtJob {
            revision: self.art.revision,
            files: self.art.pending.iter().map(|p| p.file.clone()).collect(),
            options: self.art.options,
        })
    }

    /// The result of an [`ArtJob`]. The ids of the pieces start with [`PREVIEW_ID`].
    pub fn images_converted(&mut self, revision: u64, results: Vec<(PathBuf, Converted)>) {
        self.art.converted_revision = revision;
        self.art.converted.extend(results);
    }
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let colors = &themes::current(settings).colors;
    let back = colors.background;
    let light = u32::from(back.r) * 2 + u32::from(back.g) * 7 + u32::from(back.b) > 1150;
    if page.art.options.light_background != light {
        page.art.options.light_background = light;
        page.art.revision += 1;
    }
    kit::group(ui, "Add images", |ui| {
        ui.horizontal_wrapped(|ui| {
            let width = (ui.available_width() - 110.0).clamp(120.0, 420.0);
            let name = "Image file or folder";
            if let Some(path) = page.typing.field(ui, name, &page.art.path, width) {
                page.art.path = path;
            }
            if kit::button(ui, "Add images").clicked() {
                out.push(Request::ImportImage);
            }
            let picker = page.environment.file_picker;
            let label = if picker {
                "Choose files…"
            } else {
                "No file picker here: type the path"
            };
            if kit::button_if(ui, picker, label).clicked() {
                out.push(Request::ChooseImages);
            }
        });
        kit::hint(
            ui,
            "Type the path of a picture or of a folder of pictures, or drop files onto this \
             window. SVG, PNG, JPEG, WebP, GIF and BMP are drawn with characters.",
        );
    });
    if !page.art.pending.is_empty() {
        kit::group(ui, "Before adding", |ui| {
            pending(ui, page, settings, colors, out)
        });
    }
    // The size chosen under Layout is the one shown here and written to (BR-start-13).
    let size = page.layout.chosen();
    let size = size.unwrap_or_else(|| page.opening_size(settings));
    let view = settings
        .find_template(&settings.template)
        .map(|t| screen::sized(t, size, settings));
    let template = view.as_ref();
    let used = template.and_then(art_source);
    let own = own_pictures(settings);
    let total = own.len() + art::library().len();
    kit::group(ui, "Find text art", |ui| {
        page.art.filter.show(ui, &mut page.typing);
        let takes = |art: &&&TextArt| page.art.filter.takes(art);
        let library: Vec<&TextArt> = art::library().iter().collect();
        let found = own.iter().chain(&library).filter(takes).count();
        kit::hint(
            ui,
            &match found {
                0 => "No picture matches.".to_owned(),
                found if found == total => format!("{total} pictures"),
                found => format!("{found} of {total} pictures"),
            },
        );
    });
    let own: Vec<&TextArt> = own
        .into_iter()
        .filter(|art| page.art.filter.takes(art))
        .collect();
    if !own.is_empty() {
        kit::group(ui, "Your pictures", |ui| {
            for art in &own {
                let in_use = matches!(used, Some(ArtSource::Piece(id)) if *id == art.id);
                card(ui, &art.name, in_use, art, colors, |ui| {
                    let field = format!("Name of {}", art.id.0);
                    if let Some(name) = page.typing.field(ui, &field, &art.name, 160.0)
                        && !name.trim().is_empty()
                    {
                        let rename = Change::RenamePicture(art.id.clone(), name);
                        out.push(Request::Apply(rename));
                    }
                    if kit::button(ui, "Use on start screen").clicked() {
                        use_on_start(
                            page,
                            settings,
                            template,
                            ArtSource::Piece(art.id.clone()),
                            art,
                            out,
                        );
                    }
                    if kit::button(ui, "Remove").clicked() {
                        out.push(Request::Apply(Change::RemovePicture(art.id.clone())));
                    }
                    let mut focus = art.focus;
                    let list = format!("Best point of {}", art.id.0);
                    best_point(ui, &list, &mut focus);
                    if focus != art.focus {
                        let point = Change::SetPictureFocus(art.id.clone(), focus);
                        out.push(Request::Apply(point));
                    }
                });
            }
        });
    }
    kit::group(ui, "Library", |ui| {
        let theme_art = &themes::current(settings).art;
        let theme_art = screen::find_art(settings, theme_art);
        if let Some(art) = theme_art.filter(|_| !page.art.filter.narrows()) {
            let in_use = used == Some(&ArtSource::Theme);
            grid(ui, &[art], |ui, art| {
                card(ui, "Follow the theme", in_use, art, colors, |ui| {
                    if kit::button(ui, "Use on start screen").clicked() {
                        use_on_start(page, settings, template, ArtSource::Theme, art, out);
                    }
                });
            });
        }
        let mut none = true;
        for (group, label) in THEMES {
            let pieces: Vec<&TextArt> = art::library()
                .iter()
                .filter(|a| a.theme == group && page.art.filter.takes(a))
                .collect();
            if pieces.is_empty() {
                continue;
            }
            none = false;
            ui.add_space(6.0);
            ui.label(egui::RichText::new(label).color(kit::TEXT).strong());
            grid(ui, &pieces, |ui, art| {
                let in_use = matches!(used, Some(ArtSource::Piece(id)) if *id == art.id);
                card(ui, &art.name, in_use, art, colors, |ui| {
                    if kit::button(ui, "Use on start screen").clicked() {
                        use_on_start(
                            page,
                            settings,
                            template,
                            ArtSource::Piece(art.id.clone()),
                            art,
                            out,
                        );
                    }
                });
            });
        }
        if none {
            kit::hint(ui, "No picture in the library matches.");
        }
    });
}

/// The options, a preview of each waiting picture, and the buttons that add them.
fn pending(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    colors: &ThemeColors,
    out: &mut Vec<Request>,
) {
    let mut next = page.art.options;
    kit::row(ui, "Width", |ui| {
        let slider = egui::Slider::new(&mut next.width, MIN_PICTURE_WIDTH..=MAX_PICTURE_WIDTH)
            .suffix(" cells");
        let response = ui.add(slider);
        kit::ring(ui, &response);
    });
    kit::row(ui, "Characters", |ui| {
        let styles = [
            (ArtStyle::Symbols, "Symbols"),
            (ArtStyle::Blocks, "Blocks"),
            (ArtStyle::Braille, "Braille"),
        ];
        for (style, label) in styles {
            if kit::choice(ui, next.style == style, label).clicked() {
                next.style = style;
            }
        }
    });
    kit::row(ui, "Colours", |ui| {
        let paints = [
            (ArtPaint::Theme, "From the picture"),
            (ArtPaint::Accent, "Accent"),
            (ArtPaint::Text, "Text"),
        ];
        for (paint, label) in paints {
            if kit::choice(ui, next.paint == paint, label).clicked() {
                next.paint = paint;
            }
        }
    });
    kit::row(ui, "Contrast", |ui| {
        let slider = egui::Slider::new(&mut next.contrast, 50..=250).suffix("%");
        let response = ui.add(slider);
        kit::ring(ui, &response);
    });
    kit::row(ui, "Blank below", |ui| {
        let slider = egui::Slider::new(&mut next.threshold, 0..=80).suffix("%");
        let response = ui.add(slider);
        kit::ring(ui, &response);
    });
    kit::switch(ui, &mut next.invert, "Invert light and dark");
    if next != page.art.options {
        page.art.options = next;
        page.art.revision += 1;
    }
    let ready = page.art.converted_revision == page.art.revision;

    let good = |w: &Pending| matches!(page.art.converted.get(&w.file), Some(Ok(_)));
    let count = page.art.pending.iter().filter(|w| good(w)).count();
    ui.horizontal(|ui| {
        let label = if count > 1 {
            format!("Add {count} to the library")
        } else {
            "Add to the library".into()
        };
        if kit::button_if(ui, ready && count > 0, &label).clicked() {
            add(settings, &page.art, out);
            let kept = if count > 1 { "pictures" } else { "picture" };
            page.say(format!("Added {count} {kept}."), false);
            page.art.pending.clear();
            page.art.converted.clear();
        }
        if kit::button(ui, "Cancel").clicked() {
            page.art.pending.clear();
            page.art.converted.clear();
        }
    });
    let mut dropped = None;
    for (i, waiting) in page.art.pending.iter_mut().enumerate() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let field = format!("Name of picture {}", i + 1);
            if let Some(name) = page.typing.field(ui, &field, &waiting.name, 200.0) {
                waiting.name = name.chars().take(MAX_PICTURE_NAME).collect();
            }
            if kit::button(ui, "Leave out").clicked() {
                dropped = Some(i);
            }
        });
        match page.art.converted.get(&waiting.file) {
            Some(Ok(pieces)) => {
                if let Some(art) = pieces.first() {
                    let sizes: Vec<String> = pieces
                        .iter()
                        .map(|p| format!("{}×{}", p.columns, p.rows))
                        .collect();
                    draw(ui, art, colors);
                    kit::hint(ui, &format!("Sizes: {}", sizes.join(", ")));
                    ui.horizontal(|ui| {
                        let list = format!("Best point of picture {}", i + 1);
                        best_point(ui, &list, &mut waiting.focus);
                    });
                }
            }
            Some(Err(why)) => kit::warning(ui, why),
            None => kit::hint(ui, "Drawing…"),
        }
    }
    if let Some(i) = dropped {
        let gone = page.art.pending.remove(i);
        page.art.converted.remove(&gone.file);
        page.art.revision += 1;
    }
}

/// `name` in lower case letters, digits and hyphens.
fn slug(name: &str) -> String {
    let plain: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    words.join("-")
}

/// Adds the pictures that converted, each with its own ids.
fn add(settings: &Settings, state: &State, out: &mut Vec<Request>) {
    let mut taken: HashSet<String> = settings
        .own_art
        .iter()
        .chain(art::library())
        .map(|a| a.id.0.clone())
        .collect();
    for waiting in &state.pending {
        let Some(Ok(pieces)) = state.converted.get(&waiting.file) else {
            continue;
        };
        let stem = format!("own-{}", slug(&waiting.name));
        let mut base = stem.clone();
        let mut n = 2u32;
        while [String::new(), ".large".into(), ".small".into()]
            .iter()
            .any(|suffix| taken.contains(&format!("{base}{suffix}")))
        {
            base = format!("{stem}-{n}");
            n += 1;
        }
        let rename = |id: &ArtId| ArtId::new(id.0.replacen(PREVIEW_ID, &base, 1));
        let name = match waiting.name.trim() {
            "" => "Picture",
            name => name,
        };
        // The smallest first, so that no piece names one that is not there yet.
        let added = pieces.iter().rev().map(|piece| {
            let mut piece = piece.clone();
            piece.id = rename(&piece.id);
            piece.fallback = piece.fallback.as_ref().map(&rename);
            piece.name = name.into();
            piece.focus = waiting.focus;
            taken.insert(piece.id.0.clone());
            piece
        });
        out.push(Request::Apply(Change::AddPicture(added.collect())));
    }
}

/// The user's pictures, without the smaller versions that another one falls back to.
fn own_pictures(settings: &Settings) -> Vec<&TextArt> {
    let smaller: HashSet<&ArtId> = settings
        .own_art
        .iter()
        .filter_map(|a| a.fallback.as_ref())
        .collect();
    let main = |a: &&TextArt| !smaller.contains(&a.id);
    settings.own_art.iter().filter(main).collect()
}

/// What the art piece of `template` shows.
fn art_source(template: &Template) -> Option<&ArtSource> {
    template.pieces.iter().find_map(|p| match &p.kind {
        PieceKind::Art { source, .. } if p.visible => Some(source),
        _ => None,
    })
}

/// The change that puts `art` in the art piece of `template`, adding one where it has none.
fn placed(template: &Template, size: SizeClass, source: ArtSource, art: &TextArt) -> Change {
    let design = size.design_columns();
    let left = |centre: u16| {
        let most = design.saturating_sub(art.columns);
        centre.saturating_sub(art.columns / 2).min(most)
    };
    let there = template
        .pieces
        .iter()
        .find(|p| matches!(p.kind, PieceKind::Art { .. }));
    let edit = match there {
        Some(piece) => {
            let mut piece = piece.clone();
            if let PieceKind::Art {
                source: shown,
                color,
                crop,
                size,
                ..
            } = &mut piece.kind
            {
                *shown = source;
                *color = ArtColor::Theme;
                *crop = Crop::default();
                *size = None;
            }
            piece.visible = true;
            // A wider picture widens the piece around its middle.
            if art.columns > piece.width {
                piece.x = left(piece.x + piece.width / 2);
                piece.width = art.columns;
            }
            piece.height = art.rows;
            SizeEdit::UpdatePiece(piece)
        }
        None => SizeEdit::AddPiece(Piece {
            id: PieceId::new("art"),
            visible: true,
            x: left(design / 2),
            y: 0,
            width: art.columns,
            height: art.rows,
            kind: PieceKind::Art {
                source,
                charset: Charset::default(),
                color: ArtColor::Theme,
                crop: Crop::default(),
                size: None,
                frame: None,
                widest: None,
            },
        }),
    };
    Change::EditTemplate(template.id.clone(), TemplateEdit::At(size, edit))
}

fn use_on_start(
    page: &mut SettingsUi,
    settings: &Settings,
    template: Option<&Template>,
    source: ArtSource,
    art: &TextArt,
    out: &mut Vec<Request>,
) {
    let Some(template) = template else {
        return;
    };
    let size = page.layout.chosen();
    let size = size.unwrap_or_else(|| page.opening_size(settings));
    out.push(Request::Apply(placed(template, size, source, art)));
    let shown = match size {
        SizeClass::Large => "Set for the Large size only, used from 160 columns.",
        SizeClass::Wide => "New windows show it on their start screen.",
        SizeClass::Medium => "Set for the Medium size only, as chosen under Layout.",
        SizeClass::Small => "Set for the Small size only, as chosen under Layout.",
    };
    page.say(shown, false);
}

/// Narrow pieces two to a row, wide ones alone.
fn grid(ui: &mut Ui, pieces: &[&TextArt], mut one: impl FnMut(&mut Ui, &TextArt)) {
    let two = ui.available_width() >= 540.0;
    let narrow = |a: &TextArt| two && a.columns <= 40;
    let mut rest = pieces;
    while let Some((first, mut after)) = rest.split_first() {
        if narrow(first) {
            ui.columns(2, |columns| {
                one(&mut columns[0], first);
                if let Some((second, others)) = after.split_first().filter(|(s, _)| narrow(s)) {
                    one(&mut columns[1], second);
                    after = others;
                }
            });
        } else {
            one(ui, first);
        }
        rest = after;
    }
}

fn card(
    ui: &mut Ui,
    title: &str,
    in_use: bool,
    art: &TextArt,
    colors: &ThemeColors,
    actions: impl FnOnce(&mut Ui),
) {
    let edge = if in_use { kit::TEXT } else { kit::LINE };
    Frame::new()
        .stroke(Stroke::new(1.0, edge))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).color(kit::TEXT));
                if in_use {
                    ui.label(egui::RichText::new("in use").small().color(kit::DIM));
                }
            });
            draw(ui, art, colors);
            let size = match art.size {
                ArtSize::Small => "Small",
                ArtSize::Large => "Large",
                ArtSize::Full => "Full",
            };
            let technique = match art.technique {
                Technique::AsciiShading => "symbols",
                Technique::Braille => "braille",
                Technique::BlockShading => "blocks",
                Technique::LineDrawing => "lines",
            };
            let moving = if art.moves() { ", moving" } else { "" };
            let meta = format!("{size} {}×{}, {technique}{moving}", art.columns, art.rows);
            kit::hint(ui, &meta);
            ui.horizontal_wrapped(actions);
        });
}

/// The piece on the theme's background, as large as the room allows.
fn draw(ui: &mut Ui, art: &TextArt, colors: &ThemeColors) {
    let room = ui.available_width();
    // A tall piece is drawn smaller, so that what is below it stays in reach.
    let fits = (room - 12.0) / f32::from(art.columns.max(1));
    let wide = fits.min(150.0 / f32::from(art.rows.max(1))).clamp(1.0, 7.2);
    let tall = wide * 2.0;
    let size = vec2(room, f32::from(art.rows) * tall + 12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let label = format!("Text art: {}", art.name);
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 0.0, color(colors.background));
    let left = rect.left() + ((room - f32::from(art.columns) * wide) / 2.0).max(0.0);
    let font = FontId::monospace(wide / CELL_ADVANCE);
    let moves = art.moves().then_some(art.frame_ms);
    let (lines, roles) = art.at(screen::moment(ui, moves));
    for (row, (line, roles)) in lines.iter().zip(roles).enumerate() {
        let y = rect.top() + 6.0 + row as f32 * tall;
        for (col, (ch, code)) in line.chars().zip(roles.chars()).enumerate() {
            let at = pos2(left + col as f32 * wide, y);
            let role = ColorRole::from_art_code(code).unwrap_or(ColorRole::Text);
            let ink = color(colors.role(role));
            // The font has no braille: its dots are painted.
            if screen::is_braille(ch) {
                screen::dots(&painter, at, wide, ch, ink);
            } else if ch != ' ' {
                // One at a time: the font would join `==` or `++` into one sign.
                let middle = at + vec2(wide / 2.0, tall / 2.0);
                painter.text(middle, egui::Align2::CENTER_CENTER, ch, font.clone(), ink);
            }
        }
    }
}
