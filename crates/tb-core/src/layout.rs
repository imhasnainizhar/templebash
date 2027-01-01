//! Placing a template's pieces in a window of a given width.

mod grow;
mod lower;
mod reflow;

use crate::art::TextArt;
use crate::geom::{CellPos, CellRect, GridSize};
use crate::id::{ArtId, PieceId};
use crate::settings::DEFAULT_NARROWEST_BOX;
use crate::start;
use crate::template::{
    Anchor, Arrangement, ArtSource, DESIGN_COLUMNS, LARGE_FROM, Layout, LayoutMode, LineStyle,
    Piece, PieceKind, STACK_COLUMNS, SizeClass, StackAlign, Template,
};

pub use grow::grow;
pub use lower::lower;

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

/// Where the pieces of `template` can be in a window `columns` wide. `cell_width` is in logical
/// pixels, for [`LayoutMode::MaxWidth`].
pub fn area(template: &Template, columns: u16, cell_width: f32) -> Area {
    let size = template.drawn(columns);
    let layout = template.at(size).layout;
    area_of(layout, columns, cell_width, size.design_columns())
}

/// [`area`] of `layout`, whose pieces were placed in `design` columns.
fn area_of(layout: &Layout, columns: u16, cell_width: f32, design: u16) -> Area {
    let mut width = match layout.mode {
        LayoutMode::Responsive | LayoutMode::Stacked => columns,
        LayoutMode::MaxWidth => {
            let most = (f32::from(layout.max_width_px) / cell_width.max(1.0)) as u16;
            columns.min(most.max(30))
        }
    };
    let stacked =
        layout.mode == LayoutMode::Stacked || layout.stack_when_small && width < STACK_COLUMNS;
    // The pieces stand as they were placed: only pictures take more width (see `grow`).
    if !stacked {
        width = width.min(design);
    }
    Area {
        left: match layout.anchor {
            Anchor::Left => 0,
            // Spread out, the boxes stand where they do in a window of the design's width.
            Anchor::Spread if !stacked && layout.mode == LayoutMode::Responsive => 0,
            Anchor::Spread | Anchor::Center => (columns - width) / 2,
        },
        width,
        stacked,
    }
}

/// Where the visible pieces of `template` go in a window `columns` wide, taking each at the size the
/// template gives it. The pieces are those of the [`SizeClass`] of that width.
pub fn arrange(template: &Template, columns: u16) -> Vec<Placed> {
    arrange_narrowest(template, columns, CELL_WIDTH, DEFAULT_NARROWEST_BOX)
}

