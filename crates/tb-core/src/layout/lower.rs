//! Pictures get lower in a window with fewer rows than a large size needs (BH-start-55). Worked
//! out each time the screen is drawn: the template is not changed.

use super::Placed;
use crate::geom::CellRect;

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

/// Takes rows out of `placed` until it ends at the row `most` or no row can go. A row can go where
/// only pictures stand in it, each with a row to spare: they get lower by it, and what stands
/// under them moves up, so that nothing else changes. `spare` gives the rows that a piece can
/// lose, 0 for one that is not to be cropped. The tallest pictures go first.
pub fn lower(placed: &mut [Placed], most: u16, spare: impl Fn(&Placed) -> u16) {
    let mut spare: Vec<u16> = placed.iter().map(spare).collect();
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
