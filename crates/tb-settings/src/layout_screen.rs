//! The start screen as Settings shows it: the real layout and drawing of `tb-core`, with sample
//! values, and the way back from a place on screen to the position a piece is saved with.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Vec2, pos2, vec2};
use tb_core::art::{self, TextArt};
use tb_core::builtin;
use tb_core::geom::{CELL_ADVANCE, GridSize};
use tb_core::id::{ArtId, PieceId};
use tb_core::layout::{self, Area, Placed};
use tb_core::settings::Settings;
use tb_core::start::{self, Canvas, CommandValues, Screen, WIDE_REST};
use tb_core::template::{
    ArtSource, DESIGN_COLUMNS, Field, Fill, LARGE_COLUMNS, LARGE_ROWS, Layout, LayoutMode,
    MAX_PIECE_X, MAX_PIECE_Y, Piece, PieceKind, SizeClass, StackAlign, Template,
};
use tb_core::theme::Theme;

use crate::kit::color;
use crate::{Composer, themes};

pub fn is_builtin(template: &Template) -> bool {
    builtin::templates().iter().any(|t| t.id == template.id)
}

/// The template in use. A file that names a missing one has been repaired by the store.
pub fn current(settings: &Settings) -> &Template {
    settings
        .find_template(&settings.template)
        .unwrap_or_else(|| builtin::default_template())
}

/// `template` as Settings edits its `size`. An automatic size is shown as the arrangement that its
/// first edit gives it, so that nothing moves then. That arrangement is put in every field that
/// drawing and editing read.
pub fn sized(template: &Template, size: SizeClass, settings: &Settings) -> Template {
    let own = match size {
        SizeClass::Wide => return template.clone(),
        SizeClass::Large => template.large.as_ref(),
        SizeClass::Medium => template.medium.as_ref(),
        SizeClass::Small => template.small.as_ref(),
    };
    let own = own
        .cloned()
        .unwrap_or_else(|| settings.settled(template, size));
    Template {
        id: template.id.clone(),
        name: template.name.clone(),
        note: template.note.clone(),
        layout: own.layout,
        pieces: own.pieces.clone(),
        large: Some(own.clone()),
        medium: Some(own.clone()),
        small: Some(own),
    }
}

/// What the fields say in Settings: made up, so that no detail of this computer is shown.
pub fn sample_values() -> HashMap<Field, String> {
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
        (CpuUse, "7%"),
        (CpuTemp, "48 °C"),
        (Gpu, "Sample GPU"),
        (GpuUse, "3%"),
        (GpuTemp, "41 °C"),
        (Memory, "3.1 GiB / 16 GiB"),
        (Disk, "120 GiB / 512 GiB"),
        (DiskName, "Sample SSD 512GB"),
        (NetDown, "1.2 MiB/s"),
        (NetUp, "80.0 KiB/s"),
        (NetReceived, "1.5 GiB"),
        (NetSent, "240.0 MiB"),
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

pub(crate) fn cell_width(settings: &Settings) -> f32 {
    f32::from(settings.font_size) * CELL_ADVANCE
}

pub fn area(template: &Template, settings: &Settings, columns: u16) -> Area {
    layout::area(template, columns, cell_width(settings))
}

/// Where a frame of Settings keeps whether moving art may move in it.
fn motion() -> egui::Id {
    egui::Id::unique("start screen motion")
}

pub fn allow_motion(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(motion(), on));
}

/// The milliseconds to draw art at whose frames show for `frame_ms`, and asks for the next frame.
/// 0 where motion is off or the art stands still.
pub fn moment(ui: &egui::Ui, frame_ms: Option<u16>) -> u64 {
    let on = ui.data(|d| d.get_temp(motion())).unwrap_or(false);
    let Some(frame) = frame_ms.filter(|_| on) else {
        return 0;
    };
    let next = std::time::Duration::from_millis(frame.into());
    ui.ctx().request_repaint_after(next);
    (ui.input(|i| i.time) * 1000.0) as u64
}

/// Where a frame of Settings keeps what the previews say for the allowed commands.
fn allowed_commands() -> egui::Id {
    egui::Id::unique("start screen commands")
}

/// Previews say that an allowed command prints something, and of the others that they are not
/// allowed. No command runs here.
pub fn preview_commands(ctx: &egui::Context, allowed: &BTreeSet<String>) {
    // As long as what a line without permission says, so that the box keeps its size.
    let sample = || Some("what it prints here".to_owned());
    let values: CommandValues = allowed.iter().map(|c| (c.clone(), sample())).collect();
    ctx.data_mut(|d| d.insert_temp(allowed_commands(), Arc::new(values)));
}

/// [`compose_at`] for the frame that moving art shows now, with no art giving way.
pub fn compose_now(
    ui: &egui::Ui,
    template: &Template,
    settings: &Settings,
    columns: u16,
) -> Canvas {
    compose_in(ui, template, settings, columns, u16::MAX)
}

/// [`compose_now`] for a canvas, in the rows of the window it stands for.
pub fn compose_canvas(
    ui: &egui::Ui,
    template: &Template,
    settings: &Settings,
    columns: u16,
) -> Canvas {
    let rows = window_rows(columns).unwrap_or(u16::MAX);
    compose_in(ui, template, settings, columns, rows)
}

