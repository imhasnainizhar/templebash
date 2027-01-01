//! Pictures take the free width of a window wider than their size is designed for (BH-start-48).
//! Text boxes stay where they were put. Worked out each time the screen is drawn: the template is
//! not changed.

use super::{Placed, area};
use crate::geom::{CellRect, GridSize};
use crate::template::{
    Anchor, LayoutMode, Piece, PieceKind, SizeClass, StackAlign, Template, WideArt,
};

/// Rows at the bottom of the view that a growing picture leaves to the prompt and what it prints.
const PROMPT_ROWS: u16 = 6;
/// Columns that a picture grows by for each column the window is wider, until it is at the edge: so
/// that it does not jump there when the window gets one column wider than the design.
const PACE: u16 = 4;

fn right(rect: CellRect) -> u16 {
    rect.origin.col.saturating_add(rect.size.cols)
}

fn bottom(rect: CellRect) -> u16 {
    rect.origin.row.saturating_add(rect.size.rows)
}

/// The columns from and to which the picture at `at` can grow, past what stands beside it. Its left
/// side moves only with `both`.
fn free(placed: &[Placed], at: usize, columns: u16, wider: u16, both: bool) -> (u16, u16) {
    let me = placed[at].rect;
    let step = wider.saturating_mul(PACE);
    let beside = || {
        let others = placed.iter().enumerate().filter(move |(i, _)| *i != at);
        others
            .map(|(_, p)| p.rect)
            .filter(move |other| other.origin.row < bottom(me) && me.origin.row < bottom(*other))
    };
    let to = if beside().any(|other| other.origin.col > me.origin.col) {
        right(me)
    } else {
        right(me).saturating_add(step).min(columns).max(right(me))
    };
    let from = if !both || beside().any(|other| other.origin.col <= me.origin.col) {
        me.origin.col
    } else {
        me.origin.col.saturating_sub(step)
    };
    (from, to)
}

/// The size of a picture of `part` cells made `columns` wide with its proportions, in `rows` at
/// most. What is too tall is cut off or, with `whole`, the picture stays narrower.
fn grown(part: GridSize, columns: u16, rows: u16, whole: bool) -> GridSize {
    let times = |v: u16, by: u16, of: u16| {
        let v = (u32::from(v) * u32::from(by) + u32::from(of) / 2) / u32::from(of.max(1));
        u16::try_from(v).unwrap_or(u16::MAX)
    };
    let tall = times(part.rows, columns, part.cols);
    if tall <= rows {
        GridSize::new(columns, tall)
    } else if whole {
        GridSize::new(times(part.cols, rows, part.rows).min(columns), rows)
    } else {
        GridSize::new(columns, rows)
    }
}

/// `placed`, as [`super::place_narrowest`] gives it, with its pictures grown into the free width of
/// a window of `columns` and `rows`. What stands under a picture moves down with its end. `widest`
/// gives the most columns that a picture grows to.
pub fn grow(
    template: &Template,
    columns: u16,
    rows: u16,
    cell_width: f32,
    placed: Vec<Placed>,
    widest: impl Fn(&Piece) -> u16,
) -> Vec<Placed> {
    let size = SizeClass::of(columns);
    let arranged = template.at(size);
    let layout = arranged.layout;
    let wider = columns.saturating_sub(size.design_columns());
    if wider == 0 || layout.mode != LayoutMode::Responsive {
        return placed;
    }
    let both = if area(layout, columns, cell_width).stacked {
        layout.stack_align == StackAlign::Center
    } else {
        layout.anchor != Anchor::Left
    };
    let whole = layout.wide_art == WideArt::Whole;
    let piece_of = |p: &Placed| -> Option<&Piece> {
        let mut pieces = arranged.pieces.iter();
        pieces.find(|piece| piece.id == p.piece)
    };
    let mut placed = placed;
    let mut pictures: Vec<usize> = (0..placed.len())
        .filter(|&i| piece_of(&placed[i]).is_some_and(|p| matches!(p.kind, PieceKind::Art { .. })))
        .collect();
    pictures.sort_by_key(|&i| (placed[i].rect.origin.row, placed[i].rect.origin.col));
    for at in pictures {
        let Some(piece) = piece_of(&placed[at]) else {
            continue;
        };
        let was = placed[at].rect;
        let (from, to) = free(&placed, at, columns, wider, both);
        let under = |p: &Placed| p.rect.origin.row >= bottom(was);
        let deepest = placed.iter().filter(|p| under(p)).map(|p| bottom(p.rect));
        let deepest = deepest.max().unwrap_or(0).max(bottom(was));
        let spare = rows.saturating_sub(PROMPT_ROWS).saturating_sub(deepest);
        // The frame keeps its width of one cell: only the picture in it grows.
        let part = piece.kind.inner(was.size);
        let room = (to - from).min(widest(piece));
        let room = piece.kind.inner(GridSize::new(room, 0)).cols;
        if part.cols == 0 || part.rows == 0 || room <= part.cols {
            continue;
        }
        let part = grown(part, room, part.rows.saturating_add(spare), whole);
        let next = piece.kind.outer(part);
        if next.cols <= was.size.cols {
            continue;
        }
        let down = next.rows.saturating_sub(was.size.rows);
        for other in placed.iter_mut().filter(|p| under(p)) {
            other.rect.origin.row = other.rect.origin.row.saturating_add(down);
        }
        let rect = &mut placed[at].rect;
        rect.size = next;
        if both {
            // Round the middle it had, as far as the free columns allow.
            let middle = was.origin.col.saturating_add(was.size.cols / 2);
            let col = middle.saturating_sub(next.cols / 2);
            rect.origin.col = col.clamp(from, to - next.cols);
        }
    }
    placed
}
