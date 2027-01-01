//! The canvas of the Layout section: the start screen as it will be drawn, with each piece to
//! pick, drag and resize, by mouse and keyboard.

use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Key, Modifiers, Painter, Pos2, Rect, Response, Role,
    Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, style::ScrollAnimation, vec2,
};
use tb_core::change::SizeEdit;
use tb_core::geom::{CellRect, GridSize};
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    ArtSize, ArtSource, Crop, MAX_PIECE_HEIGHT, MAX_PIECE_WIDTH, MAX_PIECE_Y, Piece, PieceKind,
    SizeClass, Template, WideArt,
};

use crate::kit::{self, color};
use crate::{SettingsUi, layout_screen as screen, themes};

impl SettingsUi {
    /// The picture and size that a drag on the canvas shows and has not saved yet.
    pub fn dragged_art(&self) -> Option<(&ArtSource, ArtSize)> {
        match &self.layout.drag.as_ref()?.now.kind {
            PieceKind::Art { source, size, .. } => Some((source, (*size)?)),
            PieceKind::Text(_) => None,
        }
    }
}

/// The part of a piece that is dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle {
    Body,
    /// An edge or corner that changes the size: -1 the left or top side, 1 the right or bottom
    /// one, 0 neither.
    Size(i8, i8),
    /// An edge or corner of the part of a picture that shows.
    Crop(i8, i8),
    /// The picture under that part.
    Pan,
}

