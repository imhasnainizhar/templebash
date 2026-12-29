//! The canvas of the Layout section: the start screen as it will be drawn, with each piece to
//! pick, drag and resize, by mouse and keyboard.

use egui::{
    CursorIcon, Id, Key, Modifiers, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, pos2, style::ScrollAnimation, vec2,
};
use tb_core::change::TemplateEdit;
use tb_core::geom::CellRect;
use tb_core::id::PieceId;
use tb_core::settings::Settings;
use tb_core::template::{
    ArtSource, DESIGN_COLUMNS, MAX_PIECE_HEIGHT, MAX_PIECE_WIDTH, MAX_PIECE_Y, Piece, PieceKind,
    Template,
};

use crate::kit::{self, color};
use crate::{layout_art, layout_screen as screen, themes};

/// The part of a piece that is dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle {
    Body,
    Right,
    Bottom,
    Corner,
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

/// The piece after `dcol` and `drow` cells of dragging `handle`, from where it was drawn.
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
) -> Piece {
    if (dcol, drow) == (0, 0) {
        return piece.clone();
    }
    let area = screen::area(template, settings, columns);
    let plus = |base: u16, by: i32, low: u16, high: u16| {
        (i32::from(base) + by).clamp(i32::from(low), i32::from(high)) as u16
    };
    let (mut col, mut row) = (from.origin.col, from.origin.row);
    let mut next = piece.clone();
    let wide = matches!(handle, Handle::Right | Handle::Corner) && dcol != 0;
    let tall = matches!(handle, Handle::Bottom | Handle::Corner) && drow != 0;
    match &mut next.kind {
        _ if handle == Handle::Body => {
            let last = area.left + area.width.saturating_sub(1);
            col = plus(col, dcol, area.left, last);
            row = plus(row, drow, 0, MAX_PIECE_Y);
        }
        PieceKind::Text(_) => {
            if wide {
                let cols = plus(from.size.cols, dcol, 1, u16::MAX);
                let design = f32::from(cols) * f32::from(DESIGN_COLUMNS) / f32::from(area.width);
                next.width = (design.round() as u16).clamp(10, MAX_PIECE_WIDTH);
            }
            if tall {
                next.height = plus(from.size.rows, drow, 0, MAX_PIECE_HEIGHT);
            }
        }
        // Art has the sizes it was drawn in: the largest that fits what was dragged to.
        PieceKind::Art { source, .. } => {
            let by_width = handle != Handle::Bottom;
            let limit = if by_width {
                plus(from.size.cols, dcol, 0, u16::MAX)
            } else {
                plus(from.size.rows, drow, 0, u16::MAX)
            };
            if let Some(now) = screen::art_of(settings, source) {
                let sizes = layout_art::sizes(settings, now);
                let fits = sizes
                    .iter()
                    .rev()
                    .find(|a| (if by_width { a.columns } else { a.rows }) <= limit);
                if let Some(art) = fits.or(sizes.first())
                    && art.id != now.id
                {
                    *source = ArtSource::Piece(art.id.clone());
                    (next.width, next.height) = (art.columns, art.rows);
                }
            }
        }
    }
    screen::settle(template, settings, columns, &next, col, row)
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

/// The canvas at `columns`. What it changed, if anything.
pub fn show(
    ui: &mut Ui,
    selected: &mut Option<PieceId>,
    drag: &mut Option<Drag>,
    settings: &Settings,
    template: &Template,
    columns: u16,
) -> Option<TemplateEdit> {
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
    let canvas = screen::compose(&shown, settings, columns);
    let placed = screen::placements(&shown, settings, columns);
    let stacked = screen::area(&shown, settings, columns).stacked;
    let mut edit = None;

    kit::sideways(ui, "layout canvas", |ui| {
        // Room round the canvas for the ring of a piece at its edge.
        let room = Vec2::splat(kit::RING_REACH);
        let across = ui.available_width() - 2.0 * room.x;
        let width = (across / f32::from(columns)).clamp(5.0, 9.5);
        let (_, height) = screen::font(ui.painter(), width);
        let cell = vec2(width, height);
        // Room under the lowest piece to drag another one into.
        let rows = (canvas.rows().len() + 8).max(20);
        let size = vec2(f32::from(columns) * cell.x, rows as f32 * cell.y);
        let (outer, _) = ui.allocate_exact_size(size + 2.0 * room, Sense::hover());
        let area = outer.shrink2(room);
        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        painter.rect_filled(area, 0.0, color(theme.colors.background));
        let dot = color(theme.colors.faint).gamma_multiply(0.6);
        let visible = painter.clip_rect();
        for row in 0..rows {
            let y = area.top() + (row as f32 + 0.5) * cell.y;
            if !visible.y_range().contains(y) {
                continue;
            }
            for col in 0..columns {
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
        let mut handles = Vec::new();
        for each in &placed {
            let Some(piece) = shown.pieces.iter().find(|p| p.id == each.piece) else {
                continue;
            };
            let rect = on_screen(each.rect);
            let id = Id::unique(("layout piece", &piece.id));
            let sense = if stacked {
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
            if !stacked {
                let response = response.on_hover_cursor(CursorIcon::Grab);
                follow(
                    ui,
                    &response,
                    Handle::Body,
                    area,
                    cell,
                    drag,
                    piece,
                    each.rect,
                );
                if picked {
                    handles.push((piece, each.rect));
                    if response.has_focus() {
                        let pressed =
                            keys(ui, &response, &shown, settings, columns, piece, each.rect);
                        if pressed.is_some() {
                            edit = pressed;
                        }
                    }
                }
            }
        }
        // After every piece, so that a handle wins over the piece beside it.
        for (piece, from) in handles {
            let rect = on_screen(from);
            let art = match &piece.kind {
                PieceKind::Art { source, .. } => screen::art_of(settings, source),
                PieceKind::Text(_) => None,
            };
            // Art drawn in one size has nothing to resize to.
            if art.is_some_and(|a| layout_art::sizes(settings, a).len() < 2) {
                continue;
            }
            for (handle, at, icon) in [
                (
                    Handle::Right,
                    rect.right_center(),
                    CursorIcon::ResizeHorizontal,
                ),
                (
                    Handle::Bottom,
                    rect.center_bottom(),
                    CursorIcon::ResizeVertical,
                ),
                (Handle::Corner, rect.right_bottom(), CursorIcon::ResizeNwSe),
            ] {
                let size = match handle {
                    Handle::Right => vec2(7.0, (rect.height() / 2.0).clamp(10.0, 32.0)),
                    Handle::Bottom => vec2((rect.width() / 3.0).clamp(16.0, 48.0), 7.0),
                    _ => Vec2::splat(10.0),
                };
                let grip = Rect::from_center_size(at, size);
                let id = Id::unique(("layout handle", &piece.id, handle));
                // For the pointer only: Shift and arrows on the piece resize it.
                let response = ui.interact(grip, id, Sense::DRAG).on_hover_cursor(icon);
                response.widget_info(|| {
                    let label = format!("Resize {} ({handle:?})", name(&shown, piece));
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
                // From the piece as it is now: it may have changed during the drag.
                d.now = changed(
                    template, settings, columns, piece, from, d.handle, dcol, drow,
                );
                let followed = Rect::from_center_size(at, vec2(1.0, 2.0 * cell.y));
                ui.scroll_to_rect(followed, None);
                d.around = Some(followed);
                ui.ctx().request_repaint();
            }
            if gone || !ui.input(|i| i.pointer.primary_down()) {
                if d.now != *piece {
                    edit = Some(TemplateEdit::UpdatePiece(d.now.clone()));
                }
                *drag = None;
            }
        }
    });
    edit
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

/// Arrows move the focused piece, Shift and arrows resize it, Delete removes it.
fn keys(
    ui: &mut Ui,
    response: &Response,
    template: &Template,
    settings: &Settings,
    columns: u16,
    piece: &Piece,
    from: CellRect,
) -> Option<TemplateEdit> {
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
        return Some(TemplateEdit::RemovePiece(piece.id.clone()));
    }
    for (shift, dcol, drow) in arrows(ui) {
        if (dcol, drow) == (0, 0) {
            continue;
        }
        let handle = match (shift, dcol != 0) {
            (false, _) => Handle::Body,
            (true, true) => Handle::Right,
            (true, false) => Handle::Bottom,
        };
        // One cell does not reach the next size of art, so a key asks for the next one over.
        let (dcol, drow) = match (&piece.kind, shift) {
            (PieceKind::Art { .. }, true) => (dcol.signum() * 40, drow.signum() * 12),
            _ => (dcol, drow),
        };
        let next = changed(template, settings, columns, piece, from, handle, dcol, drow);
        if &next != piece {
            return Some(TemplateEdit::UpdatePiece(next));
        }
    }
    None
}
