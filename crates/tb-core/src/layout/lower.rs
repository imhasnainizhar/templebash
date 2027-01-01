//! Pictures get lower in a window with fewer rows than a large size needs (BH-start-55). Worked
//! out each time the screen is drawn: the template is not changed.

use super::Placed;
use crate::geom::{CellRect, GridSize};
use crate::template::{Anchor, ArtSize, Layout, Piece, PieceKind, WideArt};

fn bottom(rect: CellRect) -> u16 {
    rect.origin.row.saturating_add(rect.size.rows)
}

/// Whether `row` is the only free one between two pieces that stand over each other.
fn is_gap(placed: &[Placed], row: u16) -> bool {
    let under = |above: CellRect, below: CellRect| {
        bottom(above) == row
            && below.origin.row == row.saturating_add(1)
            && above.origin.col < below.origin.col.saturating_add(below.size.cols)
            && below.origin.col < above.origin.col.saturating_add(above.size.cols)
    };
    placed
        .iter()
        .any(|a| placed.iter().any(|b| under(a.rect, b.rect)))
}

/// Makes the pictures of `pieces` lower in `placed`, until it ends at the row `most` or none can
/// get lower. Where `layout` never crops a picture, or the picture is `lettering`, one that got
/// lower is narrower too, in proportion.
pub fn lower(
    placed: &mut [Placed],
    most: u16,
    layout: &Layout,
    pieces: &[Piece],
    lettering: impl Fn(&Placed) -> bool,
) {
    let picture = |at: &Placed| {
        let piece = pieces.iter().find(|p| p.id == at.piece);
        let art = piece.filter(|p| matches!(p.kind, PieceKind::Art { .. }));
        art.map(|p| &p.kind)
    };
    let never = layout.wide_art == WideArt::Whole;
    let whole = |at: &Placed| never || lettering(at);
    let spare = placed.iter().map(|at| {
        picture(at).map_or(0, |kind| {
            let part = kind.inner(at.rect.size);
            let mut least = ArtSize::MIN_ROWS;
            // Made smaller in proportion, it keeps the columns of the smallest picture too.
            if whole(at) {
                let narrow = u32::from(ArtSize::MIN_COLUMNS) * u32::from(part.rows);
                let narrow = narrow.div_ceil(u32::from(part.cols.max(1)));
                least = least.max(u16::try_from(narrow).unwrap_or(u16::MAX));
            }
            part.rows.saturating_sub(least)
        })
    });
    let spare = spare.collect();
    let full: Vec<GridSize> = placed.iter().map(|p| p.rect.size).collect();
    take_rows(placed, most, spare);
    for (at, full) in placed.iter_mut().zip(full) {
        let narrows = at.rect.size.rows < full.rows && whole(at);
        let Some(kind) = picture(at).filter(|_| narrows) else {
            continue;
        };
        let (was, now) = (kind.inner(full), kind.inner(at.rect.size));
        let cols = u32::from(was.cols) * u32::from(now.rows) + u32::from(was.rows) / 2;
        let cols = u16::try_from(cols / u32::from(was.rows.max(1))).unwrap_or(u16::MAX);
        let next = kind.outer(GridSize::new(cols, now.rows));
        if layout.anchor != Anchor::Left {
            at.rect.origin.col += at.rect.size.cols.saturating_sub(next.cols) / 2;
        }
        at.rect.size = next;
    }
}

/// Takes rows out of `placed` until it ends at the row `most` or no row can go. A row can go where
/// only pictures stand in it, each with a row to spare: they get lower by it, and what stands
/// under them moves up, so that nothing else changes. `spare` is the rows that each piece can lose.
/// The tallest pictures go first.
fn take_rows(placed: &mut [Placed], most: u16, mut spare: Vec<u16>) {
    loop {
        let end = placed.iter().map(|p| bottom(p.rect)).max().unwrap_or(0);
        if end <= most {
            return;
        }
        let covering = |row: u16| {
            let all = placed.iter().enumerate();
            all.filter(move |(_, p)| p.rect.origin.row <= row && row < bottom(p.rect))
        };
        let next = (0..end)
            .filter_map(|row| {
                let least = covering(row).map(|(i, _)| spare[i]).min()?;
                (least > 0 && !is_gap(placed, row)).then_some((least, row))
            })
            .max();
        let Some((_, row)) = next else {
            return;
        };
        for (p, spare) in placed.iter_mut().zip(&mut spare) {
            if p.rect.origin.row > row {
                p.rect.origin.row -= 1;
            } else if row < bottom(p.rect) {
                p.rect.size.rows -= 1;
                *spare -= 1;
            }
        }
    }
}
