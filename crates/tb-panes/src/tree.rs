//! One tab's splits, and where they put the views on the grid.

use tb_core::geom::{CellPos, CellRect, GridSize};
use tb_core::id::ViewId;

use crate::{DividerId, DividerRect, MIN_VIEW, PaneLayout, PaneRect, SplitDirection};

/// Areas narrower than this drop the column of padding beside the text.
const PADDED_FROM: u16 = 60;

fn padding(area: GridSize) -> u16 {
    u16::from(area.cols >= PADDED_FROM)
}

/// The smallest a view with its border gets.
pub(crate) fn leaf_min(area: GridSize) -> GridSize {
    GridSize::new(MIN_VIEW.cols + 2 + 2 * padding(area), MIN_VIEW.rows + 2)
}

#[derive(Debug)]
pub(crate) enum Node {
    Leaf(ViewId),
    Split(Box<Split>),
}

#[derive(Debug)]
pub(crate) struct Split {
    id: DividerId,
    pub(crate) direction: SplitDirection,
    /// The first side's part of the whole, as a fraction. Kept as chosen, so that a smaller
    /// window does not change it.
    share: (u16, u16),
    first: Node,
    second: Node,
}

fn length(rect: CellRect, direction: SplitDirection) -> u16 {
    match direction {
        SplitDirection::Right => rect.size.cols,
        SplitDirection::Down => rect.size.rows,
    }
}

impl Split {
    fn minimums(&self, area: GridSize) -> (u16, u16) {
        (
            self.first.min(self.direction, area),
            self.second.min(self.direction, area),
        )
    }

    /// The first side's length when the split fills `rect`.
    pub(crate) fn first_length(&self, rect: CellRect, area: GridSize) -> u16 {
        let whole = length(rect, self.direction);
        let (first, second) = self.minimums(area);
        let needed = u32::from(first) + u32::from(second);
        let (part, of) = (u32::from(self.share.0), u32::from(self.share.1.max(1)));
        let wanted = (u32::from(whole) * part + of / 2) / of;
        let length = if needed <= u32::from(whole) {
            wanted.clamp(u32::from(first), u32::from(whole - second))
        } else {
            // No room for the minimum: both sides shrink alike.
            (u32::from(whole) * u32::from(first) / needed.max(1)).max(1)
        };
        u16::try_from(length).unwrap_or(whole).min(whole)
    }

    /// False when the first side already is as near to `wanted` as it can get.
    pub(crate) fn set_first_length(&mut self, wanted: u16, rect: CellRect, area: GridSize) -> bool {
        let whole = length(rect, self.direction);
        let (first, second) = self.minimums(area);
        let most = whole.saturating_sub(second);
        if first > most {
            return false;
        }
        let wanted = wanted.clamp(first, most);
        if wanted == self.first_length(rect, area) {
            return false;
        }
        self.share = (wanted, whole);
        true
    }

    fn sides(&self, rect: CellRect, area: GridSize) -> (CellRect, CellRect) {
        let at = self.first_length(rect, area);
        let (mut first, mut second) = (rect, rect);
        match self.direction {
            SplitDirection::Right => {
                first.size.cols = at;
                second.origin.col += at;
                second.size.cols -= at;
            }
            SplitDirection::Down => {
                first.size.rows = at;
                second.origin.row += at;
                second.size.rows -= at;
            }
        }
        (first, second)
    }

    /// The cells that can be dragged: where the two borders meet, or the lower border of the
    /// upper view, which leaves the lower view's top line to click on.
    fn divider(&self, rect: CellRect, area: GridSize) -> CellRect {
        let last = self.first_length(rect, area).saturating_sub(1);
        match self.direction {
            SplitDirection::Right => CellRect {
                origin: CellPos::new(rect.origin.col + last, rect.origin.row),
                size: GridSize::new(2, rect.size.rows),
            },
            SplitDirection::Down => CellRect {
                origin: CellPos::new(rect.origin.col, rect.origin.row + last),
                size: GridSize::new(rect.size.cols, 1),
            },
        }
    }
}

impl Node {
    fn min(&self, axis: SplitDirection, area: GridSize) -> u16 {
        match self {
            Self::Leaf(_) => {
                let leaf = leaf_min(area);
                match axis {
                    SplitDirection::Right => leaf.cols,
                    SplitDirection::Down => leaf.rows,
                }
            }
            Self::Split(split) => {
                let (first, second) = (split.first.min(axis, area), split.second.min(axis, area));
                if split.direction == axis {
                    first.saturating_add(second)
                } else {
                    first.max(second)
                }
            }
        }
    }