const BOX_GRIPS: [(i8, i8); 3] = [(1, 0), (0, 1), (1, 1)];
/// The edges first, so that a corner wins where they meet.
const PICTURE_GRIPS: [(i8, i8); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

/// The cells of the picture that `source` names, as drawn and as `size` asks.
pub(crate) fn cells(
    settings: &Settings,
    source: &ArtSource,
    size: Option<ArtSize>,
) -> Option<(GridSize, GridSize)> {
    let own = screen::art_of(settings, source)?.cells();
    let at = size.map_or(own, |s| ArtSize::new(s.columns, s.rows).cells());
    Some((own, at))
}

/// Gives the picture of `kind`, whose part that shows is drawn in `shown` cells, the size at which
/// that part is `wanted`.
pub(crate) fn resize(settings: &Settings, kind: &mut PieceKind, shown: GridSize, wanted: GridSize) {
    if wanted == shown {
        return;
    }
    let PieceKind::Art {
        source, crop, size, ..
    } = kind
    else {
        return;
    };
    let Some((own, at)) = cells(settings, source, *size) else {
        return;
    };
    // Not `shown`: a smaller version, or a picture shrunk to the window, is drawn in fewer cells
    // than the part that the crop leaves of `at`.
    let part = crop.of(at);
    let next = ArtSize::new(
        by(at.cols, wanted.cols, part.cols),
        by(at.rows, wanted.rows, part.rows),
    );
    let cut = crop.scaled(at, next.cells());
    // Rounding the crop can take or leave a cell. The size gives it, so that the part is as asked.
    let next = ArtSize::new(
        wanted.cols.saturating_add(cut.left + cut.right),
        wanted.rows.saturating_add(cut.top + cut.bottom),
    );
    *crop = cut;
    *size = (next.cells() != own).then_some(next);
}

/// `whole * wanted / part`, rounded.
fn by(whole: u16, wanted: u16, part: u16) -> u16 {
    let v = (u32::from(whole) * u32::from(wanted) + u32::from(part) / 2) / u32::from(part.max(1));
    u16::try_from(v).unwrap_or(u16::MAX)
}

/// The part wanted of a picture of `at` cells that shows `shown`, after dragging the grip
/// (`gx`, `gy`) by `dcol` and `drow`. With `keep`, a corner keeps the proportions.
fn dragged_to(
    at: GridSize,
    shown: GridSize,
    (gx, gy): (i8, i8),
    (dcol, drow): (i32, i32),
    keep: bool,
    widest: u16,
) -> GridSize {
    let to = |v: u16, by: i32, most: u16| (i32::from(v) + by).clamp(1, i32::from(most)) as u16;
    let mut wanted = GridSize::new(
        to(shown.cols, i32::from(gx) * dcol, widest),
        to(shown.rows, i32::from(gy) * drow, MAX_PIECE_HEIGHT),
    );
    if keep && gx != 0 && gy != 0 {
        let part = |now: u16, was: u16| f32::from(now) / f32::from(was.max(1));
        let (across, down) = (part(wanted.cols, shown.cols), part(wanted.rows, shown.rows));
        // The side that was dragged further leads.
        let factor = if (across - 1.0).abs() >= (down - 1.0).abs() {
            across
        } else {
            down
        };
        // Both sides stop together at a limit.
        let least = part(ArtSize::MIN_COLUMNS, at.cols).max(part(ArtSize::MIN_ROWS, at.rows));
        // A piece holds the part that shows; the whole picture has the limit of a size.
        let most = part(MAX_PIECE_WIDTH.min(widest), shown.cols)
            .min(part(MAX_PIECE_HEIGHT, shown.rows))
            .min(part(ArtSize::MAX_CELLS, at.cols.max(at.rows)));
        let factor = factor.max(least).min(most.max(least));
        let times = |v: u16| (f32::from(v) * factor).round().max(1.0) as u16;
        wanted = GridSize::new(times(shown.cols), times(shown.rows));
    }
    wanted
}

/// A drag that has not ended: nothing is saved until it does, so that it is one step to undo.
#[derive(Debug)]
pub struct Drag {
    handle: Handle,
    /// Where on the canvas it was taken hold of.
    grab: Vec2,
    /// Where the piece was drawn then.
    from: CellRect,
    now: Piece,
    /// Round the pointer, for [`follow_down`].
    around: Option<Rect>,
}

/// The piece after `dcol` and `drow` cells of dragging `handle`, from where it was drawn. With
/// `keep`, the corner of a picture keeps its proportions.
#[allow(clippy::too_many_arguments)]
fn changed(
    template: &Template,
    settings: &Settings,
    columns: u16,
    piece: &Piece,
    from: CellRect,
    handle: Handle,
    dcol: i32,
    drow: i32,
    keep: bool,
) -> Piece {
    if (dcol, drow) == (0, 0) {
        return piece.clone();
    }
    let area = screen::area(template, settings, columns);
    let plus = |base: u16, by: i32, low: u16, high: u16| {
        (i32::from(base) + by).clamp(i32::from(low), i32::from(high)) as u16
    };
    let (mut col, mut row) = (from.origin.col, from.origin.row);
    // What stays of the picture keeps its place when a left or top edge moves.
    let moved = |now: u16, was: u16| i32::from(now) - i32::from(was);
    let last = area.left + area.width.saturating_sub(1);
    // A frame is part of the piece's rectangle, not of the picture in it.
    let outer = |part: GridSize| {
        let all = piece.kind.outer(part);
        (
            all.cols.min(MAX_PIECE_WIDTH),
            all.rows.min(MAX_PIECE_HEIGHT),
        )
    };
    let mut next = piece.clone();
    if let PieceKind::Art {
        source, crop, size, ..
    } = &mut next.kind
        && let Some((_, at)) = cells(settings, source, *size)
    {
        if let Some(cut) = cropped(crop.within(at), at, handle, dcol, drow) {
            if handle != Handle::Pan {
                col = plus(col, moved(cut.left, crop.left), area.left, last);
                row = plus(row, moved(cut.top, crop.top), 0, MAX_PIECE_Y);
            }
            *crop = cut;
            (next.width, next.height) = outer(cut.of(at));
            return screen::settle(template, settings, columns, &next, col, row);
        }
        if let Handle::Size(gx, gy) = handle {
            // The picture is resized so that the rectangle round it follows the pointer.
            let shown = piece.kind.inner(from.size);
            let widest = piece.kind.inner(GridSize::new(columns, 0)).cols;
            // The size the picture is drawn at, which the limits of a corner drag count in.
            let part = crop.of(at);
            let drawn = GridSize::new(
                by(at.cols, shown.cols, part.cols),
                by(at.rows, shown.rows, part.rows),
            );
            let wanted = dragged_to(drawn, shown, (gx, gy), (dcol, drow), keep, widest);
            resize(settings, &mut next.kind, shown, wanted);
            let PieceKind::Art {
                source, crop, size, ..
            } = &next.kind
            else {
                return next;
            };
            let Some((_, at)) = cells(settings, source, *size) else {
                return next;
            };
            let part = crop.of(at);
            let all = piece.kind.outer(part);
            if gx < 0 {
                col = plus(col, moved(from.size.cols, all.cols), area.left, last);
            }
            if gy < 0 {
                row = plus(row, moved(from.size.rows, all.rows), 0, MAX_PIECE_Y);
            }
            (next.width, next.height) = outer(part);
            return screen::settle(template, settings, columns, &next, col, row);
        }
    }
    match (&next.kind, handle) {
        (_, Handle::Body) => {
            col = plus(col, dcol, area.left, last);
            row = plus(row, drow, 0, MAX_PIECE_Y);
        }
        (PieceKind::Text(_), Handle::Size(gx, gy)) => {
            if gx > 0 && dcol != 0 {
                let cols = plus(from.size.cols, dcol, 1, u16::MAX);
                let of = SizeClass::of(columns).design_columns();
                let design = f32::from(cols) * f32::from(of) / f32::from(area.width);
                next.width = (design.round() as u16).clamp(10, MAX_PIECE_WIDTH);
            }
            if gy > 0 && drow != 0 {
                next.height = plus(from.size.rows, drow, 0, MAX_PIECE_HEIGHT);
            }
        }
        _ => {}
    }
    screen::settle(template, settings, columns, &next, col, row)
}

/// `crop` of a picture of `size` after dragging one of its edges, or the picture under it. `None`
/// for a handle that does not crop.
fn cropped(crop: Crop, size: GridSize, handle: Handle, dcol: i32, drow: i32) -> Option<Crop> {
    let to = |v: u16, by: i32, most: u16| (i32::from(v) + by).clamp(0, i32::from(most)) as u16;
    // One cell always stays.
    let across = size.cols.saturating_sub(1);
    let down = size.rows.saturating_sub(1);
    let mut next = crop;
    match handle {
        Handle::Crop(gx, gy) => {
            if gx < 0 {
                next.left = to(crop.left, dcol, across - crop.right);
            } else if gx > 0 {
                next.right = to(crop.right, -dcol, across - crop.left);
            }
            if gy < 0 {
                next.top = to(crop.top, drow, down - crop.bottom);
            } else if gy > 0 {
                next.bottom = to(crop.bottom, -drow, down - crop.top);
            }
        }
        Handle::Pan => {
            let (cols, rows) = (crop.left + crop.right, crop.top + crop.bottom);
            next.left = to(crop.left, -dcol, cols);
            next.right = cols - next.left;
            next.top = to(crop.top, -drow, rows);
            next.bottom = rows - next.top;
        }
        Handle::Body | Handle::Size(..) => return None,
    }
    Some(next)
}

pub fn name(template: &Template, piece: &Piece) -> String {
    let art = matches!(piece.kind, PieceKind::Art { .. });
    if let PieceKind::Text(text) = &piece.kind
        && !text.title.is_empty()
    {
        return text.title.clone();
    }
    let number = template
        .pieces
        .iter()
        .filter(|p| matches!(p.kind, PieceKind::Art { .. }) == art)
        .position(|p| p.id == piece.id)
        .map_or(1, |i| i + 1);
    match (art, number) {
        (true, 1) => "Art".into(),
        (true, n) => format!("Art {n}"),
        (false, n) => format!("Text box {n}"),
    }
}

/// The arrow keys pressed since the last frame, with Shift and without.
fn arrows(ui: &mut Ui) -> [(bool, i32, i32); 2] {
    ui.input_mut(|input| {
        // Shift first: a key without modifiers also matches when Shift is held.
        [(true, Modifiers::SHIFT), (false, Modifiers::NONE)].map(|(shift, mods)| {
            let mut count = |key| input.count_and_consume_key(mods, key) as i32;
            let col = count(Key::ArrowRight) - count(Key::ArrowLeft);
            let row = count(Key::ArrowDown) - count(Key::ArrowUp);
            (shift, col, row)
        })
    })
}

/// The canvas at `columns`. What it changed, if anything. With `cropping`, the edges of the picked
/// picture crop it and dragging it moves the picture under them.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    selected: &mut Option<PieceId>,
    drag: &mut Option<Drag>,
    settings: &Settings,
    template: &Template,
    columns: u16,
    cropping: bool,
) -> Option<SizeEdit> {
    // An undo can take away what is being dragged.
    if drag
        .as_ref()
        .is_some_and(|d| !template.pieces.iter().any(|p| p.id == d.now.id))
    {
        *drag = None;
    }
    let theme = themes::current(settings);
    let shown = drag
        .as_ref()
        .map_or_else(|| template.clone(), |d| screen::with(template, &d.now));
    let canvas = screen::compose_canvas(ui, &shown, settings, columns);
    let placed = screen::drawn_placements(&shown, settings, columns);
    // Where the pieces are before a low window crops its pictures: what edits count from.
    let design = screen::placements(&shown, settings, columns);
    let window = screen::window_rows(columns);
    let stacked = screen::area(&shown, settings, columns).stacked;
    let mut edit = None;

    kit::sideways(ui, "layout canvas", |ui| {
        // Room round the canvas for the ring of a piece at its edge.
        let room = Vec2::splat(kit::RING_REACH);
        let across = ui.available_width() - 2.0 * room.x;
        // The whole of the large window is seen at once, however small that makes it.
        let least = if window.is_some() { 1.0 } else { 5.0 };
        let width = (across / f32::from(columns)).clamp(least, 9.5);
        let (_, height) = screen::font(ui.painter(), width);
        let cell = vec2(width, height);
        let used = canvas.rows().len();
        let rows = match window {
            Some(window) if used + 2 <= usize::from(window) => usize::from(window),
            // Room under the lowest piece to drag another one into.
            Some(_) => used + 8,
            None => (used + 8).max(20),
        };
        let mark = window.map(|window| prompt_mark(used, window));
        let below = mark.map_or(0.0, |(row, _)| f32::from(row) * cell.y + MARK_HEIGHT);
        let tall = (rows as f32 * cell.y).max(below);
        let size = vec2(f32::from(columns) * cell.x, tall);
        let (outer, _) = ui.allocate_exact_size(size + 2.0 * room, Sense::hover());
        let area = outer.shrink2(room);
        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        painter.rect_filled(area, 0.0, color(theme.colors.background));
        let dot = color(theme.colors.faint).gamma_multiply(0.6);
        let visible = painter.clip_rect();
        // One dot in every cell, or in fewer where they would run together.
        let step = (5.0 / cell.x).ceil().max(1.0) as usize;
        for row in 0..rows {
            let y = area.top() + (row as f32 + 0.5) * cell.y;
            if !visible.y_range().contains(y) {
                continue;
            }
            for col in (0..columns).step_by(step) {
                let x = area.left() + (f32::from(col) + 0.5) * cell.x;
                painter.rect_filled(
                    Rect::from_center_size(pos2(x, y), Vec2::splat(1.0)),
                    0.0,
                    dot,
                );
            }
        }
        screen::paint(&painter, area.min, &canvas, cell, theme);
        // What is drawn over the canvas is in the theme's text colour, so that it shows on a
        // light background and a dark one.
        let ink = color(theme.colors.text);
        let behind = color(theme.colors.background);
        if let Some((row, label)) = mark {
            let y = area.top() + f32::from(row) * cell.y;
            draw_mark(&painter, area, y, label, color(theme.colors.accent));
        }

        let on_screen = |rect: CellRect| {
            Rect::from_min_size(
                area.min
                    + vec2(
                        f32::from(rect.origin.col) * cell.x,
                        f32::from(rect.origin.row) * cell.y,
                    ),
                vec2(
                    f32::from(rect.size.cols) * cell.x,
                    f32::from(rect.size.rows) * cell.y,
                ),
            )
        };
        if cropping
            && let Some(each) = placed.iter().find(|p| Some(&p.piece) == selected.as_ref())
            && let Some(piece) = shown.pieces.iter().find(|p| p.id == each.piece)
        {
            let inset = piece.kind.inset();
            let kept = on_screen(each.rect).min
                + vec2(
                    f32::from(inset.cols) * cell.x,
                    f32::from(inset.rows) * cell.y,
                );
            let drawn = piece.kind.inner(each.rect.size);
            let never =
                shown.layout.wide_art == WideArt::Whole || screen::is_lettering(settings, piece);
            whole_picture(ui, &painter, settings, piece, drawn, never, kept, cell, ink);
        }
        let mut handles = Vec::new();
        for each in &placed {
            let Some(piece) = shown.pieces.iter().find(|p| p.id == each.piece) else {
                continue;
            };
            let rect = on_screen(each.rect);
            let at = design.iter().find(|p| p.piece == each.piece);
            let from = at.map_or(each.rect, |p| p.rect);
            let id = Id::unique(("layout piece", &piece.id));
            let art = matches!(piece.kind, PieceKind::Art { .. });
            let crops = cropping && art && selected.as_ref() == Some(&piece.id);
            let sense = if stacked && !crops {
                Sense::click()
            } else {
                Sense::click_and_drag()
            };
            let response = ui.interact(rect, id, sense);
            let label = format!("{} on the canvas", name(&shown, piece));
            let picked = selected.as_ref() == Some(&piece.id);
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, picked, &label));
            if response.clicked() || response.drag_started() || response.gained_focus() {
                *selected = Some(piece.id.clone());
                response.request_focus();
            }
            let picked = selected.as_ref() == Some(&piece.id);
            let edge = if picked {
                Stroke::new(1.5, ink)
            } else if response.hovered() {
                Stroke::new(1.0, ink)
            } else {
                Stroke::new(1.0, ink.gamma_multiply(0.55))
            };
            painter.rect_stroke(rect, 0.0, edge, StrokeKind::Inside);
            kit::ring_in(ui, &response, ink);
            if !stacked || crops {
                let response = response.clone().on_hover_cursor(CursorIcon::Grab);
                let body = if crops { Handle::Pan } else { Handle::Body };
                follow(ui, &response, body, area, cell, drag, piece, from);
            }
            // In one column a piece has no place of its own, but a picture still has its size.
            if picked && (!stacked || art) {
                handles.push((piece, each.rect, from));
                if response.has_focus() {
                    let pressed =
                        keys(ui, &response, &shown, settings, columns, piece, from, crops);
                    if pressed.is_some() {
                        edit = pressed;
                    }
                }
            }
        }
        // After every piece, so that a handle wins over the piece beside it.
        for (piece, drawn, from) in handles {
            let art = matches!(piece.kind, PieceKind::Art { .. });
            let crops = cropping && art;
            let mut rect = on_screen(drawn);
            if crops {
                // The edges of the picture, not those of its frame.
                let inset = piece.kind.inset();
                rect = rect.shrink2(vec2(
                    f32::from(inset.cols) * cell.x,
                    f32::from(inset.rows) * cell.y,
                ));
            }
            let grips: &[(i8, i8)] = if art { &PICTURE_GRIPS } else { &BOX_GRIPS };
            for &(gx, gy) in grips {
                let handle = if crops {
                    Handle::Crop(gx, gy)
                } else {
                    Handle::Size(gx, gy)
                };
                let at = rect.center()
                    + vec2(
                        f32::from(gx) * rect.width() / 2.0,
                        f32::from(gy) * rect.height() / 2.0,
                    );
                let (size, icon) = match (gx, gy) {
                    (_, 0) => (
                        vec2(7.0, (rect.height() / 2.0).clamp(10.0, 32.0)),
                        CursorIcon::ResizeHorizontal,
                    ),
                    (0, _) => (
                        vec2((rect.width() / 3.0).clamp(16.0, 48.0), 7.0),
                        CursorIcon::ResizeVertical,
                    ),
                    _ if gx == gy => (Vec2::splat(10.0), CursorIcon::ResizeNwSe),
                    _ => (Vec2::splat(10.0), CursorIcon::ResizeNeSw),
                };
                let grip = Rect::from_center_size(at, size);
                let id = Id::unique(("layout handle", &piece.id, handle));
                // For the pointer only: Shift and arrows on the piece do the same.
                let response = ui.interact(grip, id, Sense::DRAG).on_hover_cursor(icon);
                response.widget_info(|| {
                    let what = if crops { "Crop" } else { "Resize" };
                    let side = side(gx, gy);
                    let label = format!("{what} {} ({side})", name(&shown, piece));
                    WidgetInfo::labeled(Role::Button, true, label)
                });
                let edge = Stroke::new(1.0, behind);
                painter.rect(grip.shrink(1.0), 0.0, ink, edge, StrokeKind::Outside);
                follow(ui, &response, handle, area, cell, drag, piece, from);
            }
        }

        if let Some(d) = drag.as_mut()
            && let Some(piece) = template.pieces.iter().find(|p| p.id == d.now.id)
        {
            // Gone from the window, the pointer is still known for this frame. Its release may
            // never arrive, so the drag ends here.
            let (at, gone) = ui.input(|i| {
                let pointer = &i.pointer;
                let gone = pointer.latest_pos().is_none();
                (pointer.latest_pos().or(pointer.interact_pos()), gone)
            });
            if let Some(at) = at {
                let moved = at - area.min - d.grab;
                let dcol = (moved.x / cell.x).round() as i32;
                let drow = (moved.y / cell.y).round() as i32;
                let mut from = d.from;
                // A resize leaves the piece where it is now, not where it was taken hold of.
                if d.handle != Handle::Body
                    && let Some(here) = screen::placements(template, settings, columns)
                        .iter()
                        .find(|p| p.piece == piece.id)
                {
                    from.origin = here.rect.origin;
                }
                let keep = !ui.input(|i| i.modifiers.shift);
                // From the piece as it is now: it may have changed during the drag.
                d.now = changed(
                    template, settings, columns, piece, from, d.handle, dcol, drow, keep,
                );
                let followed = Rect::from_center_size(at, vec2(1.0, 2.0 * cell.y));
                ui.scroll_to_rect(followed, None);
                d.around = Some(followed);
                ui.ctx().request_repaint();
            }
            if gone || !ui.input(|i| i.pointer.primary_down()) {
                if d.now != *piece {
                    edit = Some(SizeEdit::UpdatePiece(d.now.clone()));
                }
                *drag = None;
            }
        }
    });
    edit
}