fn compose_in(
    ui: &egui::Ui,
    template: &Template,
    settings: &Settings,
    columns: u16,
    rows: u16,
) -> Canvas {
    let theme_art = &themes::current(settings).art;
    let pace = start::pace(template, theme_art, &settings.own_art);
    let time = moment(ui, pace);
    compose_at(template, settings, columns, rows, time, &previewed(ui))
}

/// What the allowed commands say in the previews of this frame.
fn previewed(ui: &egui::Ui) -> Arc<CommandValues> {
    let commands = ui.data(|d| d.get_temp(allowed_commands()));
    commands.unwrap_or_default()
}

/// The rows of the window that a canvas of `columns` stands for. Only the large size has them: its
/// pictures get lower to fit (BH-start-55).
pub fn window_rows(columns: u16) -> Option<u16> {
    (SizeClass::of(columns) == SizeClass::Large).then_some(LARGE_ROWS)
}

/// What the canvas of the large size shows of `template`, with moving art at its first frame and no
/// command allowed: the cells that a terminal of 200 by 56 shows (BH-set-15).
pub fn large_canvas(template: &Template, settings: &Settings) -> Canvas {
    let shown = sized(template, SizeClass::Large, settings);
    let commands = CommandValues::new();
    compose_at(&shown, settings, LARGE_COLUMNS, LARGE_ROWS, 0, &commands)
}

/// The start screen at `columns` with moving art at its first frame.
fn compose(template: &Template, settings: &Settings, columns: u16) -> Canvas {
    let commands = CommandValues::new();
    compose_at(template, settings, columns, u16::MAX, 0, &commands)
}

/// The start screen at `columns` in a window of `rows`. With `u16::MAX` no art gives way.
fn compose_at(
    template: &Template,
    settings: &Settings,
    columns: u16,
    rows: u16,
    time_ms: u64,
    commands: &CommandValues,
) -> Canvas {
    let mut values = sample_values();
    if rows != u16::MAX {
        values.insert(Field::TerminalSize, format!("{columns}×{rows}"));
    }
    let screen = Screen {
        template,
        columns,
        rows,
        cell_width: cell_width(settings),
        theme_art: &themes::current(settings).art,
        own_art: &settings.own_art,
        values: &values,
        time_ms,
    };
    let narrowest = settings.narrowest_box;
    start::compose_narrowest_with(&screen, &values, commands, commands, narrowest)
}

/// `template` as a view of `view` cells shows it, with the values Settings shows and moving art at
/// the frame of now. `as_in` is the terminal's own way to compose it.
pub fn compose_view(
    ui: &egui::Ui,
    template: &Template,
    settings: &Settings,
    view: GridSize,
    as_in: Composer,
) -> Canvas {
    let theme_art = &themes::current(settings).art;
    let pace = start::pace(template, theme_art, &settings.own_art);
    let mut values = sample_values();
    values.insert(Field::TerminalSize, format!("{}×{}", view.cols, view.rows));
    let screen = Screen {
        template,
        columns: view.cols,
        rows: view.rows,
        cell_width: cell_width(settings),
        theme_art,
        own_art: &settings.own_art,
        values: &values,
        time_ms: moment(ui, pace),
    };
    as_in(&screen, &previewed(ui), settings.narrowest_box)
}

/// The art the user made, then the pieces of the library, as the start screen looks them up.
pub fn all_art(settings: &Settings) -> impl Iterator<Item = &TextArt> {
    settings.own_art.iter().chain(art::library())
}

pub fn find_art<'a>(settings: &'a Settings, id: &ArtId) -> Option<&'a TextArt> {
    let own = settings.own_art.iter().find(|a| &a.id == id);
    own.or_else(|| art::find(id))
}

/// The piece of art that `source` names with the theme in use.
pub fn art_of<'a>(settings: &'a Settings, source: &ArtSource) -> Option<&'a TextArt> {
    let id = match source {
        ArtSource::Theme => &themes::current(settings).art,
        ArtSource::Piece(id) => id,
    };
    find_art(settings, id)
}

