//! How a picture that is too wide for its room is cropped (BH-start-45). The start screen and the
//! preview of Settings both ask here.

use super::{find, fit};
use crate::art::{self, TextArt};
use crate::builtin;
use crate::geom::GridSize;
use crate::template::{ArtSize, Crop, PieceKind, Template};

/// Whether a picture may be cropped to fit: not where the user has cropped it. The crops of a
/// built-in template are part of the program, not of the user.
pub fn may_crop(template: &Template, crop: Crop) -> bool {
    crop.is_none() || builtin::templates().iter().any(|t| t.id == template.id)
}

/// The crop that leaves at most `columns` of what `crop` left of `art`, round its best point.
/// `None` in less room than the narrowest picture takes.
pub fn cropped(art: &TextArt, crop: Crop, columns: u16) -> Option<Crop> {
    (columns >= ArtSize::MIN_COLUMNS).then(|| art.focus.crop(art.cells(), crop, columns))
}

/// The narrowest drawing of the picture that `art` is a size of still reads: that of its smallest
/// version, or half of the chosen size of one that has no other.
fn readable(art: &TextArt, own: &[TextArt], chosen: u16) -> u16 {
    let smaller = |a: &&TextArt| a.fallback.as_ref().and_then(|id| find(own, id));
    // Bounded, for two pieces that name each other.
    let smallest = std::iter::successors(smaller(&art), smaller).take(8).last();
    let columns = smallest.map_or(chosen / 2, |a| a.columns);
    columns.min(chosen)
}

/// [`fit`] for a picture that is to stay readable: it is made smaller while it reads, and then
/// cropped round its best point. `whole` is the picture that was given `size`.
pub fn fit_readable(
    whole: &TextArt,
    own: &[TextArt],
    size: ArtSize,
    crop: Crop,
    width: u16,
    rows: u16,
) -> Option<(ArtSize, Crop)> {
    let (size, crop) = super::bounded(size, crop);
    let floor = readable(whole, own, size.columns);
    let plain = fit(size, crop, width, rows);
    if plain.is_some_and(|(drawn, _)| drawn.columns >= floor) {
        return plain;
    }
    let least = ArtSize::new(floor, size.rows);
    let kept = crop.scaled(size.cells(), least.cells()).of(least.cells());
    let (drawn, crop) = fit(size, crop, width.max(kept.cols), rows)?;
    (width >= ArtSize::MIN_COLUMNS).then(|| (drawn, whole.focus.crop(drawn.cells(), crop, width)))
}

/// A drawing narrower than this is a simple one: made larger, it shows only its own cells as blocks.
const DETAILED_COLUMNS: u16 = 60;

/// The most columns that a piece with the picture `art` grows to in a wide window: what the user
/// set, or the window's edge for a picture with enough detail for that.
pub(super) fn widest(kind: &PieceKind, art: &TextArt, own: &[TextArt]) -> u16 {
    match kind {
        PieceKind::Art {
            widest: Some(columns),
            ..
        } => *columns,
        _ if art::largest(art, own).columns < DETAILED_COLUMNS => 0,
        _ => u16::MAX,
    }
}

/// A picture as it is drawn before it grows.
#[derive(Clone, Copy)]
pub(super) struct Base<'a> {
    pub art: &'a TextArt,
    pub size: ArtSize,
    pub crop: Crop,
}

/// The size that `base` is drawn at and its crop there, so that `part` of it shows. What is taller
/// than that is cropped round the best point.
pub(super) fn grown(base: Base<'_>, part: GridSize) -> (ArtSize, Crop) {
    let was = base.size.cells();
    let old = base.crop.of(was);
    // The whole is held to the largest size: a strip grown across a window would otherwise be
    // millions of cells.
    let longest = u32::from(was.cols.max(was.rows).max(1));
    let most = u32::from(old.cols) * u32::from(ArtSize::MAX_CELLS) / longest;
    let part = GridSize::new(
        part.cols.min(u16::try_from(most).unwrap_or(u16::MAX)),
        part.rows,
    );
    let times = |v: u16| {
        let of = u32::from(old.cols.max(1));
        let v = (u32::from(v) * u32::from(part.cols) + of / 2) / of;
        u16::try_from(v).unwrap_or(u16::MAX)
    };
    // Not `ArtSize::new`: a window can be wider than the widest piece of a template.
    let near = GridSize::new(times(was.cols), times(was.rows));
    let cut = base.crop.scaled(was, near);
    let across = cut.left.saturating_add(cut.right);
    let down = cut.top.saturating_add(cut.bottom);
    let tall = near.rows.saturating_sub(down);
    // Rounding leaves a column or a row too many or too few: the size gives it.
    let tall = if tall <= part.rows + 1 {
        part.rows
    } else {
        tall
    };
    let size = ArtSize {
        columns: part.cols.saturating_add(across),
        rows: tall.saturating_add(down),
    };
    (size, base.art.focus.crop_rows(size.cells(), cut, part.rows))
}