/// The room that the label of the prompt's mark takes under its line.
const MARK_HEIGHT: f32 = 13.0;

/// The row of a window of `window` rows where the prompt starts under a start screen of `used`
/// rows, and what the mark there says. One blank row lies between them.
pub(crate) fn prompt_mark(used: usize, window: u16) -> (u16, &'static str) {
    if used + 2 > usize::from(window) {
        return (
            window,
            "Past the window: the terminal shows the Wide size, or leaves pieces out",
        );
    }
    let row = if used == 0 { 0 } else { used + 1 };
    (u16::try_from(row).unwrap_or(window), "Prompt starts here")
}

/// A thin line at `y` across `area`, with its label under it.
pub(crate) fn draw_mark(painter: &Painter, area: Rect, y: f32, label: &str, ink: Color32) {
    painter.hline(area.x_range(), y, Stroke::new(1.0, ink));
    let at = pos2(area.left() + 2.0, y + 1.0);
    let font = FontId::proportional(10.0);
    painter.text(at, Align2::LEFT_TOP, label, font, ink);
}

fn side(gx: i8, gy: i8) -> &'static str {
    match (gx, gy) {
        (-1, 0) => "left",
        (1, 0) => "right",
        (0, -1) => "top",
        (0, 1) => "bottom",
        (-1, -1) => "top left",
        (1, -1) => "top right",
        (-1, 1) => "bottom left",
        _ => "bottom right",
    }
}

