//! What the window shows: the views, the bars with the tab names and the folder, and the open
//! question.

use std::path::Path;

use tb_core::geom::CellPos;
use tb_panes::TabId;
use tb_term::View;

use super::{Ask, Pane, Session, Terminal};
use crate::chrome::{self, Question, Slot};

/// The most characters of a name that reach a tab or the window's title.
const TITLE: usize = 256;

/// A name that a program chose, made safe for the system: a NUL or an endless one crashes winit.
fn clean(name: &str) -> String {
    let printable = name.chars().filter(|c| !c.is_control()).take(TITLE);
    printable.collect::<String>().trim().to_owned()
}

/// The lines of the question about pasting `text` in a window of `rows`. `None` when not even the
/// first pasted line and how many more there are fit: such a paste is not taken.
pub(super) fn paste_lines(text: &str, rows: u16) -> Option<Vec<String>> {
    /// The most pasted lines the question shows.
    const MOST: usize = 4;
    // What `chrome::question` has room for when it is at its tightest.
    let room = usize::from(rows).saturating_sub(3);
    // A lone CR is sent as Enter too, so it ends a line here as well.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let total = text.lines().count();
    let what = if total == 1 {
        "a line that runs at once?".to_owned()
    } else {
        format!("{total} lines? Each line may run as a command.")
    };
    let pasted = |shown: usize| {
        let more = (total > shown).then(|| format!("  … {} more", total - shown));
        let first = text.lines().take(shown).map(|l| format!("  {l}"));
        first.chain(more)
    };
    let header = format!("Paste {what}");
    let mut lines = vec![header.clone(), String::new()];
    lines.extend(pasted(total.min(MOST)));
    if lines.len() <= room {
        return Some(lines);
    }
    // The blank line goes first, then pasted lines, then the question's own words.
    let needed = if total > 1 { 2 } else { 1 };
    if room < needed {
        return None;
    }
    let mut lines = Vec::new();
    if room > needed {
        lines.push(header);
    }
    let left = room - lines.len();
    let shown = if total <= left.min(MOST) {
        total
    } else {
        (left - 1).min(MOST)
    };
    lines.extend(pasted(shown));
    Some(lines)
}

impl Terminal {
    pub(super) fn slots(&self) -> Vec<Slot> {
        let tabs = self.tabs.panes.tabs();
        let mut anchor = self.tabs.active_index();
        let titles: Vec<String> = tabs
            .into_iter()
            .enumerate()
            .map(|(index, tab)| match self.name_field(tab) {
                Some(field) => {
                    // The row scrolls to the field.
                    anchor = index;
                    // One cell more, for the cursor.
                    format!("{} ", field.text)
                }
                None => self.tab_title(tab),
            })
            .collect();
        chrome::tab_slots(&titles, anchor, self.size.cols)
    }

    /// The name the user gave the tab, else the one of its view that has the focus.
    pub(super) fn tab_title(&self, tab: TabId) -> String {
        if let Some(name) = self.tabs.names.get(&tab) {
            return name.clone();
        }
        let view = self.tabs.panes.focused_in(tab).ok();
        let session = view.and_then(|id| self.tabs.sessions.get(&id));
        session.map_or_else(String::new, |s| self.title_of(s))
    }

    pub(super) fn folder_name(&self, path: &Path) -> String {
        let home = self.spawner.home.as_deref();
        match home.and_then(|h| path.strip_prefix(h).ok()) {
            Some(rest) if rest.as_os_str().is_empty() => "~".into(),
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        }
    }

    /// The program's title, else the last part of its folder, else the shell's name.
    pub(super) fn title_of(&self, session: &Session) -> String {
        let view = session.view();
        let title = view.and_then(View::title).map(clean);
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            return title;
        }
        if let Some(folder) = view.and_then(View::cwd) {
            let name = self.folder_name(folder);
            return clean(name.rsplit(['/', '\\']).next().unwrap_or(&name));
        }
        clean(&session.program)
    }

    /// The view in front shows something its shell printed, not only what templebash drew.
    pub fn shell_has_output(&self) -> bool {
        let view = self.tabs.active().and_then(Session::view);
        view.is_some_and(View::has_program_output)
    }

    /// The active tab's name, for the window.
    pub fn title(&self) -> String {
        self.tab_title(self.tabs.panes.active_tab())
    }

    /// The open question and where it stands.
    pub(super) fn question(&self) -> Option<(CellPos, Question)> {
        let (lines, yes, no) = match self.ask.as_ref()? {
            Ask::CloseView(_) if self.tabs.views(self.tabs.panes.active_tab()).len() > 1 => (
                vec!["A program is still running in this view.".to_owned()],
                "[y] close view",
                "[n] keep",
            ),
            Ask::CloseView(_) | Ask::CloseTab(_) => (
                vec!["A program is still running in this tab.".to_owned()],
                "[y] close tab",
                "[n] keep",
            ),
            Ask::CloseWindow { .. } => {
                let mut lines = Vec::new();
                if self.tabs.sessions.values().any(Session::busy) {
                    lines.push("A program is still running.".to_owned());
                }
                if let Some(job) = &self.plugin_job {
                    lines.push("A plugin command is still running:".to_owned());
                    lines.push(format!("  {job}"));
                }
                (lines, "[y] close window", "[n] keep")
            }
            Ask::Paste(_, text) => match paste_lines(text, self.size.rows) {
                Some(lines) => (lines, "[y] paste", "[n] cancel"),
                // Where `[y]` stands, which even the lowest box shows.
                None => (Vec::new(), "Too low to show the paste.", "[n] cancel"),
            },
        };
        let question = chrome::question(self.size, &lines, yes, no);
        let size = question.grid.size();
        let origin = CellPos::new(
            self.size.cols.saturating_sub(size.cols) / 2,
            self.size.rows.saturating_sub(size.rows) / 2,
        );
        Some((origin, question))
    }

    /// Everything on screen, back to front. The first pane is the focused view's.
    pub fn panes(&self, focused: bool) -> Vec<Pane> {
        let Some(session) = self.tabs.active() else {
            return Vec::new();
        };
        let typed_here = self.ask.is_none() && !self.menu.is_open() && self.renaming.is_none();
        let mut panes = self.view_panes(focused && typed_here);
        if self.top() == 1 {
            let active = self.tabs.active_index();
            let tabs = self.tabs.panes.tabs();
            let field = tabs
                .iter()
                .enumerate()
                .find_map(|(index, &tab)| Some((index, self.name_field(tab)?)));
            let slots = self.slots();
            let bar = chrome::tab_bar(self.size.cols, &slots, active, self.hover, field.as_ref());
            panes.push(Pane::chrome(CellPos::new(0, 0), bar));
        }
        let folder = session.view().and_then(View::cwd);
        let folder = folder.map_or_else(String::new, |f| self.folder_name(f));
        let ended = session.ended.map(|code| match session.report {
            Some(report) => report.line(code),
            None => format!("The shell ended at once with exit code {code}. Press Enter to close."),
        });
        let notice = ended.as_deref().or(self.notice.as_deref());
        let status = chrome::status_bar(self.size.cols, &folder, notice);
        let last = self.size.rows.saturating_sub(1);
        panes.push(Pane::chrome(CellPos::new(0, last), status));
        if let Some((origin, grid)) = self.command_menu() {
            panes.push(Pane::chrome(origin, grid));
        }
        if let Some((origin, question)) = self.question() {
            panes.push(Pane::chrome(origin, question.grid));
        }
        panes
    }
}
