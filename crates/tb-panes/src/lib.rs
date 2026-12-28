//! The window's tabs, each a tree of splits, with focus and divider sizes.

// Stubs: the slice that implements this crate removes this line.
#![allow(unused_variables)]

use tb_core::action::Direction;
use tb_core::geom::{CellPos, CellRect, GridSize};
use tb_core::id::ViewId;

/// The smallest a view gets (BH-term-04).
pub const MIN_VIEW: GridSize = GridSize::new(20, 4);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u32);

/// Names a divider until the tree changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DividerId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    Right,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneRect {
    pub view: ViewId,
    /// With its border.
    pub outer: CellRect,
    /// The cells of the view's grid.
    pub inner: CellRect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DividerRect {
    pub id: DividerId,
    pub rect: CellRect,
    /// The side of the split that made it.
    pub split: SplitDirection,
}

/// The active tab, placed in the area between the bars.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaneLayout {
    pub panes: Vec<PaneRect>,
    pub dividers: Vec<DividerRect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    /// The tab stays, with this view focused.
    Focus(ViewId),
    /// The view was the last of its tab. Another tab is now active.
    TabClosed(ViewId),
    /// The window has nothing left (BR-term-06).
    LastView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PaneError {
    #[error("there is no view {0:?}")]
    UnknownView(ViewId),
    #[error("there is no tab {0:?}")]
    UnknownTab(TabId),
    #[error("there is not enough room")]
    TooSmall,
}

/// The tabs of one window. Holds view ids, never shells.
#[derive(Debug)]
pub struct Workspace {
    _private: (),
}

impl Workspace {
    /// One tab with one view.
    pub fn new(first: ViewId, area: GridSize) -> Self {
        todo!()
    }

    pub fn resize(&mut self, area: GridSize) {
        todo!()
    }

    /// Adds a tab and makes it active.
    pub fn new_tab(&mut self, view: ViewId) -> TabId {
        todo!()
    }

    /// Tabs in bar order.
    pub fn tabs(&self) -> Vec<TabId> {
        todo!()
    }

    pub fn active_tab(&self) -> TabId {
        todo!()
    }

    pub fn select_tab(&mut self, tab: TabId) -> Result<(), PaneError> {
        todo!()
    }

    pub fn views(&self, tab: TabId) -> Result<Vec<ViewId>, PaneError> {
        todo!()
    }

    /// Splits `target` and focuses `new`.
    pub fn split(
        &mut self,
        target: ViewId,
        direction: SplitDirection,
        new: ViewId,
    ) -> Result<(), PaneError> {
        todo!()
    }

    pub fn close(&mut self, view: ViewId) -> Result<Closed, PaneError> {
        todo!()
    }

    pub fn focused(&self) -> ViewId {
        todo!()
    }

    pub fn focus(&mut self, view: ViewId) -> Result<(), PaneError> {
        todo!()
    }

    /// False when there is no view that way.
    pub fn focus_towards(&mut self, direction: Direction) -> bool {
        todo!()
    }

    /// Swaps the focused view with its neighbour. False when there is none.
    pub fn swap_towards(&mut self, direction: Direction) -> bool {
        todo!()
    }

    /// Moves the focused view's nearest divider. False when it cannot move.
    pub fn resize_focused(&mut self, direction: Direction, cells: u16) -> bool {
        todo!()
    }

    /// Moves a divider under the pointer, as far as `MIN_VIEW` allows.
    pub fn drag_divider(&mut self, divider: DividerId, to: CellPos) {
        todo!()
    }

    pub fn layout(&self) -> PaneLayout {
        todo!()
    }
}
