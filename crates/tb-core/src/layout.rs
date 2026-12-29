//! Placing a template's pieces in a window of a given width.

use crate::geom::{CellPos, CellRect, GridSize};
use crate::id::PieceId;
use crate::template::{
    DESIGN_COLUMNS, Layout, LayoutMode, LineStyle, Piece, PieceKind, STACK_COLUMNS, StackAlign,
    Template,
};

/// Logical pixels of one cell at the default font size.
const CELL_WIDTH: f32 = 8.4;
/// A text box narrower than this goes under the art instead of beside it.
const BESIDE: u16 = 30;
const NARROWEST_BOX: u16 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub piece: PieceId,
    pub rect: CellRect,
}

/// The columns of the window that the start screen uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: u16,
    pub width: u16,
    /// The pieces are in one column.
    pub stacked: bool,
}

/// `cell_width` is in logical pixels, for [`LayoutMode::MaxWidth`].
pub fn area(layout: &Layout, columns: u16, cell_width: f32) -> Area {
    let width = match layout.mode {
        LayoutMode::Responsive => columns,
        LayoutMode::MaxWidth => {
            let most = (f32::from(layout.max_width_px) / cell_width.max(1.0)) as u16;
            columns.min(most.max(30))
        }
    };
    Area {
        left: (columns - width) / 2,
        width,
        stacked: layout.stack_when_small && width < STACK_COLUMNS,
    }
}

/// Where the visible pieces of `template` go in a window `columns` wide, taking each at the size the
/// template gives it.
pub fn arrange(template: &Template, columns: u16) -> Vec<Placed> {
    place(template, columns, CELL_WIDTH, |piece, width| {
        let rows = match &piece.kind {
            PieceKind::Art { .. } => piece.height,
            PieceKind::Text(_) => design_rows(piece),
        };
        let cols = match piece.kind {
            PieceKind::Art { .. } => width.min(piece.width),
            PieceKind::Text(_) => width,
        };
        Some(GridSize::new(cols, rows))
    })
}

/// The rows the template expects a text box to take.
fn design_rows(piece: &Piece) -> u16 {
    match &piece.kind {
        PieceKind::Art { .. } => piece.height,
        PieceKind::Text(text) => {
            let border = if text.border == LineStyle::None { 0 } else { 2 };
            piece
                .height
                .max((text.lines.len() as u16).saturating_add(border))
        }
    }
}

fn overlaps(a: CellRect, b: CellRect) -> bool {
    a.origin.col < b.origin.col.saturating_add(b.size.cols)
        && b.origin.col < a.origin.col.saturating_add(a.size.cols)
        && a.origin.row < b.origin.row.saturating_add(b.size.rows)
        && b.origin.row < a.origin.row.saturating_add(a.size.rows)
}

/// Like [`arrange`], for pieces whose size depends on the room they get. `size` is asked how large
/// a piece is when `width` columns are offered to it; a piece it gives no size is left out. Nothing
/// overlaps and nothing is wider than the window.
pub fn place(
    template: &Template,
    columns: u16,
    cell_width: f32,
    mut size: impl FnMut(&Piece, u16) -> Option<GridSize>,
) -> Vec<Placed> {
    let area = area(&template.layout, columns, cell_width);
    let wide = area.width;
    let mut pieces: Vec<&Piece> = template.pieces.iter().filter(|p| p.visible).collect();
    let mut placed: Vec<(&Piece, CellRect)> = Vec::new();
    let is_art = |p: &Piece| matches!(p.kind, PieceKind::Art { .. });

    if area.stacked {
        let mut row = 0u16;
        for piece in pieces {
            let Some(size) = size(piece, wide) else {
                continue;
            };
            let col = if template.layout.stack_align == StackAlign::Center {
                wide.saturating_sub(size.cols) / 2
            } else {
                0
            };
            placed.push((
                piece,
                CellRect {
                    origin: CellPos::new(col, row),
                    size,
                },
            ));
            row = row.saturating_add(size.rows).saturating_add(1);
        }
    } else {
        let scale =
            |v: u16| (f32::from(v) * f32::from(wide) / f32::from(DESIGN_COLUMNS)).round() as u16;
        // Art first, so that the boxes give way to it.
        pieces.sort_by_key(|p| (!is_art(p), p.y));
        let has_art = pieces.iter().any(|p| is_art(p));
        for piece in pieces {
            let mut col = scale(piece.x);
            let mut row = piece.y;
            let size = if is_art(piece) {
                let Some(size) = size(piece, wide) else {
                    continue;
                };
                // Art that the template centres stays centred at its own width.
                if piece
                    .x
                    .saturating_add(piece.width / 2)
                    .abs_diff(DESIGN_COLUMNS / 2)
                    <= 2
                {
                    col = col
                        .saturating_add(scale(piece.width) / 2)
                        .saturating_sub(size.cols / 2);
                }
                col = col.min(wide.saturating_sub(size.cols));
                size
            } else {
                col = col.min(wide.saturating_sub(NARROWEST_BOX));
                let mut width = scale(piece.width).max(NARROWEST_BOX).min(wide - col);
                // With all the art left out, the boxes take its side too.
                if has_art && !placed.iter().any(|(p, _)| is_art(p)) {
                    (col, width) = (0, wide);
                }
                let rows = design_rows(piece);
                for &(art, rect) in placed.iter().filter(|(p, _)| is_art(p)) {
                    let beside = CellRect {
                        origin: CellPos::new(col, row),
                        size: GridSize::new(width, rows),
                    };
                    if !overlaps(beside, rect) {
                        continue;
                    }
                    if piece.x >= art.x {
                        let end = rect.origin.col.saturating_add(rect.size.cols);
                        let after = col.max(end.saturating_add(2));
                        let room = width.min(wide.saturating_sub(after));
                        if room >= BESIDE {
                            (col, width) = (after, room);
                        }
                    } else {
                        let room = rect.origin.col.saturating_sub(col.saturating_add(2));
                        if room >= BESIDE {
                            width = width.min(room);
                        }
                    }
                }
                let Some(size) = size(piece, width) else {
                    continue;
                };
                // Boxes that touch in the template stay touching, however tall they turn out.
                let above = placed.iter().find(|(p, _)| {
                    !is_art(p) && p.x == piece.x && p.y.saturating_add(design_rows(p)) == piece.y
                });
                if let Some((_, rect)) = above {
                    row = rect.origin.row.saturating_add(rect.size.rows);
                }
                size
            };
            let mut rect = CellRect {
                origin: CellPos::new(col, row),
                size,
            };
            while let Some(&(other, hit)) = placed.iter().find(|(_, r)| overlaps(rect, *r)) {
                let below = hit.origin.row.saturating_add(hit.size.rows);
                rect.origin.row = below.saturating_add(u16::from(is_art(other)));
            }
            placed.push((piece, rect));
        }
    }

    placed
        .into_iter()
        .map(|(piece, mut rect)| {
            rect.origin.col = rect.origin.col.saturating_add(area.left);
            Placed {
                piece: piece.id.clone(),
                rect,
            }
        })
        .collect()
}
