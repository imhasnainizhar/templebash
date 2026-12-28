//! The right-click menu (BH-term-11): when it opens and what its choices do. `tb-settings` draws it.

use tb_core::action::Action;
use tb_core::geom::{CellPos, GridSize};
use tb_core::id::{ThemeId, ViewId};
use tb_core::input::KeyEvent;
use tb_panes::SplitDirection;
use tb_settings::context_menu::Offer;
use tb_settings::egui::{Vec2, pos2};
use tb_term::View;

use super::{Effect, Session, Terminal};
use crate::keys;

impl Terminal {
    /// The size of a cell in the menu's units.
    pub fn set_cell_size(&mut self, cell: Vec2) {
        self.cell = cell;
    }

    pub fn set_theme(&mut self, theme: ThemeId) {
        self.dirty |= theme != self.theme;
        self.theme = theme;
    }

    /// True when a split of the view in front would fit (BH-term-04).
    pub(super) fn can_split(&mut self, direction: SplitDirection) -> bool {
        // No shell ever has this number.
        const TRIAL: ViewId = ViewId(0);
        let front = self.tabs.panes.focused();
        let fits = self.tabs.panes.split(front, direction, TRIAL).is_ok();
        if fits {
            // Both succeed: the view was just added, and `front` was there before it.
            let _ = self.tabs.panes.close(TRIAL);
            let _ = self.tabs.panes.focus(front);
        }
        fits
    }

    /// Opens the menu at a cell of the window.
    pub fn open_menu(&mut self, at: CellPos) {
        if self.ask.is_some() {
            return;
        }
        self.slash = None;
        self.grab = None;
        self.drag = None;
        let view = self.view();
        let has_selection = view.and_then(View::selection_text).is_some();
        let commands = view.is_some_and(View::at_empty_prompt);
        let offer = Offer {
            split_right: self.can_split(SplitDirection::Right),
            split_down: self.can_split(SplitDirection::Down),
            commands,
            // Listed once those screens exist.
            settings: false,
            plugins: false,
            theme: Some(self.theme.clone()),
            shortcuts: self.shortcuts.clone(),
        };
        let at = pos2(
            f32::from(at.col) * self.cell.x,
            f32::from(at.row) * self.cell.y,
        );
        self.menu.open_at(at, has_selection);
        self.menu.offer(offer);
        self.dirty = true;
    }

    /// Opens the menu under the text cursor, for the keyboard.
    pub(super) fn open_menu_at_cursor(&mut self) {
        let front = self.tabs.panes.focused();
        let layout = self.tabs.panes.layout();
        let Some(pane) = layout.panes.iter().find(|p| p.view == front) else {
            return;
        };
        let view = self.tabs.sessions.get(&front).and_then(Session::view);
        let cursor = view.map_or_else(CellPos::default, |v| v.snapshot().cursor.pos);
        let GridSize { cols, rows } = self.size;
        self.open_menu(CellPos::new(
            (pane.inner.origin.col + cursor.col).min(cols),
            (pane.inner.origin.row + self.top() + cursor.row + 1).min(rows),
        ));
    }

    /// Does what was chosen in the menu.
    pub fn menu_chose(&mut self, action: Action) -> Vec<Effect> {
        self.dirty = true;
        match action {
            Action::OpenThemes => {
                let theme = self.menu.take_theme();
                theme.map(Effect::Theme).into_iter().collect()
            }
            _ => keys::of_action(action).map_or_else(Vec::new, |c| self.command(c)),
        }
    }

    /// A key while the menu is open: none reaches the shell.
    pub(super) fn menu_key(&mut self, event: &KeyEvent) -> Vec<Effect> {
        self.dirty = true;
        match self.menu.key(event) {
            Some(action) => self.menu_chose(action),
            None => Vec::new(),
        }
    }

    pub fn close_menu(&mut self) {
        self.dirty |= self.menu.is_open();
        self.menu.close();
    }
}
