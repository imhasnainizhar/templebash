//! Text boxes that would be squeezed move to a new row, where they have more width (BH-start-43).
//! Worked out from the widths alone each time the screen is drawn: the template is not changed, and
//! new values move nothing.

use super::{NARROWEST_BOX, design_rows, overlaps, scaled};
use crate::geom::{CellPos, CellRect, GridSize};
use crate::template::{Fill, LineStyle, Piece, PieceKind};

/// Free columns between two boxes that are put side by side.
const GAP: u16 = 2;
/// The narrowest window of the wide size.
pub(super) const WIDE_FROM: u16 = 100;

/// The window the boxes are placed in.
pub(super) struct Room {
    /// The narrowest window of the size drawn: [`WIDE_FROM`] or that of the large size.
    pub from: u16,
    /// Columns that the pieces' positions count in.
    pub design: u16,
    /// Columns of the window.
    pub columns: u16,
    /// Columns that the pieces can use.
    pub wide: u16,
    /// The narrowest text box, as set.
    pub narrowest: u16,
}

impl Room {
    /// The columns that `piece` must get. A box that was made narrower than the limit keeps its
    /// width, and no box can be wider than the window. A wide or large size counts from its
    /// narrowest window, so that its arrangement stays in all of them (BH-start-05).
    fn need(&self, piece: &Piece) -> u16 {
        let own = if self.columns >= WIDE_FROM {
            scaled(piece.width, self.from, self.design)
        } else {
            piece.width
        };
        own.max(NARROWEST_BOX).min(self.narrowest).min(self.wide)
    }
}

fn is_art(piece: &Piece) -> bool {
    matches!(piece.kind, PieceKind::Art { .. })
}

fn bordered(piece: &Piece) -> bool {
    matches!(&piece.kind, PieceKind::Text(t) if t.border != LineStyle::None || t.fill != Fill::None)
}

/// Boxes of one column of the template, of about one width, that touch or have one free row
/// between them as a heading and its box do: their places in `placed`, each with the free rows
/// above it. They move together.
struct Unit {
    members: Vec<(usize, u16)>,
    x: u16,
    width: u16,
    top: u16,
    bottom: u16,
}

/// Units whose rows in the template run into each other: those that stand beside each other.
struct Band {
    units: Vec<Unit>,
    top: u16,
    bottom: u16,
}

impl Band {
    fn pieces(&self) -> impl Iterator<Item = usize> {
        let members = self.units.iter().flat_map(|u| &u.members);
        members.map(|&(i, _)| i)
    }
}

fn bands(placed: &[(&Piece, CellRect)]) -> Vec<Band> {
    let mut boxes: Vec<usize> = (0..placed.len())
        .filter(|&i| !is_art(placed[i].0))
        .collect();
    boxes.sort_by_key(|&i| (placed[i].0.x, placed[i].0.y));
    let mut units: Vec<Unit> = Vec::new();
    for i in boxes {
        let piece = placed[i].0;
        let bottom = piece.y.saturating_add(design_rows(piece));
        let joins = |unit: &Unit| {
            let under = piece.y >= unit.bottom && piece.y - unit.bottom <= 1;
            unit.x == piece.x && unit.width.abs_diff(piece.width) <= 2 && under
        };
        match units.last_mut() {
            Some(unit) if joins(unit) => {
                unit.members.push((i, piece.y - unit.bottom));
                unit.bottom = bottom;
            }
            _ => units.push(Unit {
                members: vec![(i, 0)],
                x: piece.x,
                width: piece.width,
                top: piece.y,
                bottom,
            }),
        }
    }
    units.sort_by_key(|u| (u.top, u.x));
    let mut bands: Vec<Band> = Vec::new();
    for unit in units {
        match bands.last_mut() {
            Some(band) if unit.top < band.bottom => {
                band.bottom = band.bottom.max(unit.bottom);
                band.units.push(unit);
            }
            _ => bands.push(Band {
                top: unit.top,
                bottom: unit.bottom,
                units: vec![unit],
            }),
        }
    }
    bands
}

/// The row at or under `row` where `rect` is clear of all of `others`, with one free row under art.
fn clear(mut rect: CellRect, others: &[(bool, CellRect)]) -> u16 {
    while let Some(&(art, hit)) = others.iter().find(|(_, other)| overlaps(rect, *other)) {
        let below = hit.origin.row.saturating_add(hit.size.rows);
        rect.origin.row = below.saturating_add(u16::from(art));
    }
    rect.origin.row
}

fn shifted(row: u16, by: i32) -> u16 {
    u16::try_from((i32::from(row) + by).max(0)).unwrap_or(u16::MAX)
}

