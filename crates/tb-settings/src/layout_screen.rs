//! The start screen as Settings shows it: the real layout and drawing of `tb-core`, with sample
//! values, and the way back from a place on screen to the position a piece is saved with.

use std::collections::HashMap;

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Vec2, pos2, vec2};
use tb_core::art::{self, TextArt};
use tb_core::builtin;
use tb_core::geom::GridSize;
use tb_core::id::{ArtId, PieceId};
use tb_core::layout::{self, Area, Placed};
use tb_core::settings::Settings;
use tb_core::start::{self, Canvas, Screen, WIDE_REST};
use tb_core::template::{
    ArtSource, DESIGN_COLUMNS, Field, Fill, Layout, LayoutMode, Piece, PieceKind, Template,
};
use tb_core::theme::Theme;

use crate::kit::color;
use crate::themes;

/// The furthest column and row a piece can be saved at.
pub const MAX_X: u16 = 170;
pub const MAX_Y: u16 = 200;

/// The width of a cell of the terminal font for each point of its size, as `tb-app` takes it.
const CELL_PER_SIZE: f32 = 0.6;

pub fn is_builtin(template: &Template) -> bool {
    builtin::templates().iter().any(|t| t.id == template.id)
}

/// The template in use. A file that names a missing one has been repaired by the store.
pub fn current(settings: &Settings) -> &Template {
    settings
        .find_template(&settings.template)
        .unwrap_or(&builtin::templates()[2])
}

/// What the fields say in Settings: made up, so that no detail of this computer is shown.
fn sample_values() -> HashMap<Field, String> {
    use Field::*;
    [
        (App, env!("CARGO_PKG_VERSION")),
        (Greeting, "Welcome, demo"),
        (User, "demo"),
        (Host, "demo-pc"),
        (Os, "Sample Linux x86_64"),
        (Kernel, "6.8.0"),
        (Shell, "bash 5.2"),
        (Cpu, "Sample CPU (8)"),
        (Gpu, "Sample GPU"),
        (Memory, "3.1 GiB / 16 GiB"),
        (Disk, "120 GiB / 512 GiB"),
        (Uptime, "2h 14m"),
        (Load, "0.20 0.15 0.10"),
        (Processes, "184"),
        (TerminalSize, "112×35"),
        (ThemeName, "Midnight"),
        (Date, "Monday 3 March"),
        (Tip, "Press / for commands."),
    ]
    .into_iter()
    .map(|(field, value)| (field, value.to_owned()))
    .collect()
}

fn cell_width(settings: &Settings) -> f32 {
    f32::from(settings.font_size) * CELL_PER_SIZE
}

pub fn area(template: &Template, settings: &Settings, columns: u16) -> Area {
    layout::area(&template.layout, columns, cell_width(settings))
}

/// The start screen at `columns`, in a view tall enough that no art gives way.
pub fn compose(template: &Template, settings: &Settings, columns: u16) -> Canvas {
    start::compose(&Screen {
        template,
        columns,
        rows: u16::MAX,
        cell_width: cell_width(settings),
        theme_art: &themes::current(settings).art,
        own_art: &settings.own_art,
        values: &sample_values(),
    })
}

/// The art the user made, then the pieces of the library, as the start screen looks them up.
pub fn all_art(settings: &Settings) -> impl Iterator<Item = &TextArt> {
    settings.own_art.iter().chain(art::library())
}

pub fn find_art<'a>(settings: &'a Settings, id: &ArtId) -> Option<&'a TextArt> {
    all_art(settings).find(|a| &a.id == id)
}

/// The piece of art that `source` names with the theme in use.
pub fn art_of<'a>(settings: &'a Settings, source: &ArtSource) -> Option<&'a TextArt> {
    let id = match source {
        ArtSource::Theme => &themes::current(settings).art,
        ArtSource::Piece(id) => id,
    };
    find_art(settings, id)
}

/// The room a piece takes when `width` columns are offered to it, as `compose` sizes it.
fn size(piece: &Piece, settings: &Settings, width: u16) -> Option<GridSize> {
    match &piece.kind {
        PieceKind::Art { source, .. } => {
            let mut art = art_of(settings, source)?;
            for _ in 0..8 {
                if art.columns <= width {
                    return Some(GridSize::new(art.columns, art.rows));
                }
                art = find_art(settings, art.fallback.as_ref()?)?;
            }
            None
        }
        PieceKind::Text(_) => {
            // The box alone, in a window of just that width, is the block `compose` draws.
            let alone = Template {
                layout: Layout {
                    mode: LayoutMode::Responsive,
                    stack_when_small: false,
                    ..Layout::default()
                },
                pieces: vec![Piece {
                    visible: true,
                    x: 0,
                    y: 0,
                    width: DESIGN_COLUMNS,
                    ..piece.clone()
                }],
                id: tb_core::id::TemplateId::new("measure"),
                name: String::new(),
            };
            let rows = compose(&alone, settings, width).rows().len() as u16;
            (rows > 0).then(|| GridSize::new(width, rows))
        }
    }
}

/// Sizes already measured, so that trying many positions draws each box once for each width.
type Sizes = HashMap<(PieceId, u16), Option<GridSize>>;

fn place(template: &Template, settings: &Settings, columns: u16, sizes: &mut Sizes) -> Vec<Placed> {
    layout::place(template, columns, cell_width(settings), |piece, width| {
        *sizes
            .entry((piece.id.clone(), width))
            .or_insert_with(|| size(piece, settings, width))
    })
}

