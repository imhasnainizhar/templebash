//! The window's tabs, each a tree of splits, with focus and divider sizes.

mod tree;

use tb_core::action::Direction;
use tb_core::geom::{CellPos, CellRect, GridSize};
use tb_core::id::ViewId;
use tree::Node;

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
///
/// A view's `outer` rectangle holds its border and, in areas of 60 columns or more, one column of
/// padding inside it; a tab with one view has no border. Shrinking the area below what the views
/// need makes them smaller than [`MIN_VIEW`]; the sizes chosen for the splits come back when
/// there is room again.
#[derive(Debug)]
pub struct Workspace {
    /// Never empty.
    tabs: Vec<Tab>,
    active: usize,
    area: GridSize,
    next_tab: u32,
    next_divider: u32,
}

#[derive(Debug)]
struct Tab {
    id: TabId,
    root: Node,
    focused: ViewId,
}

impl Workspace {
    /// One tab with one view.
    pub fn new(first: ViewId, area: GridSize) -> Self {
        Self {
            tabs: vec![Tab {
                id: TabId(1),
                root: Node::Leaf(first),
                focused: first,
            }],
            active: 0,
            area,
            next_tab: 2,
            next_divider: 0,
        }
    }

    pub fn resize(&mut self, area: GridSize) {
        self.area = area;
    }

    /// Adds a tab and makes it active.
    pub fn new_tab(&mut self, view: ViewId) -> TabId {
        let id = TabId(self.next_tab);
        self.next_tab += 1;
        self.tabs.push(Tab {
            id,
            root: Node::Leaf(view),
            focused: view,
        });
        self.active = self.tabs.len() - 1;
        id
    }

    /// Tabs in bar order.
    pub fn tabs(&self) -> Vec<TabId> {
        self.tabs.iter().map(|t| t.id).collect()
    }

    pub fn active_tab(&self) -> TabId {
        self.tabs[self.active].id
    }

    fn tab(&self, id: TabId) -> Result<usize, PaneError> {
        let index = self.tabs.iter().position(|t| t.id == id);
        index.ok_or(PaneError::UnknownTab(id))
    }

    fn tab_of(&self, view: ViewId) -> Result<usize, PaneError> {
        let index = self.tabs.iter().position(|t| t.root.contains(view));
        index.ok_or(PaneError::UnknownView(view))
    }

    pub fn select_tab(&mut self, tab: TabId) -> Result<(), PaneError> {
        self.active = self.tab(tab)?;
        Ok(())
    }

    pub fn views(&self, tab: TabId) -> Result<Vec<ViewId>, PaneError> {
        Ok(self.tabs[self.tab(tab)?].root.views())
    }

    /// The view that has the focus when `tab` is active.
    pub fn focused_in(&self, tab: TabId) -> Result<ViewId, PaneError> {
        Ok(self.tabs[self.tab(tab)?].focused)
    }

    /// Splits `target` and focuses `new`.
    pub fn split(
        &mut self,
        target: ViewId,
        direction: SplitDirection,
        new: ViewId,
    ) -> Result<(), PaneError> {
        let index = self.tab_of(target)?;
        let layout = self.layout_of(&self.tabs[index]);
        let pane = layout.panes.iter().find(|p| p.view == target);
        let have = pane.map(|p| p.outer.size).unwrap_or_default();
        // Both halves are framed, also when the tab had one view without a frame.
        let need = tree::leaf_min(self.area);
        let (cols, rows) = match direction {
            SplitDirection::Right => (need.cols * 2, need.rows),
            SplitDirection::Down => (need.cols, need.rows * 2),
        };
        if have.cols < cols || have.rows < rows {
            return Err(PaneError::TooSmall);
        }
        let divider = DividerId(self.next_divider);
        self.next_divider += 1;
        let tab = &mut self.tabs[index];
        tab.root.split(target, divider, direction, new);
        tab.focused = new;
        self.active = index;
        Ok(())
    }

    /// Takes a view out; its neighbour gets the space. After [`Closed::LastView`] the workspace
    /// is as before: drop it.
    pub fn close(&mut self, view: ViewId) -> Result<Closed, PaneError> {
        let index = self.tab_of(view)?;
        let tab = &mut self.tabs[index];
        if let Some(neighbour) = tab.root.remove(view) {
            if tab.focused == view {
                tab.focused = neighbour;
            }
            return Ok(Closed::Focus(tab.focused));
        }
        if self.tabs.len() == 1 {
            return Ok(Closed::LastView);
        }
        self.tabs.remove(index);
        // The left neighbour of a closed active tab; otherwise the same tab as before.
        if index <= self.active {
            self.active = self.active.saturating_sub(1);
        }
        Ok(Closed::TabClosed(self.focused()))
    }

