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

/// The columns from and to which the pictures of `row` can grow, past what stands beside them.
/// Their left side moves only with `both`.
fn free(placed: &[Placed], row: &[usize], columns: u16, wider: u16, both: bool) -> (u16, u16) {
    let me = placed[row[0]].rect;
    let end = right(placed[row[row.len() - 1]].rect);
    let step = wider.saturating_mul(PACE);
    let beside = || beside(placed, me).filter(|(i, _)| !row.contains(i));
    let to = if beside().any(|(_, other)| other.origin.col > me.origin.col) {
        end
    } else {
        end.saturating_add(step).min(columns).max(end)
    };
    let from = if !both || beside().any(|(_, other)| other.origin.col <= me.origin.col) {
        me.origin.col
    } else {
        me.origin.col.saturating_sub(step)
    };
    (from, to)
}

/// The pieces that have a row in common with `me`, `me` itself included.
fn beside(placed: &[Placed], me: CellRect) -> impl Iterator<Item = (usize, CellRect)> + '_ {
    let all = placed.iter().enumerate().map(|(i, p)| (i, p.rect));
    all.filter(move |(_, other)| other.origin.row < bottom(me) && me.origin.row < bottom(*other))
}

/// The picture at `at` with those to its right that grow together with it, from left to right: they
/// start in one row, are of one height, and nothing else is beside them there. A text box over or
/// under one that would move keeps them apart, since it stays in its columns.
fn in_row(placed: &[Placed], at: usize, grows: impl Fn(usize) -> bool) -> Vec<usize> {
    let me = placed[at].rect;
    let mut row: Vec<(usize, CellRect)> = beside(placed, me)
        .filter(|(i, other)| *i != at && other.origin.col > me.origin.col)
        .collect();
    row.sort_by_key(|(_, rect)| rect.origin.col);
    let shared = grows(at)
        && row.iter().all(|&(i, rect)| {
            let level = rect.origin.row == me.origin.row && rect.size.rows == me.size.rows;
            let alone = placed.iter().enumerate().all(|(other, p)| {
                let apart = right(p.rect) <= rect.origin.col || right(rect) <= p.rect.origin.col;
                apart || grows(other)
            });
            level && grows(i) && alone
        });
    let others = row.into_iter().filter(|_| shared).map(|(i, _)| i);
    std::iter::once(at).chain(others).collect()
}