/// [`arrange`] with cells of `cell_width` and `narrowest` as the narrowest text box.
fn arrange_narrowest(
    template: &Template,
    columns: u16,
    cell_width: f32,
    narrowest: u16,
) -> Vec<Placed> {
    place_narrowest(template, columns, cell_width, narrowest, |piece, width| {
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

/// `v` columns of `from`, as columns of `to`.
fn scaled(v: u16, to: u16, from: u16) -> u16 {
    (f32::from(v) * f32::from(to) / f32::from(from)).round() as u16
}

/// In `columns`, fewer than the `design` it was placed in, `piece` and a picture beside it no longer
/// fit at their widths.
fn crowded(piece: &Piece, others: &[&Piece], columns: u16, design: u16) -> bool {
    let at = |p: &Piece| scaled(p.x, columns, design).min(columns.saturating_sub(p.width));
    let collide = |left: &Piece, right: &Piece| {
        left.x.saturating_add(left.width) <= right.x
            && at(left).saturating_add(left.width) > at(right)
    };
    columns < design
        && others.iter().any(|other| {
            matches!(other.kind, PieceKind::Art { .. })
                && other.y < piece.y.saturating_add(piece.height)
                && piece.y < other.y.saturating_add(other.height)
                && (collide(piece, other) || collide(other, piece))
        })
}

/// The columns of all the pictures that share rows with `piece`, its own among them.
fn beside(piece: &Piece, others: &[&Piece]) -> u16 {
    let level = others.iter().filter(|other| {
        matches!(other.kind, PieceKind::Art { .. })
            && other.y < piece.y.saturating_add(piece.height)
            && piece.y < other.y.saturating_add(other.height)
    });
    level.fold(0, |all, other| all.saturating_add(other.width))
}

/// The `x` that `layout::place` draws at column `col` for art `cols` wide, in a size whose
/// `design` columns are drawn in `width`. Art is not scaled, and art that is centred in the design
/// stays centred, so there the scaled column is not always the answer.
fn art_x(col: u16, cols: u16, design: u16, width: u16, anchor: Anchor) -> u16 {
    let drawn = |x: u16| {
        let at = scaled(x, width, design);
        if anchor != Anchor::Left && (x + cols / 2).abs_diff(design / 2) <= 2 {
            (at + scaled(cols, width, design) / 2).saturating_sub(cols / 2)
        } else {
            at
        }
    };
    let near = scaled(col, design, width);
    (0..=design)
        .filter(|&x| drawn(x) == col)
        .min_by_key(|x| x.abs_diff(near))
        .unwrap_or(near)
}

/// The arrangement an automatic size gets with its first edit: where its pieces are placed at the
/// size's design width, written as positions, so that the look there does not change. The large
/// size also takes the sizes and crops that its grown pictures have at 200 by 56, which
/// `theme_art` and `own_art` are needed for. `narrowest` is the narrowest text box that the screen
/// is drawn with.
pub fn settled(
    template: &Template,
    size: SizeClass,
    narrowest: u16,
    theme_art: &ArtId,
    own_art: &[TextArt],
) -> Arrangement {
    settled_at(template, size, narrowest, CELL_WIDTH, theme_art, own_art)
}

/// [`settled`] for a font whose cells are `cell_width` logical pixels wide.
pub(crate) fn settled_at(
    template: &Template,
    size: SizeClass,
    narrowest: u16,
    cell_width: f32,
    theme_art: &ArtId,
    own_art: &[TextArt],
) -> Arrangement {
    let columns = size.design_columns();
    let room = area_of(&template.layout, columns, cell_width, columns);
    let mut own = Arrangement {
        layout: template.layout,
        pieces: template.pieces.clone(),
    };
    // One column under a maximum width is narrower than the size, and stays so.
    let narrow = room.stacked && own.layout.mode == LayoutMode::MaxWidth;
    own.layout.stack_when_small = narrow;
    if room.stacked && !narrow {
        own.layout.mode = LayoutMode::Stacked;
    }
    // A stacked size starts at the left of the view and fills it.
    let (left, width) = if room.stacked && !narrow {
        (0, columns)
    } else {
        (room.left, room.width)
    };
    let large = size == SizeClass::Large;
    let placed = if large {
        start::shown_at_large(template, narrowest, cell_width, theme_art, own_art)
    } else {
        let placed = arrange_narrowest(template, columns, cell_width, narrowest).into_iter();
        placed
            .map(|Placed { piece, rect }| start::Shown {
                piece,
                rect,
                picture: None,
            })
            .collect()
    };
    for piece in &mut own.pieces {
        match placed.iter().find(|p| p.piece == piece.id) {
            Some(at) => {
                if let PieceKind::Art {
                    source, size, crop, ..
                } = &mut piece.kind
                {
                    match &at.picture {
                        Some(start::Picture::Sized(drawn, cut)) => {
                            (*size, *crop) = (Some(*drawn), *cut);
                        }
                        // Only where the large size was too tall for the full drawing.
                        Some(start::Picture::Version(id, cut)) => {
                            (*source, *crop) = (ArtSource::Piece(id.clone()), *cut);
                        }
                        None => {}
                    }
                }
                if large && matches!(piece.kind, PieceKind::Art { .. }) {
                    piece.height = at.rect.size.rows;
                }
                let col = at.rect.origin.col.saturating_sub(left);
                let cols = at.rect.size.cols;
                piece.y = at.rect.origin.row;
                (piece.x, piece.width) = match piece.kind {
                    PieceKind::Art { .. } => (
                        art_x(col, cols, columns, width, template.layout.anchor),
                        cols,
                    ),
                    PieceKind::Text(_) => {
                        (scaled(col, columns, width), scaled(cols, columns, width))
                    }
                };
            }
            // A hidden piece keeps its share of the width, for when it is shown.
            None => {
                piece.x = scaled(piece.x, columns, DESIGN_COLUMNS);
                piece.width = match piece.kind {
                    PieceKind::Art { .. } => piece.width.min(columns),
                    PieceKind::Text(_) => scaled(piece.width, columns, DESIGN_COLUMNS),
                };
            }
        }
    }
    own
}

/// Moves `pieces` together, so that they start at the left edge of their `design` columns or stand
/// in the middle of them: for a user who picks another [`Anchor`].
pub fn anchor(pieces: &mut [Piece], design: u16, anchor: Anchor) {
    let shown = || pieces.iter().filter(|p| p.visible);
    let Some(left) = shown().map(|p| p.x).min() else {
        return;
    };
    let right = shown().map(|p| p.x.saturating_add(p.width)).max();
    let across = right.unwrap_or(left).saturating_sub(left);
    let to = match anchor {
        Anchor::Spread => return,
        Anchor::Left => 0,
        Anchor::Center => design.saturating_sub(across) / 2,
    };
    for piece in pieces {
        piece.x = piece.x.saturating_sub(left).saturating_add(to);
    }
}

/// Like [`arrange`], for pieces whose size depends on the room they get. `size` is asked how large
/// a piece is when `width` columns are offered to it; a piece it gives no size is left out. Nothing
/// overlaps and nothing is wider than the window.
pub fn place(
    template: &Template,
    columns: u16,
    cell_width: f32,
    size: impl FnMut(&Piece, u16) -> Option<GridSize>,
) -> Vec<Placed> {
    let narrowest = DEFAULT_NARROWEST_BOX;
    place_narrowest(template, columns, cell_width, narrowest, size)
}

/// [`place`] with `narrowest` as the narrowest text box: one that would get less moves to a new row
/// (BH-start-43). `size` is then asked again, and its last answer for a piece is the one placed.
pub fn place_narrowest(
    template: &Template,
    columns: u16,
    cell_width: f32,
    narrowest: u16,
    mut size: impl FnMut(&Piece, u16) -> Option<GridSize>,
) -> Vec<Placed> {
    let drawn = template.drawn(columns);
    let arranged = template.at(drawn);
    let design = arranged.design_columns;
    let area = area(template, columns, cell_width);
    let wide = area.width;
    let mut pieces: Vec<&Piece> = arranged.pieces.iter().filter(|p| p.visible).collect();
    let mut placed: Vec<(&Piece, CellRect)> = Vec::new();
    let anchor = arranged.layout.anchor;
    // For each piece of art: the row the template ends it at, and how many rows earlier it ends.
    let mut spared: Vec<(u16, u16)> = Vec::new();
    let is_art = |p: &Piece| matches!(p.kind, PieceKind::Art { .. });

    if area.stacked {
        let mut row = 0u16;
        for piece in pieces {
            let Some(size) = size(piece, wide) else {
                continue;
            };
            let col = if arranged.layout.stack_align == StackAlign::Center {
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
        let scale = |v: u16| (f32::from(v) * f32::from(wide) / f32::from(design)).round() as u16;
        // Art first, so that the boxes give way to it.
        pieces.sort_by_key(|p| (!is_art(p), p.y));
        let has_art = pieces.iter().any(|p| is_art(p));
        for &piece in &pieces {
            let mut col = scale(piece.x);
            let mut row = piece.y;
            // Under art that gave way to a smaller version, a piece moves up with its end.
            if anchor != Anchor::Spread {
                let above = spared.iter().filter(|(end, _)| *end <= piece.y);
                row -= above.map(|(_, rows)| *rows).max().unwrap_or(0).min(row);
            }
            let size = if is_art(piece) {
                // At the left edge there is nothing beside it to keep free: the window is its room.
                let room = if anchor == Anchor::Left {
                    columns
                } else {
                    wide
                };
                let end = piece.y.saturating_add(piece.height);
                // A picture with a size of its own shrinks in proportion, so that the pictures
                // beside each other stay so.
                let resizes = matches!(piece.kind, PieceKind::Art { size: Some(_), .. });
                // Under a maximum width, the columns of a large size are not those of its
                // 200 columns: pictures that fit beside each other in them keep their widths.
                let held = drawn == SizeClass::Large
                    && arranged.layout.mode == LayoutMode::MaxWidth
                    && beside(piece, &pieces) <= wide;
                let offered = if resizes && !held && crowded(piece, &pieces, wide, design) {
                    scale(piece.width)
                } else {
                    room
                };
                let Some(size) = size(piece, offered) else {
                    spared.push((end, end.saturating_sub(row).saturating_add(1)));
                    continue;
                };
                spared.push((end, end.saturating_sub(row.saturating_add(size.rows))));
                // Art that the template centres stays centred at its own width.
                if anchor != Anchor::Left
                    && piece.x.saturating_add(piece.width / 2).abs_diff(design / 2) <= 2
                {
                    col = col
                        .saturating_add(scale(piece.width) / 2)
                        .saturating_sub(size.cols / 2);
                }
                col = col.min(room.saturating_sub(size.cols));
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
        let room = reflow::Room {
            // Under a maximum width, the large size has no window as wide as it counts from.
            from: if drawn == SizeClass::Large {
                LARGE_FROM.min(wide)
            } else {
                reflow::WIDE_FROM
            },
            design,
            columns,
            wide,
            narrowest,
        };
        reflow::reflow(&mut placed, &room, &mut size);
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