    pub(crate) fn contains(&self, view: ViewId) -> bool {
        match self {
            Self::Leaf(leaf) => *leaf == view,
            Self::Split(split) => split.first.contains(view) || split.second.contains(view),
        }
    }

    pub(crate) fn views(&self) -> Vec<ViewId> {
        match self {
            Self::Leaf(view) => vec![*view],
            Self::Split(split) => {
                let mut views = split.first.views();
                views.extend(split.second.views());
                views
            }
        }
    }

    pub(crate) fn split(
        &mut self,
        target: ViewId,
        id: DividerId,
        direction: SplitDirection,
        new: ViewId,
    ) {
        match self {
            Self::Leaf(view) if *view == target => {
                *self = Self::Split(Box::new(Split {
                    id,
                    direction,
                    share: (1, 2),
                    first: Self::Leaf(target),
                    second: Self::Leaf(new),
                }));
            }
            Self::Leaf(_) => {}
            Self::Split(split) => {
                split.first.split(target, id, direction, new);
                split.second.split(target, id, direction, new);
            }
        }
    }

    /// Takes `view` out and gives its space to the other side of its split. Returns the view
    /// that was next to it, or `None` when `view` is not below a split.
    pub(crate) fn remove(&mut self, view: ViewId) -> Option<ViewId> {
        let Self::Split(split) = self else {
            return None;
        };
        let is_view = |node: &Self| matches!(node, Self::Leaf(leaf) if *leaf == view);
        let kept_second = is_view(&split.first);
        if !kept_second && !is_view(&split.second) {
            return split
                .first
                .remove(view)
                .or_else(|| split.second.remove(view));
        }
        let kept = if kept_second {
            &mut split.second
        } else {
            &mut split.first
        };
        let kept = std::mem::replace(kept, Self::Leaf(view));
        let views = kept.views();
        let neighbour = if kept_second {
            views.first()
        } else {
            views.last()
        };
        let neighbour = neighbour.copied();
        *self = kept;
        neighbour
    }

    pub(crate) fn swap(&mut self, a: ViewId, b: ViewId) {
        match self {
            Self::Leaf(view) if *view == a => *view = b,
            Self::Leaf(view) if *view == b => *view = a,
            Self::Leaf(_) => {}
            Self::Split(split) => {
                split.first.swap(a, b);
                split.second.swap(a, b);
            }
        }
    }

    /// The dividers of the splits that hold `view`, the outermost first.
    pub(crate) fn dividers_above(&self, view: ViewId) -> Vec<DividerId> {
        let Self::Split(split) = self else {
            return Vec::new();
        };
        let side = if split.first.contains(view) {
            &split.first
        } else {
            &split.second
        };
        let mut above = vec![split.id];
        above.extend(side.dividers_above(view));
        above
    }

    /// The split of a divider, and the rectangle it fills when this node fills `rect`.
    pub(crate) fn find(
        &mut self,
        id: DividerId,
        rect: CellRect,
        area: GridSize,
    ) -> Option<(&mut Split, CellRect)> {
        let Self::Split(split) = self else {
            return None;
        };
        if split.id == id {
            return Some((split, rect));
        }
        let (first, second) = split.sides(rect, area);
        let split = &mut **split;
        split
            .first
            .find(id, first, area)
            .or_else(|| split.second.find(id, second, area))
    }

    /// Adds the views and dividers of this node, filling `rect`, to `layout`.
    pub(crate) fn place(
        &self,
        rect: CellRect,
        area: GridSize,
        framed: bool,
        layout: &mut PaneLayout,
    ) {
        match self {
            Self::Leaf(view) => {
                let (frame, pad) = (u16::from(framed), padding(area));
                let inner = CellRect {
                    origin: CellPos::new(rect.origin.col + frame + pad, rect.origin.row + frame),
                    size: GridSize::new(
                        rect.size.cols.saturating_sub(2 * (frame + pad)).max(1),
                        rect.size.rows.saturating_sub(2 * frame).max(1),
                    ),
                };
                layout.panes.push(PaneRect {
                    view: *view,
                    outer: rect,
                    inner,
                });
            }
            Self::Split(split) => {
                layout.dividers.push(DividerRect {
                    id: split.id,
                    rect: split.divider(rect, area),
                    split: split.direction,
                });
                let (first, second) = split.sides(rect, area);
                split.first.place(first, area, framed, layout);
                split.second.place(second, area, framed, layout);
            }
        }
    }
}