/// The units of a band side by side in reading order, as many to a row as each gets its width, and
/// the columns left over shared between them. The rows are counted from 0.
fn flow(
    placed: &[(&Piece, CellRect)],
    band: &Band,
    room: &Room,
    size: &mut impl FnMut(&Piece, u16) -> Option<GridSize>,
) -> Vec<(usize, CellRect)> {
    // Boxes without a border or a fill need a free row to stay apart, unless each is one line.
    let open = !band.pieces().all(|i| bordered(placed[i].0));
    let need = |unit: &Unit| {
        let each = unit.members.iter().map(|&(i, _)| room.need(placed[i].0));
        each.max().unwrap_or(room.wide)
    };
    let mut flowed = Vec::new();
    let mut row = 0u16;
    let mut rest = band.units.as_slice();
    while !rest.is_empty() {
        let (mut count, mut taken) = (1, need(&rest[0]));
        while let Some(next) = rest.get(count) {
            let more = taken.saturating_add(GAP).saturating_add(need(next));
            if more > room.wide {
                break;
            }
            (count, taken) = (count + 1, more);
        }
        let (line, after) = rest.split_at(count);
        rest = after;
        let spare = room.wide.saturating_sub(taken);
        let (share, over) = (spare / count as u16, spare % count as u16);
        let (mut col, mut tall) = (0u16, 0u16);
        for (at, unit) in line.iter().enumerate() {
            let width = need(unit) + share + u16::from((at as u16) < over);
            let mut down = row;
            for &(i, free) in &unit.members {
                let Some(size) = size(placed[i].0, width) else {
                    continue;
                };
                if down > row {
                    down = down.saturating_add(free);
                }
                let origin = CellPos::new(col, down);
                flowed.push((i, CellRect { origin, size }));
                down = down.saturating_add(size.rows);
            }
            tall = tall.max(down - row);
            col = col.saturating_add(width).saturating_add(GAP);
        }
        row = row.saturating_add(tall.saturating_add(u16::from(open && tall > 1)));
    }
    flowed
}

/// Moves the boxes of `placed` that are narrower than they need to be, and what stands under them.
/// Nothing is done where every box has its width.
pub(super) fn reflow(
    placed: &mut Vec<(&Piece, CellRect)>,
    room: &Room,
    size: &mut impl FnMut(&Piece, u16) -> Option<GridSize>,
) {
    let squeezed =
        |&(piece, rect): &(&Piece, CellRect)| !is_art(piece) && rect.size.cols < room.need(piece);
    if !placed.iter().any(squeezed) {
        return;
    }
    let mut art: Vec<usize> = (0..placed.len()).filter(|&i| is_art(placed[i].0)).collect();
    art.sort_by_key(|&i| placed[i].0.y);
    let mut art = art.into_iter().peekable();
    // Where each piece ends up, and whether it is art; `None` for a box that draws nothing now.
    let mut done: Vec<(bool, CellRect)> = Vec::new();
    let mut moved: Vec<Option<CellRect>> = vec![None; placed.len()];
    // For each band: the row it ends at in the template, and how much further down it now ends.
    let mut grown: Vec<(u16, i32)> = Vec::new();
    let shift = |grown: &[(u16, i32)], y: u16| {
        let above = grown.iter().filter(|(end, _)| *end <= y);
        above.map(|(_, rows)| rows).sum::<i32>()
    };
    let bands = bands(placed);
    // Where the boxes of the band before end, in the template and on the screen.
    let mut last: Option<(u16, u16)> = None;
    for band in bands.iter().map(Some).chain([None]) {
        let before = band.map_or(u16::MAX, |b| b.bottom);
        while let Some(i) = art.next_if(|&i| placed[i].0.y < before) {
            let mut rect = placed[i].1;
            rect.origin.row = shifted(rect.origin.row, shift(&grown, placed[i].0.y));
            rect.origin.row = clear(rect, &done);
            done.push((true, rect));
            moved[i] = Some(rect);
        }
        let Some(band) = band else {
            break;
        };
        let mut by = shift(&grown, band.top);
        let members: Vec<usize> = band.pieces().collect();
        let rows = |i: &usize| {
            let rect = placed[*i].1;
            (
                rect.origin.row,
                rect.origin.row.saturating_add(rect.size.rows),
            )
        };
        let top = members.iter().map(|i| rows(i).0).min().unwrap_or(0);
        let bottom = members.iter().map(|i| rows(i).1).max().unwrap_or(0);
        // The free rows that the template has between two bands stay, up to one.
        if let Some((bottom_before, end_before)) = last {
            let free = band.top.saturating_sub(bottom_before).min(1);
            by = by.max(i32::from(end_before.saturating_add(free)) - i32::from(top));
        }
        let mut end = 0;
        if members.iter().any(|&i| squeezed(&placed[i])) {
            let flowed = flow(placed, band, room, size);
            // The rows of the band keep together: all of it goes under what is in the way.
            let mut start = shifted(top, by);
            while let Some(further) = flowed.iter().find_map(|&(_, mut rect)| {
                rect.origin.row = rect.origin.row.saturating_add(start);
                let free = clear(rect, &done);
                (free > rect.origin.row).then(|| free - rect.origin.row)
            }) {
                start = start.saturating_add(further);
            }
            for (i, mut rect) in flowed {
                rect.origin.row = rect.origin.row.saturating_add(start);
                end = end.max(rect.origin.row.saturating_add(rect.size.rows));
                done.push((false, rect));
                moved[i] = Some(rect);
            }
        } else {
            let mut in_order = members.clone();
            in_order.sort_by_key(|&i| (placed[i].1.origin.row, placed[i].1.origin.col));
            for i in in_order {
                let mut rect = placed[i].1;
                rect.origin.row = shifted(rect.origin.row, by);
                rect.origin.row = clear(rect, &done);
                end = end.max(rect.origin.row.saturating_add(rect.size.rows));
                done.push((false, rect));
                moved[i] = Some(rect);
            }
        }
        grown.push((
            band.bottom,
            i32::from(end) - i32::from(bottom) - shift(&grown, band.bottom),
        ));
        last = Some((band.bottom, end));
    }
    let mut moved = moved.into_iter();
    placed.retain_mut(|(_, rect)| match moved.next().flatten() {
        Some(to) => {
            *rect = to;
            true
        }
        None => false,
    });
}