/// The whole picture of `piece` faintly round the part that shows, which starts at `kept` and is
/// drawn in `drawn` cells: fewer rows than the crop leaves on a canvas too tall for its window,
/// where `never` says that the picture gets smaller in place of cropped.
#[allow(clippy::too_many_arguments)]
fn whole_picture(
    ui: &Ui,
    painter: &Painter,
    settings: &Settings,
    piece: &Piece,
    drawn: GridSize,
    never: bool,
    kept: Pos2,
    cell: Vec2,
    ink: Color32,
) {
    let mut alone = piece.clone();
    let PieceKind::Art {
        source,
        crop,
        size,
        frame,
        ..
    } = &mut alone.kind
    else {
        return;
    };
    let Some((_, mut at)) = cells(settings, source, *size) else {
        return;
    };
    // The picture alone: its frame is not faint round it.
    *frame = None;
    let mut cut = std::mem::take(crop).within(at);
    let part = cut.of(at).rows;
    if drawn.rows < part && never {
        let small = GridSize::new(by(at.cols, drawn.rows, part), by(at.rows, drawn.rows, part));
        cut = cut.scaled(at, small);
        at = small;
        *size = Some(ArtSize::new(at.cols, at.rows));
    } else if drawn.rows < part
        && let Some(art) = screen::art_of(settings, source)
    {
        cut = art.focus.crop_rows(at, cut, drawn.rows);
    }
    (alone.x, alone.y, alone.visible) = (0, 0, true);
    (alone.width, alone.height) = (at.cols, at.rows);
    let alone = Template::new(
        TemplateId::new("whole"),
        String::new(),
        screen::one_column(),
        vec![alone],
    );
    let canvas = screen::compose_now(ui, &alone, settings, at.cols);
    let from = kept - vec2(f32::from(cut.left) * cell.x, f32::from(cut.top) * cell.y);
    let mut faint = painter.clone();
    faint.multiply_opacity(0.35);
    screen::paint(&faint, from, &canvas, cell, themes::current(settings));
    let all = vec2(f32::from(at.cols) * cell.x, f32::from(at.rows) * cell.y);
    let edge = Stroke::new(1.0, ink.gamma_multiply(0.3));
    painter.rect_stroke(
        Rect::from_min_size(from, all),
        0.0,
        edge,
        StrokeKind::Inside,
    );
}