/// The room a piece takes when `width` columns are offered to it, as `compose` sizes it. `may_crop`
/// is [`start::may_crop`] of the piece in its template.
fn size(piece: &Piece, settings: &Settings, width: u16, may_crop: bool) -> Option<GridSize> {
    // A frame is round the picture, so the picture gets what is left of the width.
    let width = piece.kind.inner(GridSize::new(width, 0)).cols;
    match &piece.kind {
        PieceKind::Art {
            crop,
            size: Some(size),
            source,
            ..
        } => {
            let whole = art_of(settings, source)?;
            let (size, crop) = if may_crop {
                start::fit_readable(whole, &settings.own_art, *size, *crop, width, u16::MAX)?
            } else {
                start::fit(*size, *crop, width, u16::MAX)?
            };
            Some(piece.kind.outer(crop.of(size.cells())))
        }
        PieceKind::Art { source, crop, .. } => {
            let whole = art_of(settings, source)?;
            let mut art = whole;
            for _ in 0..8 {
                let part = whole.crop_in(*crop, art).of(art.cells());
                if part.cols <= width {
                    return Some(piece.kind.outer(part));
                }
                let smaller = art.fallback.as_ref();
                let Some(smaller) = smaller.and_then(|id| find_art(settings, id)) else {
                    break;
                };
                art = smaller;
            }
            let crop = start::cropped(art, whole.crop_in(*crop, art), width)?;
            may_crop.then(|| piece.kind.outer(crop.of(art.cells())))
        }
        PieceKind::Text(_) => {
            // The box alone, in a window of just that width, is the block `compose` draws.
            let alone = Template::new(
                tb_core::id::TemplateId::new("measure"),
                String::new(),
                one_column(),
                vec![Piece {
                    visible: true,
                    x: 0,
                    y: 0,
                    width: DESIGN_COLUMNS,
                    ..piece.clone()
                }],
            );
            let rows = compose(&alone, settings, width).rows().len() as u16;
            (rows > 0).then(|| GridSize::new(width, rows))
        }
    }
}

/// A layout whose pieces can take all of any window, past the columns of the wide size.
pub fn one_column() -> Layout {
    Layout {
        mode: LayoutMode::Stacked,
        stack_align: StackAlign::Left,
        ..Layout::default()
    }
}

/// Sizes already measured, so that trying many positions draws each box once for each width.
type Sizes = HashMap<(PieceId, u16), Option<GridSize>>;

fn place(template: &Template, settings: &Settings, columns: u16, sizes: &mut Sizes) -> Vec<Placed> {
    let narrowest = settings.narrowest_box;
    let cell = cell_width(settings);
    layout::place_narrowest(template, columns, cell, narrowest, |piece, width| {
        *sizes.entry((piece.id.clone(), width)).or_insert_with(|| {
            let may_crop = match &piece.kind {
                PieceKind::Art { crop, .. } => start::may_crop(template, *crop),
                PieceKind::Text(_) => false,
            };
            size(piece, settings, width, may_crop)
        })
    })
}

/// The piece shows a picture that is words, which gets smaller in place of cropped.
pub(crate) fn is_lettering(settings: &Settings, piece: &Piece) -> bool {
    let PieceKind::Art { source, .. } = &piece.kind else {
        return false;
    };
    art_of(settings, source).is_some_and(|picture| art::is_lettering(&picture.id))
}

/// Where each visible piece is drawn by [`compose`].
pub fn placements(template: &Template, settings: &Settings, columns: u16) -> Vec<Placed> {
    place(template, settings, columns, &mut Sizes::new())
}

/// Where each piece is on the canvas: [`placements`], with the pictures as low as a large size
/// that is too tall for its window draws them. Positions are edited in [`placements`].
pub fn drawn_placements(template: &Template, settings: &Settings, columns: u16) -> Vec<Placed> {
    let mut placed = placements(template, settings, columns);
    let large = template.drawn(columns) == SizeClass::Large;
    if let Some(rows) = window_rows(columns).filter(|_| large) {
        let arranged = template.at(SizeClass::Large);
        let most = rows.saturating_sub(2);
        layout::lower(&mut placed, most, arranged.layout, arranged.pieces, |at| {
            let piece = arranged.pieces.iter().find(|p| p.id == at.piece);
            piece.is_some_and(|p| is_lettering(settings, p))
        });
    }
    placed
}

/// `template` with `piece` in the place of the piece that has its id.
pub fn with(template: &Template, piece: &Piece) -> Template {
    let mut next = template.clone();
    let others = next.large.iter_mut().chain(&mut next.medium);
    let others = others.chain(&mut next.small);
    let all = others
        .map(|own| &mut own.pieces)
        .chain(std::iter::once(&mut next.pieces));
    for pieces in all {
        if let Some(old) = pieces.iter_mut().find(|p| p.id == piece.id) {
            *old = piece.clone();
        }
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
    // In one column the place is not the piece's to say.
    if area.stacked {
        return piece.clone();
    }
    let design = SizeClass::of(columns).design_columns();
    let relative = u32::from(col.saturating_sub(area.left));
    let guess =
        (relative * u32::from(design) + u32::from(area.width) / 2) / u32::from(area.width.max(1));
    let guess = (guess as u16).min(MAX_PIECE_X);
    let mut trial = with(template, piece);
    let mut sizes = Sizes::new();
    let mut best: Option<(u32, u16, u16)> = None;
    'near: for away in 0..=MAX_PIECE_X {
        for x in [guess.checked_sub(away), Some(guess + away)] {
            let Some(x) = x.filter(|x| *x <= MAX_PIECE_X) else {
                continue;
            };
            trial = with(
                &trial,
                &Piece {
                    x,
                    y: row,
                    ..piece.clone()
                },
            );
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
        (saved.x, saved.y) = (x, landed.min(MAX_PIECE_Y));
    }
    saved
}

/// The height of a row of the terminal font whose cells are `width` wide, and the font.
pub fn font(painter: &Painter, width: f32) -> (FontId, f32) {
    let font = FontId::monospace(width / CELL_ADVANCE);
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
