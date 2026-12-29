//! Closing views, tabs and the window, and the question before a program is killed or a paste
//! runs.

use std::thread::{self, JoinHandle};

use tb_core::id::ViewId;
use tb_panes::{Closed, TabId};

use super::{Ask, Effect, Session, Terminal, draw};

impl Terminal {
    /// Takes the view away without asking; its neighbour gets the space.
    pub(super) fn close(&mut self, id: ViewId) -> Vec<Effect> {
        let Some(session) = self.tabs.sessions.remove(&id) else {
            return Vec::new();
        };
        let in_front = self.tabs.panes.focused() == id;
        if in_front {
            self.close_menu();
        }
        // Waits for the shell to die, so not on this thread.
        if let Ok(view) = session.shell {
            self.ending.retain(|shell| !shell.is_finished());
            self.ending.push(thread::spawn(move || drop(view)));
        }
        let closed = self.tabs.panes.close(id);
        let tabs = self.tabs.panes.tabs();
        self.tabs.names.retain(|tab, _| tabs.contains(tab));
        // The bar that holds the field goes with the second tab.
        if self
            .renaming
            .as_ref()
            .is_some_and(|r| tabs.len() < 2 || !tabs.contains(&r.tab))
        {
            self.renaming = None;
        }
        let gone = match self.ask {
            Some(Ask::CloseView(a) | Ask::Paste(a, _)) => a == id,
            Some(Ask::CloseTab(tab)) => self.tabs.views(tab).is_empty(),
            _ => false,
        };
        if gone {
            self.ask = None;
        }
        if closed == Ok(Closed::LastView) {
            return vec![Effect::CloseWindow];
        }
        if in_front {
            self.switched();
        }
        self.drag = None;
        self.relayout();
        Vec::new()
    }

    /// Ends every shell of a window that is going, each on a thread of its own: one that is slow
    /// to die takes up to a second. Join them before the program ends; those of views closed just
    /// before, such as the last one, are among them.
    pub fn shut_down(&mut self) -> Vec<JoinHandle<()>> {
        let sessions = self.tabs.sessions.drain();
        let views = sessions.filter_map(|(_, session)| session.shell.ok());
        let mut ending = std::mem::take(&mut self.ending);
        ending.extend(views.map(|view| thread::spawn(move || drop(view))));
        ending
    }

    /// Says what a plugin command is changing. It ends with the window, so closing that asks.
    pub fn set_plugin_job(&mut self, job: Option<String>) {
        self.dirty |= job != self.plugin_job;
        self.plugin_job = job;
    }

    /// The close question stands and may be settled by the plugin command ending.
    pub fn awaits_plugin_job(&self) -> bool {
        self.plugin_job.is_some() && matches!(self.ask, Some(Ask::CloseWindow { plugin: true }))
    }

    /// Once the plugin command a close question named has ended: closes the window if that was
    /// all there was to ask about, as the user wanted. A running program keeps the question.
    pub fn settle_question(&mut self) -> Vec<Effect> {
        let named = matches!(self.ask, Some(Ask::CloseWindow { plugin: true }));
        if !named || self.plugin_job.is_some() {
            return Vec::new();
        }
        if self.tabs.sessions.values().any(Session::busy) {
            self.ask = Some(Ask::CloseWindow { plugin: false });
            return Vec::new();
        }
        self.answer(true)
    }

    /// Asks before `closing` views go, if they are all there are and a plugin command runs.
    fn asks_for_plugin_job(&mut self, closing: usize) -> bool {
        if self.plugin_job.is_none() || closing < self.tabs.sessions.len() {
            return false;
        }
        self.ask = Some(Ask::CloseWindow { plugin: true });
        self.dirty = true;
        true
    }

    /// Closes the view, or asks first when it runs a program (BR-term-07).
    pub(super) fn close_view(&mut self, id: ViewId) -> Vec<Effect> {
        if self.asks_for_plugin_job(1) {
            return Vec::new();
        }
        if self.tabs.sessions.get(&id).is_some_and(Session::busy) {
            self.ask = Some(Ask::CloseView(id));
            self.dirty = true;
            return Vec::new();
        }
        self.close(id)
    }

    /// Closes every view of a tab, or asks first when one runs a program.
    pub(super) fn close_tab(&mut self, index: usize) -> Vec<Effect> {
        let Some(&tab) = self.tabs.panes.tabs().get(index) else {
            return Vec::new();
        };
        let views = self.tabs.views(tab);
        if self.asks_for_plugin_job(views.len()) {
            return Vec::new();
        }
        let busy = views
            .into_iter()
            .find(|id| self.tabs.sessions.get(id).is_some_and(Session::busy));
        if let Some(busy) = busy {
            // The user sees what they are about to close.
            self.select(index);
            self.focus(busy);
            self.ask = Some(Ask::CloseTab(tab));
            self.dirty = true;
            return Vec::new();
        }
        self.close_all(tab)
    }

    pub(super) fn close_all(&mut self, tab: TabId) -> Vec<Effect> {
        let views = self.tabs.views(tab);
        views.into_iter().flat_map(|id| self.close(id)).collect()
    }

    /// The user asked to close the window.
    pub fn request_close(&mut self) -> Vec<Effect> {
        // The question must be seen.
        self.close_menu();
        self.renaming = None;
        let plugin = self.plugin_job.is_some();
        if plugin || self.tabs.sessions.values().any(Session::busy) {
            self.ask = Some(Ask::CloseWindow { plugin });
            self.dirty = true;
            return Vec::new();
        }
        vec![Effect::CloseWindow]
    }

    pub(super) fn answer(&mut self, yes: bool) -> Vec<Effect> {
        // Nothing is run that could not be seen; more room, and the same question takes a yes.
        let unseen = |text| draw::paste_lines(text, self.size.rows).is_none();
        if yes && matches!(&self.ask, Some(Ask::Paste(_, text)) if unseen(text)) {
            return Vec::new();
        }
        let Some(ask) = self.ask.take() else {
            return Vec::new();
        };
        self.dirty = true;
        match ask {
            _ if !yes => Vec::new(),
            Ask::CloseView(id) => self.close(id),
            Ask::CloseTab(tab) => self.close_all(tab),
            Ask::CloseWindow { .. } => vec![Effect::CloseWindow],
            Ask::Paste(id, text) => {
                if let Some(session) = self.tabs.sessions.get_mut(&id) {
                    session.typed = true;
                    if let Some(view) = session.view_mut() {
                        // Fails only for a shell that just exited.
                        let _ = view.paste(&text);
                    }
                }
                Vec::new()
            }
        }
    }
}