/// The pieces that move down when a picture that ends at the row `end` gets taller in the columns `from` to `to`:
/// what stands under it there, what stands under those, and what starts in the same row as one of
/// them. Everything else keeps its place.
fn pushed(placed: &[Placed], end: u16, from: u16, to: u16) -> Vec<usize> {
    let across = |a: CellRect, from: u16, to: u16| a.origin.col < to && from < right(a);
    let mut left: Vec<usize> = (0..placed.len())
        .filter(|&i| placed[i].rect.origin.row >= end)
        .collect();
    let mut moved: Vec<usize> = Vec::new();
    loop {
        let (more, rest): (Vec<usize>, Vec<usize>) = left.into_iter().partition(|&i| {
            let rect = placed[i].rect;
            across(rect, from, to)
                || moved.iter().map(|&m| placed[m].rect).any(|above| {
                    rect.origin.row == above.origin.row
                        || (rect.origin.row > above.origin.row
                            && across(rect, above.origin.col, right(above)))
                })
        });
        if more.is_empty() {
            return moved;
        }
        moved.extend(more);
        left = rest;
    }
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
/// gives the most columns that a picture grows to. Pictures side by side in a level row grow together
/// at one height, and rows of pictures share the free rows.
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
    let grows = |placed: &[Placed], i: usize| {
        piece_of(&placed[i]).is_some_and(|piece| {
            matches!(piece.kind, PieceKind::Art { .. }) && widest(piece) > placed[i].rect.size.cols
        })
    };
    let mut done: Vec<usize> = Vec::new();
    for at in pictures {
        if done.contains(&at) {
            continue;
        }
        let row = if both {
            vec![at]
        } else {
            in_row(&placed, at, |i| grows(&placed, i))
        };
        done.extend(&row);
        // The pictures of the row with the part of them that shows, without their frames.
        let members: Vec<(usize, &Piece, GridSize)> = row
            .iter()
            .filter_map(|&i| {
                let piece = piece_of(&placed[i])?;
                Some((i, piece, piece.kind.inner(placed[i].rect.size)))
            })
            .collect();
        if members
            .iter()
            .any(|(.., part)| part.cols == 0 || part.rows == 0)
        {
            continue;
        }
        let was = placed[at].rect;
        let (from, to) = free(&placed, &row, columns, wider, both);
        // The gaps between them stay; the rest of the width is shared in proportion.
        let have: u16 = row.iter().map(|&i| placed[i].rect.size.cols).sum();
        let gaps = right(placed[row[row.len() - 1]].rect) - was.origin.col - have;
        let share = (to - from).saturating_sub(gaps);
        let mut left = share;
        let mut rooms: Vec<u16> = Vec::new();
        for (n, (i, piece, _)) in members.iter().enumerate() {
            let cols = placed[*i].rect.size.cols;
            let part = if n + 1 == members.len() {
                left
            } else {
                let part = u32::from(share) * u32::from(cols) / u32::from(have.max(1));
                u16::try_from(part).unwrap_or(u16::MAX)
            };
            left -= part;
            rooms.push(part.min(widest(piece)));
        }
        // In the middle, the picture may end up anywhere in its free columns.
        let end = if both || row.len() > 1 {
            to
        } else {
            from.saturating_add(rooms[0])
        };
        let under = pushed(&placed, bottom(was), from, end.max(right(was)));
        let deepest = under.iter().map(|&i| bottom(placed[i].rect));
        let deepest = deepest.max().unwrap_or(0).max(bottom(was));
        let spare = rows.saturating_sub(PROMPT_ROWS).saturating_sub(deepest);
        // Rows of pictures under this one get their part of the free rows.
        let mut below: Vec<(u16, u16)> = under
            .iter()
            .filter(|&&i| grows(&placed, i))
            .map(|&i| (placed[i].rect.origin.row, placed[i].rect.size.rows))
            .collect();
        below.sort_unstable();
        below.dedup_by_key(|(row, _)| *row);
        let all = below.iter().map(|(_, rows)| u32::from(*rows)).sum::<u32>();
        let all = all + u32::from(was.size.rows);
        let spare = u32::from(spare) * u32::from(was.size.rows) / all.max(1);
        let spare = u16::try_from(spare).unwrap_or(u16::MAX);
        // All of the row get one height: that of the tallest or, whole, that of the lowest.
        let wanted = |rows: u16, whole: bool| {
            members
                .iter()
                .zip(&rooms)
                .map(move |((_, piece, part), room)| {
                    let room = piece.kind.inner(GridSize::new(*room, 0)).cols;
                    grown(*part, room.max(part.cols), rows, whole)
                })
        };
        let most = members[0].2.rows.saturating_add(spare);
        let heights = wanted(most, whole).map(|part| part.rows);
        let height = if whole { heights.min() } else { heights.max() };
        let height = height.unwrap_or(most);
        let next: Vec<GridSize> = wanted(height, whole)
            .zip(&members)
            .map(|(part, (_, piece, _))| piece.kind.outer(GridSize::new(part.cols, height)))
            .collect();
        if next.iter().map(|size| size.cols).sum::<u16>() <= have {
            continue;
        }
        let down = next[0].rows.saturating_sub(was.size.rows);
        for i in under {
            let row = &mut placed[i].rect.origin.row;
            *row = row.saturating_add(down);
        }
        let mut moved = 0;
        for (&i, next) in row.iter().zip(&next) {
            let rect = &mut placed[i].rect;
            let wider = next.cols.saturating_sub(rect.size.cols);
            rect.origin.col += moved;
            rect.size = *next;
            moved += wider;
        }
        if both {
            // Round the middle it had, as far as the free columns allow.
            let middle = was.origin.col.saturating_add(was.size.cols / 2);
            let col = middle.saturating_sub(next[0].cols / 2);
            placed[at].rect.origin.col = col.clamp(from, to - next[0].cols);
        }
    }
    placed
}