/// Scrolls the page up or down while the pointer of a drag is out of the view: faster the further
/// out, and by the clock, so that the drag can be stopped where it is wanted. Call it after the
/// parts of the page that scroll by themselves: they would swallow the request.
pub fn follow_down(ui: &Ui, drag: Option<&Drag>) {
    let Some(rect) = drag.and_then(|d| d.around) else {
        return;
    };
    let view = ui.clip_rect();
    let past = (rect.bottom() - view.bottom()).max(0.0) - (view.top() - rect.top()).max(0.0);
    if past != 0.0 {
        let step = (past * 8.0).clamp(-600.0, 600.0) * ui.input(|i| i.stable_dt).min(0.1);
        ui.scroll_with_delta_animation(vec2(0.0, -step), ScrollAnimation::none());
    }
}

/// Starts a drag when `response` was taken hold of.
#[allow(clippy::too_many_arguments)]
fn follow(
    ui: &Ui,
    response: &Response,
    handle: Handle,
    area: Rect,
    cell: Vec2,
    drag: &mut Option<Drag>,
    piece: &Piece,
    from: CellRect,
) {
    if !response.drag_started_by(egui::PointerButton::Primary) {
        return;
    }
    let pressed: Option<Pos2> = ui.input(|i| i.pointer.press_origin());
    let at = pressed.unwrap_or(area.min + vec2(cell.x, cell.y));
    *drag = Some(Drag {
        handle,
        grab: at - area.min,
        from,
        now: piece.clone(),
        around: None,
    });
}

