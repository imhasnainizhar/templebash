//! The views of the tab in front: how they are drawn and where the mouse goes.

use tb_core::geom::{CellPos, CellRect, GridSize};
use tb_core::grid::GridSnapshot;
use tb_core::input::{MouseButton, MouseEvent, MouseKind};
use tb_panes::{DividerRect, PaneLayout, PaneRect, SplitDirection};
use tb_term::MouseOutcome;

use super::{Effect, Pane, Terminal};
use crate::chrome;

fn holds(rect: CellRect, at: CellPos) -> bool {
    (rect.origin.col..rect.origin.col + rect.size.cols).contains(&at.col)
        && (rect.origin.row..rect.origin.row + rect.size.rows).contains(&at.row)
}

fn pane_at(layout: &PaneLayout, at: CellPos) -> Option<PaneRect> {
    layout.panes.iter().find(|p| holds(p.outer, at)).copied()
}

fn divider(layout: &PaneLayout, at: CellPos) -> Option<DividerRect> {
    layout.dividers.iter().find(|d| holds(d.rect, at)).copied()
}

impl Pane {
    pub(super) fn chrome(origin: CellPos, grid: GridSnapshot) -> Self {
        Self {
            view: None,
            origin,
            grid,
            focused: false,
        }
    }
}

impl Terminal {
    /// A cell of the window, counted from below the top bar.
    fn below_bar(&self, at: CellPos) -> CellPos {
        CellPos::new(at.col, at.row.saturating_sub(self.top()))
    }

    /// The split whose divider is under the pointer, or is being dragged.
    pub fn divider_at(&self, at: CellPos) -> Option<SplitDirection> {
        if let Some((_, split, _)) = self.drag {
            return Some(split);
        }
        if self.ask.is_some() || at.row < self.top() {
            return None;
        }
        divider(&self.tabs.panes.layout(), self.below_bar(at)).map(|d| d.split)
    }

    /// The views of the tab in front, the focused one first, and then their borders.
    pub(super) fn view_panes(&self, focused: bool) -> Vec<Pane> {
        let top = self.top();
        let front = self.tabs.panes.focused();
        let mut layout = self.tabs.panes.layout();
        layout.panes.sort_by_key(|p| p.view != front);
        let split = layout.panes.len() > 1;
        let mut views = Vec::new();
        let mut frames = Vec::new();
        for PaneRect { view, outer, inner } in layout.panes {
            let Some(session) = self.tabs.sessions.get(&view) else {
                continue;
            };
            let mut grid = match &session.shell {
                Ok(shell) => shell.snapshot(),
                Err(error) => {
                    let mut lines = vec!["templebash could not start a shell.", error];
                    if cfg!(windows) {
                        lines.push("Install Git for Windows: https://git-scm.com/download/win");
                    }
                    lines.push(if split {
                        "Press Enter to close this view."
                    } else {
                        "Press Enter to close this tab."
                    });
                    chrome::message(inner.size, &lines)
                }
            };
            if view == front && self.composing() {
                chrome::preedit(&mut grid, &self.preedit);
            }
            views.push(Pane {
                view: Some(view),
                origin: CellPos::new(inner.origin.col, inner.origin.row + top),
                grid,
                focused: focused && view == front,
            });
            if split {
                let shift = |mut rect: CellRect| {
                    rect.origin.row += top;
                    rect
                };
                let title = self.title_of(session);
                let strips = chrome::frame(
                    shift(outer),
                    shift(inner),
                    self.style,
                    &title,
                    view == front,
                );
                frames.extend(strips.into_iter().map(|(at, grid)| Pane::chrome(at, grid)));
            }
        }
        views.extend(frames);
        views
    }

    /// A mouse event below the top bar: a divider, or one of the views.
    pub(super) fn pane_mouse(&mut self, event: MouseEvent) -> Vec<Effect> {
        let at = self.below_bar(event.pos);
        if let Some((id, split, offset)) = self.drag {
            match event.kind {
                MouseKind::Move { held: Some(_) } => {
                    let to = match split {
                        SplitDirection::Right => {
                            CellPos::new(at.col.saturating_sub(offset), at.row)
                        }
                        SplitDirection::Down => at,
                    };
                    self.tabs.panes.drag_divider(id, to);
                    self.relayout();
                }
                MouseKind::Release(_) | MouseKind::Move { held: None } => self.drag = None,
                _ => {}
            }
            return Vec::new();
        }

        let layout = self.tabs.panes.layout();
        let under = pane_at(&layout, at);
        let target = match event.kind {
            MouseKind::Press(button) => {
                let wants_menu = button == MouseButton::Right;
                if let Some(d) = divider(&layout, at) {
                    if button == MouseButton::Left {
                        self.drag = Some((d.id, d.split, at.col - d.rect.origin.col));
                    } else if wants_menu {
                        self.open_menu(event.pos);
                    }
                    return Vec::new();
                }
                let double = button == MouseButton::Left && event.clicks == 2;
                let Some(pane) = under else {
                    if wants_menu || double {
                        self.open_menu(event.pos);
                    }
                    return Vec::new();
                };
                self.focus(pane.view);
                // The top and bottom border only give the focus.
                let rows = pane.inner.origin.row..pane.inner.origin.row + pane.inner.size.rows;
                if !rows.contains(&at.row) {
                    if wants_menu {
                        self.open_menu(event.pos);
                    }
                    return Vec::new();
                }
                self.grab = Some(pane.view);
                Some(pane.view)
            }
            MouseKind::Release(_) => self.grab.take(),
            MouseKind::Move { .. } => {
                let front = self.tabs.panes.focused();
                let hovered = under.map(|p| p.view).filter(|&view| view == front);
                self.grab.or(hovered)
            }
            // The wheel scrolls the view under the pointer and leaves the focus.
            MouseKind::Scroll { .. } => {
                Some(under.map_or_else(|| self.tabs.panes.focused(), |p| p.view))
            }
        };
        let Some(pane) = layout.panes.iter().find(|p| Some(p.view) == target) else {
            return Vec::new();
        };
        let size: GridSize = pane.inner.size;
        let inside = MouseEvent {
            pos: CellPos::new(
                at.col
                    .saturating_sub(pane.inner.origin.col)
                    .min(size.cols.saturating_sub(1)),
                at.row
                    .saturating_sub(pane.inner.origin.row)
                    .min(size.rows.saturating_sub(1)),
            ),
            ..event
        };
        let session = self.tabs.sessions.get_mut(&pane.view);
        let outcome = session
            .and_then(|s| s.view_mut())
            .map(|view| view.send_mouse(&inside));
        // A view without a shell, or one that leaves a right click or a double click alone.
        let free = match outcome {
            Some(Ok(MouseOutcome::Ignored)) | None => true,
            Some(Ok(_)) => {
                self.dirty = true;
                false
            }
            Some(Err(_)) => false,
        };
        let asks = match event.kind {
            MouseKind::Press(MouseButton::Right) => true,
            MouseKind::Press(MouseButton::Left) => event.clicks == 2,
            _ => false,
        };
        if free && asks {
            self.open_menu(event.pos);
        }
        Vec::new()
    }
}
