//! Where the views are: new tabs and splits, the shell in each, the focus and their sizes.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_panes::SplitDirection;
use tb_term::{ShellCommand, View, ViewOptions};

use super::{Report, SCROLLBACK, Session, Tabs, Terminal, area};

impl Terminal {
    /// Gives every shell, in every tab, the size of its view.
    pub(super) fn relayout(&mut self) {
        let area = area(self.size, self.tabs.len() > 1);
        let Tabs {
            panes, sessions, ..
        } = &mut self.tabs;
        panes.resize(area);
        let front = panes.active_tab();
        for tab in panes.tabs() {
            // The tab is from the list, so it is there.
            let _ = panes.select_tab(tab);
            for pane in panes.layout().panes {
                if let Some(view) = sessions.get_mut(&pane.view).and_then(Session::view_mut) {
                    let size = pane.inner.size;
                    // Fails only for a shell that just exited.
                    let _ = view.resize(GridSize::new(size.cols.max(2), size.rows));
                }
            }
        }
        let _ = panes.select_tab(front);
        self.dirty = true;
    }

    /// Forgets what belonged to the view that had the focus.
    pub(super) fn switched(&mut self) {
        self.grab = None;
        self.drag = None;
        self.slash = None;
        self.renaming = None;
        self.menu.close();
        self.preedit.clear();
        self.dirty = true;
    }

    /// Where a new view starts: the folder of the one in front, when its shell reports it. Never
    /// one that names a server: any program can report it, and looking at it connects there.
    pub(super) fn folder_in_front(&self) -> Option<PathBuf> {
        let folder = self.view().and_then(View::cwd)?;
        (!names_a_server(folder) && folder.is_dir()).then(|| folder.to_owned())
    }

    /// Runs a shell in the view `id`, which already has its place.
    pub(super) fn start(&mut self, id: ViewId, folder: Option<PathBuf>) {
        let mut command = self.spawner.command.clone();
        command.cwd = folder.or(command.cwd);
        self.run(id, command);
    }

    /// A new tab that runs `command` instead of a shell, under the line `intro`. It stays when the
    /// program ends and then says `report`.
    pub fn run_in_new_tab(&mut self, command: ShellCommand, intro: &str, report: Report) {
        let id = self.next_id();
        self.tabs.panes.new_tab(id);
        self.tabs.panes.resize(area(self.size, self.tabs.len() > 1));
        self.run(id, command);
        if let Some(session) = self.tabs.sessions.get_mut(&id) {
            session.report = Some(report);
            if let Some(view) = session.view_mut() {
                view.feed_output(intro.as_bytes());
            }
        }
    }

    fn run(&mut self, id: ViewId, command: ShellCommand) {
        let program = command
            .program
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let wake = Arc::clone(&self.spawner.wake);
        let layout = self.tabs.panes.layout();
        let pane = layout.panes.iter().find(|p| p.view == id);
        let size = pane.map_or(self.size, |p| p.inner.size);
        let options = ViewOptions {
            command,
            size: GridSize::new(size.cols.max(2), size.rows.max(1)),
            scrollback_lines: SCROLLBACK,
        };
        let shell = View::spawn(id, options, Arc::new(move || wake(id)));
        let session = Session {
            id,
            shell: shell.map_err(|error| error.to_string()),
            program,
            born: Instant::now(),
            typed: false,
            ended: None,
            report: None,
        };
        self.tabs.sessions.insert(id, session);
        self.switched();
        self.relayout();
    }

    pub(super) fn next_id(&self) -> ViewId {
        ViewId(self.spawner.ids.fetch_add(1, Ordering::Relaxed))
    }

    pub(super) fn new_tab(&mut self) {
        let folder = self.folder_in_front();
        let id = self.next_id();
        self.tabs.panes.new_tab(id);
        // The top bar appears with the second tab and takes a row.
        self.tabs.panes.resize(area(self.size, self.tabs.len() > 1));
        self.start(id, folder);
    }

    /// Splits the view in front. Nothing happens when there is no room (BH-term-04).
    pub(super) fn split(&mut self, direction: SplitDirection) {
        let folder = self.folder_in_front();
        let id = self.next_id();
        let target = self.tabs.panes.focused();
        if self.tabs.panes.split(target, direction, id).is_ok() {
            self.start(id, folder);
        }
    }

    pub(super) fn select(&mut self, index: usize) {
        if let Some(&tab) = self.tabs.panes.tabs().get(index)
            && self.tabs.panes.select_tab(tab).is_ok()
        {
            self.switched();
        }
    }

    /// The next tab for `1`, the one before for `-1`, wrapping around.
    pub(super) fn step(&mut self, by: isize) {
        let len = self.tabs.len().cast_signed();
        let next = (self.tabs.active_index().cast_signed() + by).rem_euclid(len);
        self.select(next.cast_unsigned());
    }

    pub(super) fn focus(&mut self, id: ViewId) {
        if id != self.tabs.panes.focused() && self.tabs.panes.focus(id).is_ok() {
            self.switched();
        }
    }
}

/// True for `//server/share` and `\\\\server\\share`, in any mix of the two slashes.
fn names_a_server(folder: &Path) -> bool {
    let bytes = folder.as_os_str().as_encoded_bytes();
    matches!(bytes, [b'/' | b'\\', b'/' | b'\\', ..])
}
