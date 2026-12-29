//! The right-click menu (BH-term-11): when it opens and what its choices do. `tb-settings` draws it.

use tb_core::action::Action;
use tb_core::geom::{CellPos, GridSize};
use tb_core::id::{ThemeId, ViewId};
use tb_core::input::KeyEvent;
use tb_panes::SplitDirection;
use tb_panes::TabId;
use tb_settings::context_menu::{Offer, TabChoice};
use tb_settings::egui::{Vec2, pos2};
use tb_term::View;

use super::{Effect, Session, Terminal};
use crate::chrome::{self, BarHit};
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

    /// Opens the menu at a cell of the window: a tab's own on its name in the top bar.
    pub fn open_menu(&mut self, at: CellPos) {
        let in_bar = self.top() == 1 && at.row == 0;
        let hit = in_bar.then(|| chrome::bar_hit(&self.slots(), at.col));
        self.open_menu_on(at, hit.unwrap_or(BarHit::Nothing));
    }

    /// The same, for a place already looked up in the top bar.
    pub(super) fn open_menu_on(&mut self, at: CellPos, hit: BarHit) {
        let tab = match hit {
            BarHit::Tab(i) | BarHit::CloseTab(i) => self.tabs.panes.tabs().get(i).copied(),
            _ => None,
        };
        self.open_menu_for(at, tab);
    }

    fn open_menu_for(&mut self, at: CellPos, tab: Option<TabId>) {
        if self.ask.is_some() {
            return;
        }
        self.slash = None;
        self.renaming = None;
        self.menu_tab = tab;
        self.grab = None;
        self.drag = None;
        let view = self.view();
        let has_selection = view.and_then(View::selection_text).is_some();
        let commands = view.is_some_and(View::at_empty_prompt);
        let offer = Offer {
            split_right: self.can_split(SplitDirection::Right),
            split_down: self.can_split(SplitDirection::Down),
            commands,
            plugins: true,
            theme: Some(self.theme.clone()),
            shortcuts: self.shortcuts.clone(),
            tab: tab.is_some(),
        };
        let at = pos2(
            f32::from(at.col) * self.cell.x,
            f32::from(at.row) * self.cell.y,
        );
        self.menu.open_at(at, has_selection);
        self.menu.offer(offer);
        self.dirty = true;
    }

    /// Opens the menu under the text cursor, for the keyboard. While the tabs show, it is also
    /// the menu of the one in front.
    pub(super) fn open_menu_at_cursor(&mut self) {
        let front = self.tabs.panes.focused();
        let layout = self.tabs.panes.layout();
        let Some(pane) = layout.panes.iter().find(|p| p.view == front) else {
            return;
        };
        let view = self.tabs.sessions.get(&front).and_then(Session::view);
        let cursor = view.map_or_else(CellPos::default, |v| v.snapshot().cursor.pos);
        let GridSize { cols, rows } = self.size;
        let at = CellPos::new(
            (pane.inner.origin.col + cursor.col).min(cols),
            (pane.inner.origin.row + self.top() + cursor.row + 1).min(rows),
        );
        let tab = (self.top() == 1).then(|| self.tabs.panes.active_tab());
        self.open_menu_for(at, tab);
    }

    /// Does what was chosen in the menu.
    pub fn menu_chose(&mut self, action: Action) -> Vec<Effect> {
        self.dirty = true;
        if let Some(choice) = self.menu.take_tab_choice() {
            return self.tab_chose(choice);
        }
        match action {
            Action::OpenThemes => {
                let theme = self.menu.take_theme();
                theme.map(Effect::Theme).into_iter().collect()
            }
            _ => keys::of_action(action).map_or_else(Vec::new, |c| self.command(c)),
        }
    }

    fn tab_chose(&mut self, choice: TabChoice) -> Vec<Effect> {
        let tabs = self.tabs.panes.tabs();
        // It may have gone while the menu was open: its last shell can end at any time.
        let index = self.menu_tab.take();
        let Some(index) = index.and_then(|tab| tabs.iter().position(|&t| t == tab)) else {
            return Vec::new();
        };
        match choice {
            TabChoice::Rename => {
                self.start_rename(tabs[index]);
                Vec::new()
            }
            TabChoice::Close => self.close_tab(index),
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