/// Where each visible piece is drawn by [`compose`].
pub fn placements(template: &Template, settings: &Settings, columns: u16) -> Vec<Placed> {
    place(template, settings, columns, &mut Sizes::new())
}

/// `template` with `piece` in the place of the piece that has its id.
pub fn with(template: &Template, piece: &Piece) -> Template {
    let mut next = template.clone();
    if let Some(old) = next.pieces.iter_mut().find(|p| p.id == piece.id) {
        *old = piece.clone();
    }
    next
}

/// `piece` saved so that it is drawn with its left top at `col`, `row`. Where nothing can be, the
/// piece is saved where it lands, as near as the layout allows.
///
/// The layout scales columns, keeps centred art centred and moves boxes off art, so the column
/// that is saved is found by trying, nearest first.
pub fn settle(
    template: &Template,
    settings: &Settings,
    columns: u16,
    piece: &Piece,
    col: u16,
    row: u16,
) -> Piece {
    let area = area(template, settings, columns);
    let relative = u32::from(col.saturating_sub(area.left));
    let guess = (relative * u32::from(DESIGN_COLUMNS) + u32::from(area.width) / 2)
        / u32::from(area.width.max(1));
    let guess = (guess as u16).min(MAX_X);
    let mut trial = with(template, piece);
    let mut sizes = Sizes::new();
    let mut best: Option<(u32, u16, u16)> = None;
    'near: for away in 0..=MAX_X {
        for x in [guess.checked_sub(away), Some(guess + away)] {
            let Some(x) = x.filter(|x| *x <= MAX_X) else {
                continue;
            };
            if let Some(p) = trial.pieces.iter_mut().find(|p| p.id == piece.id) {
                (p.x, p.y) = (x, row);
            }
            let placed = place(&trial, settings, columns, &mut sizes);
            let Some(at) = placed.iter().find(|p| p.piece == piece.id) else {
                continue;
            };
            let off = u32::from(at.rect.origin.col.abs_diff(col))
                + u32::from(at.rect.origin.row.abs_diff(row));
            if best.is_none_or(|(least, ..)| off < least) {
                best = Some((off, x, at.rect.origin.row));
            }
            if off == 0 {
                break 'near;
            }
        }
    }
    let mut saved = piece.clone();
    if let Some((_, x, landed)) = best {
        (saved.x, saved.y) = (x, landed.min(MAX_Y));
    }
    saved
}

/// The height of a row of the terminal font whose cells are `width` wide, and the font.
pub fn font(painter: &Painter, width: f32) -> (FontId, f32) {
    let font = FontId::monospace(width / CELL_PER_SIZE);
    let height = painter.fonts_mut(|f| f.row_height(&font));
    (font, height)
}

/// The cells of `canvas` in the colours of `theme`, the first one at `at`.
pub fn paint(painter: &Painter, at: Pos2, canvas: &Canvas, cell: Vec2, theme: &Theme) {
    let (font, _) = font(painter, cell.x);
    let colors = &theme.colors;
    for (y, row) in canvas.rows().iter().enumerate() {
        let top = at.y + y as f32 * cell.y;
        if !painter
            .clip_rect()
            .y_range()
            .intersects(egui::Rangef::new(top, top + cell.y))
        {
            continue;
        }
        for (x, each) in row.iter().enumerate() {
            let left = at.x + x as f32 * cell.x;
            let fill = match each.fill {
                Fill::None => Color32::TRANSPARENT,
                Fill::Soft => color(colors.surface),
                Fill::Solid => color(colors.surface_high),
            };
            if fill != Color32::TRANSPARENT {
                let under = Rect::from_min_size(pos2(left, top), cell);
                painter.rect_filled(under, 0.0, fill);
            }
            if each.ch == ' ' || each.ch == WIDE_REST {
                continue;
            }
            let ink = color(colors.role(each.role));
            if is_braille(each.ch) {
                dots(painter, pos2(left, top), cell.x, each.ch, ink);
                continue;
            }
            let text = each.ch.to_string();
            painter.text(pos2(left, top), Align2::LEFT_TOP, &text, font.clone(), ink);
            if each.bold {
                let heavy = pos2(left, top) + vec2(0.4, 0.0);
                painter.text(heavy, Align2::LEFT_TOP, &text, font.clone(), ink);
            }
        }
    }
}

pub fn is_braille(ch: char) -> bool {
    ('\u{2800}'..='\u{28ff}').contains(&ch)
}

/// A braille character as its dots, in a cell `wide` across with its left top at `at`.
pub fn dots(painter: &Painter, at: Pos2, wide: f32, ch: char, ink: Color32) {
    let bits = u32::from(ch) - 0x2800;
    let places = [
        (0, 0),
        (0, 1),
        (0, 2),
        (1, 0),
        (1, 1),
        (1, 2),
        (0, 3),
        (1, 3),
    ];
    let side = (wide * 0.3).max(0.7);
    for (bit, (x, y)) in places.into_iter().enumerate() {
        if bits & (1 << bit) != 0 {
            let centre = at + vec2((x as f32 + 0.5) * wide / 2.0, (y as f32 + 0.5) * wide / 2.0);
            painter.rect_filled(Rect::from_center_size(centre, vec2(side, side)), 0.0, ink);
        }
    }
}