/// Arrows move the focused piece, Shift and arrows resize it, Delete removes it. While it is
/// cropped, arrows move the picture and Shift and arrows its right and bottom edge.
#[allow(clippy::too_many_arguments)]
fn keys(
    ui: &mut Ui,
    response: &Response,
    template: &Template,
    settings: &Settings,
    columns: u16,
    piece: &Piece,
    from: CellRect,
    crops: bool,
) -> Option<SizeEdit> {
    // Without this the arrows would move the focus instead.
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            response.id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
    let delete = ui.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::Delete)
            || i.consume_key(Modifiers::NONE, Key::Backspace)
    });
    if delete {
        return Some(SizeEdit::RemovePiece(piece.id.clone()));
    }
    for (shift, dcol, drow) in arrows(ui) {
        if (dcol, drow) == (0, 0) {
            continue;
        }
        let handle = match (shift, dcol != 0) {
            (false, _) if crops => Handle::Pan,
            (true, true) if crops => Handle::Crop(1, 0),
            (true, false) if crops => Handle::Crop(0, 1),
            (false, _) => Handle::Body,
            (true, true) => Handle::Size(1, 0),
            (true, false) => Handle::Size(0, 1),
        };
        let next = changed(
            template, settings, columns, piece, from, handle, dcol, drow, false,
        );
        if &next != piece {
            return Some(SizeEdit::UpdatePiece(next));
        }
    }
    None
}