    pub fn focused(&self) -> ViewId {
        self.tabs[self.active].focused
    }

    /// Focuses a view, and makes its tab active.
    pub fn focus(&mut self, view: ViewId) -> Result<(), PaneError> {
        self.active = self.tab_of(view)?;
        self.tabs[self.active].focused = view;
        Ok(())
    }

    /// The nearest view beside the focused one.
    fn neighbour(&self, direction: Direction) -> Option<ViewId> {
        let layout = self.layout();
        let me = layout
            .panes
            .iter()
            .find(|p| p.view == self.focused())?
            .outer;
        // Start, end and doubled middle, along the direction and across it.
        let spans = |r: CellRect| {
            let x = (r.origin.col, r.origin.col + r.size.cols);
            let y = (r.origin.row, r.origin.row + r.size.rows);
            match direction {
                Direction::Left | Direction::Right => (x, y),
                Direction::Up | Direction::Down => (y, x),
            }
        };
        let (along, across) = spans(me);
        let middle = |s: (u16, u16)| u32::from(s.0) + u32::from(s.1);
        layout
            .panes
            .iter()
            .filter(|p| p.view != self.focused())
            .filter_map(|p| {
                let (a, c) = spans(p.outer);
                let gap = match direction {
                    Direction::Right | Direction::Down => a.0.checked_sub(along.1)?,
                    Direction::Left | Direction::Up => along.0.checked_sub(a.1)?,
                };
                let beside = c.0 < across.1 && across.0 < c.1;
                beside.then(|| ((gap, middle(c).abs_diff(middle(across))), p.view))
            })
            .min_by_key(|&(distance, _)| distance)
            .map(|(_, view)| view)
    }

    /// False when there is no view that way.
    pub fn focus_towards(&mut self, direction: Direction) -> bool {
        let found = self.neighbour(direction);
        if let Some(view) = found {
            self.tabs[self.active].focused = view;
        }
        found.is_some()
    }

    /// Swaps the focused view with its neighbour. False when there is none.
    pub fn swap_towards(&mut self, direction: Direction) -> bool {
        let found = self.neighbour(direction);
        if let Some(view) = found {
            let focused = self.focused();
            self.tabs[self.active].root.swap(focused, view);
        }
        found.is_some()
    }

    fn whole(&self) -> CellRect {
        CellRect {
            origin: CellPos::new(0, 0),
            size: self.area,
        }
    }

    /// Moves the focused view's nearest divider. False when it cannot move.
    pub fn resize_focused(&mut self, direction: Direction, cells: u16) -> bool {
        let axis = match direction {
            Direction::Left | Direction::Right => SplitDirection::Right,
            Direction::Up | Direction::Down => SplitDirection::Down,
        };
        let back = matches!(direction, Direction::Left | Direction::Up);
        let (whole, area) = (self.whole(), self.area);
        let focused = self.focused();
        let root = &mut self.tabs[self.active].root;
        let above = root.dividers_above(focused);
        // The closest one comes last.
        for divider in above.into_iter().rev() {
            let Some((split, rect)) = root.find(divider, whole, area) else {
                continue;
            };
            if split.direction != axis {
                continue;
            }
            let now = split.first_length(rect, area);
            let wanted = if back {
                now.saturating_sub(cells)
            } else {
                now.saturating_add(cells)
            };
            return split.set_first_length(wanted, rect, area);
        }
        false
    }

    /// Moves a divider under the pointer, as far as `MIN_VIEW` allows.
    pub fn drag_divider(&mut self, divider: DividerId, to: CellPos) {
        let (whole, area) = (self.whole(), self.area);
        let root = &mut self.tabs[self.active].root;
        let Some((split, rect)) = root.find(divider, whole, area) else {
            return;
        };
        // The pointer is on the last cell of the first side.
        let last = match split.direction {
            SplitDirection::Right => to.col.saturating_sub(rect.origin.col),
            SplitDirection::Down => to.row.saturating_sub(rect.origin.row),
        };
        split.set_first_length(last.saturating_add(1), rect, area);
    }

    fn layout_of(&self, tab: &Tab) -> PaneLayout {
        let mut layout = PaneLayout::default();
        let framed = !matches!(tab.root, Node::Leaf(_));
        tab.root.place(self.whole(), self.area, framed, &mut layout);
        layout
    }

    pub fn layout(&self) -> PaneLayout {
        self.layout_of(&self.tabs[self.active])
    }
}
