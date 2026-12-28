//! What one window holds and how input changes it, without the window itself: tabs, their shells,
//! the bars and the questions.

mod splits;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tb_core::action::Shortcut;
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::input::{Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_core::settings::PaneStyle;
use tb_panes::{Closed, DividerId, SplitDirection, TabId, Workspace};
use tb_term::{ShellCommand, View, ViewEvent, ViewOptions};

use crate::chrome::{self, BarHit, Hover, Question, Slot};
use crate::keys::{self, Command, Scroll, Zoom};

const SCROLLBACK: usize = 10_000;
/// A shell that fails this soon, before anything was typed, stays on screen with what it said.
const FAILED_AT_ONCE: Duration = Duration::from_secs(2);
/// Cells a divider moves for one press of a resize key.
const RESIZE_STEP: u16 = 2;

/// How new tabs get their shells.
#[derive(Clone)]
pub struct Spawner {
    pub command: ShellCommand,
    /// Shared by all windows, so that a number is never used twice.
    pub ids: Arc<AtomicU64>,
    /// Called from any thread when a view has something to poll.
    pub wake: Arc<dyn Fn(ViewId) + Send + Sync>,
    pub home: Option<PathBuf>,
}

/// What the window must do for the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    CloseWindow,
    NewWindow,
    Copy(String),
    /// Read the clipboard and hand it to [`Terminal::paste`].
    Paste,
    Zoom(Zoom),
    /// Close every window.
    Quit,
}

/// One grid and where it goes, back to front.
pub struct Pane {
    pub view: Option<ViewId>,
    pub origin: CellPos,
    pub grid: GridSnapshot,
    pub focused: bool,
}

struct Session {
    id: ViewId,
    /// The shell, or why it could not start.
    shell: Result<View, String>,
    program: String,
    born: Instant,
    typed: bool,
    /// Set when the shell failed at once and the tab is kept to show why.
    ended: Option<u32>,
}

impl Session {
    fn view(&self) -> Option<&View> {
        self.shell.as_ref().ok()
    }

    fn view_mut(&mut self) -> Option<&mut View> {
        self.shell.as_mut().ok()
    }

    fn busy(&self) -> bool {
        self.view().is_some_and(View::is_busy)
    }
}

/// The window's tabs and their views: where they are, and the shell in each.
struct Tabs {
    panes: Workspace,
    /// Empty once the last view closed; the window goes then.
    sessions: HashMap<ViewId, Session>,
}

impl Tabs {
    fn len(&self) -> usize {
        self.panes.tabs().len()
    }

    /// The view that has the focus in the tab in front.
    fn active(&self) -> Option<&Session> {
        self.sessions.get(&self.panes.focused())
    }

    fn active_mut(&mut self) -> Option<&mut Session> {
        self.sessions.get_mut(&self.panes.focused())
    }

    fn active_index(&self) -> usize {
        let active = self.panes.active_tab();
        self.panes
            .tabs()
            .iter()
            .position(|&t| t == active)
            .unwrap_or(0)
    }

    fn views(&self, tab: TabId) -> Vec<ViewId> {
        self.panes.views(tab).unwrap_or_default()
    }
}

/// What a yes would do.
enum Ask {
    CloseView(ViewId),
    CloseTab(TabId),
    CloseWindow,
    Paste(ViewId, String),
}

pub struct Terminal {
    spawner: Spawner,
    tabs: Tabs,
    /// The whole window in cells.
    size: GridSize,
    shortcuts: Vec<Shortcut>,
    ask: Option<Ask>,
    notice: Option<String>,
    hover: Hover,
    /// This view holds the mouse until the button is released.
    grab: Option<ViewId>,
    /// The divider under a held button, its split, and how far off its first cell it was taken.
    drag: Option<(DividerId, SplitDirection, u16)>,
    style: PaneStyle,
    preedit: String,
    /// Something on screen changed since the last [`Terminal::take_dirty`].
    dirty: bool,
}

impl Terminal {
    /// A window of `size` cells with one tab.
    pub fn new(spawner: Spawner, size: GridSize, shortcuts: Vec<Shortcut>) -> Self {
        let id = ViewId(spawner.ids.fetch_add(1, Ordering::Relaxed));
        let mut terminal = Self {
            tabs: Tabs {
                panes: Workspace::new(id, area(size, false)),
                sessions: HashMap::new(),
            },
            spawner,
            size,
            shortcuts,
            ask: None,
            notice: None,
            hover: Hover::Away,
            grab: None,
            drag: None,
            style: PaneStyle::default(),
            preedit: String::new(),
            dirty: true,
        };
        terminal.start(id, None);
        terminal
    }

    /// How borders and dividers look.
    pub fn set_pane_style(&mut self, style: PaneStyle) {
        self.dirty |= style != self.style;
        self.style = style;
    }

    /// One quiet line in place of the bottom bar, until the next key.
    pub fn set_notice(&mut self, notice: String) {
        self.notice = Some(notice);
        self.dirty = true;
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn owns(&self, id: ViewId) -> bool {
        self.tabs.sessions.contains_key(&id)
    }

    fn view(&self) -> Option<&View> {
        self.tabs.active().and_then(Session::view)
    }

    fn view_mut(&mut self) -> Option<&mut View> {
        self.tabs.active_mut().and_then(Session::view_mut)
    }

    /// The rows of the top bar. It is hidden while there is one tab, as in the approved look.
    fn top(&self) -> u16 {
        u16::from(self.tabs.len() > 1)
    }

    pub fn resize(&mut self, size: GridSize) {
        self.size = size;
        self.relayout();
    }

    /// Gives every shell, in every tab, the size of its view.
    fn relayout(&mut self) {
        let area = area(self.size, self.tabs.len() > 1);
        let Tabs { panes, sessions } = &mut self.tabs;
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
    fn switched(&mut self) {
        self.grab = None;
        self.drag = None;
        self.preedit.clear();
        self.dirty = true;
    }

    /// Where a new view starts: the folder of the one in front, when its shell reports it.
    fn folder_in_front(&self) -> Option<PathBuf> {
        let folder = self.view().and_then(View::cwd)?;
        folder.is_dir().then(|| folder.to_owned())
    }

    /// Runs a shell in the view `id`, which already has its place.
    fn start(&mut self, id: ViewId, folder: Option<PathBuf>) {
        let mut command = self.spawner.command.clone();
        command.cwd = folder.or(command.cwd);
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
        };
        self.tabs.sessions.insert(id, session);
        self.switched();
        self.relayout();
    }

    fn next_id(&self) -> ViewId {
        ViewId(self.spawner.ids.fetch_add(1, Ordering::Relaxed))
    }

    fn new_tab(&mut self) {
        let folder = self.folder_in_front();
        let id = self.next_id();
        self.tabs.panes.new_tab(id);
        // The top bar appears with the second tab and takes a row.
        self.tabs.panes.resize(area(self.size, self.tabs.len() > 1));
        self.start(id, folder);
    }

    /// Splits the view in front. Nothing happens when there is no room (BH-term-04).
    fn split(&mut self, direction: SplitDirection) {
        let folder = self.folder_in_front();
        let id = self.next_id();
        let target = self.tabs.panes.focused();
        if self.tabs.panes.split(target, direction, id).is_ok() {
            self.start(id, folder);
        }
    }

    fn select(&mut self, index: usize) {
        if let Some(&tab) = self.tabs.panes.tabs().get(index)
            && self.tabs.panes.select_tab(tab).is_ok()
        {
            self.switched();
        }
    }

    /// The next tab for `1`, the one before for `-1`, wrapping around.
    fn step(&mut self, by: isize) {
        let len = self.tabs.len().cast_signed();
        let next = (self.tabs.active_index().cast_signed() + by).rem_euclid(len);
        self.select(next.cast_unsigned());
    }

    fn focus(&mut self, id: ViewId) {
        if id != self.tabs.panes.focused() && self.tabs.panes.focus(id).is_ok() {
            self.switched();
        }
    }

    /// Takes the view away without asking; its neighbour gets the space.
    fn close(&mut self, id: ViewId) -> Vec<Effect> {
        let Some(session) = self.tabs.sessions.remove(&id) else {
            return Vec::new();
        };
        let in_front = self.tabs.panes.focused() == id;
        // Waits for the shell to die, so not on this thread.
        if let Ok(view) = session.shell {
            thread::spawn(move || drop(view));
        }
        let closed = self.tabs.panes.close(id);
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

    /// Closes the view, or asks first when it runs a program (BR-term-07).
    fn close_view(&mut self, id: ViewId) -> Vec<Effect> {
        if self.tabs.sessions.get(&id).is_some_and(Session::busy) {
            self.ask = Some(Ask::CloseView(id));
            self.dirty = true;
            return Vec::new();
        }
        self.close(id)
    }

    /// Closes every view of a tab, or asks first when one runs a program.
    fn close_tab(&mut self, index: usize) -> Vec<Effect> {
        let Some(&tab) = self.tabs.panes.tabs().get(index) else {
            return Vec::new();
        };
        let busy = self
            .tabs
            .views(tab)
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

    fn close_all(&mut self, tab: TabId) -> Vec<Effect> {
        let views = self.tabs.views(tab);
        views.into_iter().flat_map(|id| self.close(id)).collect()
    }

    /// The user asked to close the window.
    pub fn request_close(&mut self) -> Vec<Effect> {
        if self.tabs.sessions.values().any(Session::busy) {
            self.ask = Some(Ask::CloseWindow);
            self.dirty = true;
            return Vec::new();
        }
        vec![Effect::CloseWindow]
    }

    fn answer(&mut self, yes: bool) -> Vec<Effect> {
        let Some(ask) = self.ask.take() else {
            return Vec::new();
        };
        self.dirty = true;
        match ask {
            _ if !yes => Vec::new(),
            Ask::CloseView(id) => self.close(id),
            Ask::CloseTab(tab) => self.close_all(tab),
            Ask::CloseWindow => vec![Effect::CloseWindow],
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

    pub fn key(&mut self, event: &KeyEvent) -> Vec<Effect> {
        if self.ask.is_some() {
            return match event.key {
                Key::Char('y') if !event.repeat => self.answer(true),
                Key::Char('n') | Key::Escape => self.answer(false),
                _ => Vec::new(),
            };
        }
        if self.notice.take().is_some() {
            self.dirty = true;
        }
        let alt_screen = self.view().is_some_and(|v| v.snapshot().alt_screen);
        // With one view there is nothing to move between, so the keys stay the program's.
        let alone = self.tabs.views(self.tabs.panes.active_tab()).len() < 2;
        let command = keys::command(event, &self.shortcuts, alt_screen).filter(|c| {
            !(alone && matches!(c, Command::Focus(_) | Command::Swap(_) | Command::Resize(_)))
        });
        if let Some(command) = command {
            // A held key must not open or close a row of tabs.
            let repeats = matches!(
                command,
                Command::Scroll(_) | Command::Zoom(_) | Command::Resize(_)
            );
            return if event.repeat && !repeats {
                Vec::new()
            } else {
                self.command(command)
            };
        }
        let Some(session) = self.tabs.active_mut() else {
            return Vec::new();
        };
        let (id, ended) = (session.id, session.ended.is_some());
        match session.view_mut() {
            Some(view) if !ended => {
                // Fails only for a shell that just exited; its exit event follows.
                let _ = view.send_key(event);
                session.typed = true;
                self.dirty = true;
                Vec::new()
            }
            _ if event.key == Key::Enter => self.close(id),
            _ => Vec::new(),
        }
    }

    fn command(&mut self, command: Command) -> Vec<Effect> {
        match command {
            Command::NewTab => self.new_tab(),
            Command::NewWindow => return vec![Effect::NewWindow],
            Command::CloseView => return self.close_view(self.tabs.panes.focused()),
            Command::SelectTab(index) => self.select(index),
            Command::NextTab => self.step(1),
            Command::PreviousTab => self.step(-1),
            Command::Split(direction) => self.split(direction),
            Command::Focus(direction) => {
                if self.tabs.panes.focus_towards(direction) {
                    self.switched();
                }
            }
            Command::Swap(direction) => {
                if self.tabs.panes.swap_towards(direction) {
                    self.relayout();
                }
            }
            Command::Resize(direction) => {
                if self.tabs.panes.resize_focused(direction, RESIZE_STEP) {
                    self.relayout();
                }
            }
            Command::Copy => {
                let text = self.view().and_then(View::selection_text);
                return text.map(Effect::Copy).into_iter().collect();
            }
            Command::Paste => return vec![Effect::Paste],
            Command::Quit => return vec![Effect::Quit],
            Command::Zoom(zoom) => return vec![Effect::Zoom(zoom)],
            Command::Scroll(to) => {
                let rows = self.view().map_or(0, |v| v.snapshot().size().rows);
                let page = i32::from(rows.saturating_sub(1).max(1));
                if let Some(view) = self.view_mut() {
                    match to {
                        Scroll::PageUp => view.scroll(page),
                        Scroll::PageDown => view.scroll(-page),
                        Scroll::Top => view.scroll(i32::MAX / 2),
                        Scroll::Bottom => view.scroll_to_bottom(),
                    }
                    self.dirty = true;
                }
            }
        }
        Vec::new()
    }

    /// Text that an input method finished.
    pub fn commit(&mut self, text: &str) -> Vec<Effect> {
        self.preedit.clear();
        self.dirty = true;
        let Some(first) = text.chars().next() else {
            return Vec::new();
        };
        self.key(&KeyEvent {
            key: Key::Char(first),
            mods: Modifiers::empty(),
            text: Some(text.into()),
            repeat: false,
        })
    }

    /// Text that an input method is still composing.
    pub fn set_preedit(&mut self, text: String) {
        self.dirty |= self.preedit != text;
        self.preedit = text;
    }

    pub fn composing(&self) -> bool {
        !self.preedit.is_empty()
    }

    /// Pastes clipboard text, asking first when it could run a command (BR-term-14).
    pub fn paste(&mut self, text: &str) {
        if self.ask.is_some() || text.is_empty() {
            return;
        }
        let Some(session) = self.tabs.active_mut() else {
            return;
        };
        let id = session.id;
        let Some(view) = session.view_mut() else {
            return;
        };
        self.dirty = true;
        if view.paste_needs_confirmation(text) {
            self.ask = Some(Ask::Paste(id, text.to_owned()));
        } else {
            let _ = view.paste(text);
            session.typed = true;
        }
    }

    fn slots(&self) -> Vec<Slot> {
        let titles: Vec<String> = self
            .tabs
            .panes
            .tabs()
            .into_iter()
            .map(|tab| {
                let view = self.tabs.panes.focused_in(tab).ok();
                let session = view.and_then(|id| self.tabs.sessions.get(&id));
                session.map_or_else(String::new, |s| self.title_of(s))
            })
            .collect();
        chrome::tab_slots(&titles, self.tabs.active_index(), self.size.cols)
    }

    fn folder_name(&self, path: &Path) -> String {
        let home = self.spawner.home.as_deref();
        match home.and_then(|h| path.strip_prefix(h).ok()) {
            Some(rest) if rest.as_os_str().is_empty() => "~".into(),
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        }
    }

    /// The program's title, else the last part of its folder, else the shell's name.
    fn title_of(&self, session: &Session) -> String {
        let view = session.view();
        let title = view.and_then(View::title).map(|t| {
            let printable: String = t.chars().filter(|c| !c.is_control()).collect();
            printable.trim().to_owned()
        });
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            return title;
        }
        if let Some(folder) = view.and_then(View::cwd) {
            let name = self.folder_name(folder);
            return name.rsplit(['/', '\\']).next().unwrap_or(&name).to_owned();
        }
        session.program.clone()
    }

    /// The active tab's name, for the window.
    pub fn title(&self) -> String {
        self.tabs
            .active()
            .map_or_else(String::new, |s| self.title_of(s))
    }

    /// The open question and where it stands.
    fn question(&self) -> Option<(CellPos, Question)> {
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
            Ask::CloseWindow => (
                vec!["A program is still running.".to_owned()],
                "[y] close window",
                "[n] keep",
            ),
            Ask::Paste(_, text) => {
                let total = text.lines().count();
                let what = if total == 1 {
                    "a line that runs at once?".to_owned()
                } else {
                    format!("{total} lines? Each line may run as a command.")
                };
                let mut lines = vec![format!("Paste {what}"), String::new()];
                lines.extend(text.lines().take(4).map(|l| format!("  {l}")));
                if total > 4 {
                    lines.push(format!("  … {} more", total - 4));
                }
                (lines, "[y] paste", "[n] cancel")
            }
        };
        let question = chrome::question(self.size, &lines, yes, no);
        let size = question.grid.size();
        let origin = CellPos::new(
            self.size.cols.saturating_sub(size.cols) / 2,
            self.size.rows.saturating_sub(size.rows) / 2,
        );
        Some((origin, question))
    }

    /// A mouse event at a cell of the window.
    pub fn mouse(&mut self, event: MouseEvent) -> Vec<Effect> {
        let pressed = match event.kind {
            MouseKind::Press(button) => Some(button),
            _ => None,
        };
        if let Some((origin, question)) = self.question() {
            let col = event.pos.col.wrapping_sub(origin.col);
            let on_buttons = event.pos.row == origin.row + question.buttons;
            if pressed == Some(MouseButton::Left) && on_buttons {
                if question.yes.contains(&col) {
                    return self.answer(true);
                }
                if question.no.contains(&col) {
                    return self.answer(false);
                }
            }
            return Vec::new();
        }

        let free = self.grab.is_none() && self.drag.is_none();
        let in_bar = self.top() == 1 && event.pos.row == 0 && free;
        let slots = if in_bar { self.slots() } else { Vec::new() };
        let hit = chrome::bar_hit(&slots, event.pos.col);
        let hover = match hit {
            _ if !in_bar => Hover::Away,
            BarHit::Tab(i) | BarHit::CloseTab(i) => Hover::Tab(i),
            _ => Hover::Bar,
        };
        self.dirty |= hover != self.hover;
        self.hover = hover;
        if in_bar {
            match (pressed, hit) {
                (Some(MouseButton::Left), BarHit::Tab(i)) => self.select(i),
                (Some(MouseButton::Left), BarHit::CloseTab(i))
                | (Some(MouseButton::Middle), BarHit::Tab(i)) => return self.close_tab(i),
                (Some(MouseButton::Left), BarHit::NewTab) => self.new_tab(),
                _ => {}
            }
            return Vec::new();
        }

        self.pane_mouse(event)
    }

    /// Takes in what a view has to say.
    pub fn poll(&mut self, id: ViewId) -> Vec<Effect> {
        let shown = self.tabs.views(self.tabs.panes.active_tab()).contains(&id);
        let session = self.tabs.sessions.get_mut(&id);
        let events = session.and_then(Session::view_mut).map(View::poll_events);
        let mut effects = Vec::new();
        for event in events.into_iter().flatten() {
            match event {
                ViewEvent::OutputReady => self.dirty |= shown,
                ViewEvent::Title(_) | ViewEvent::Cwd(_) => self.dirty = true,
                ViewEvent::Bell => {}
                ViewEvent::CopyToClipboard(text) => effects.push(Effect::Copy(text)),
                ViewEvent::Exit(status) => {
                    let Some(session) = self.tabs.sessions.get_mut(&id) else {
                        continue;
                    };
                    let at_once = !session.typed && session.born.elapsed() < FAILED_AT_ONCE;
                    if status.code != 0 && at_once {
                        session.ended = Some(status.code);
                        self.dirty = true;
                    } else {
                        // BR-term-06.
                        effects.extend(self.close(id));
                    }
                }
            }
        }
        effects
    }

    /// Everything on screen, back to front. The first pane is the focused view's.
    pub fn panes(&self, focused: bool) -> Vec<Pane> {
        let Some(session) = self.tabs.active() else {
            return Vec::new();
        };
        let mut panes = self.view_panes(focused && self.ask.is_none());
        if self.top() == 1 {
            let active = self.tabs.active_index();
            let bar = chrome::tab_bar(self.size.cols, &self.slots(), active, self.hover);
            panes.push(Pane::chrome(CellPos::new(0, 0), bar));
        }
        let folder = session.view().and_then(View::cwd);
        let folder = folder.map_or_else(String::new, |f| self.folder_name(f));
        let ended = session.ended.map(|code| {
            format!("The shell ended at once with exit code {code}. Press Enter to close.")
        });
        let notice = ended.as_deref().or(self.notice.as_deref());
        let status = chrome::status_bar(self.size.cols, &folder, notice);
        let last = self.size.rows.saturating_sub(1);
        panes.push(Pane::chrome(CellPos::new(0, last), status));
        if let Some((origin, question)) = self.question() {
            panes.push(Pane::chrome(origin, question.grid));
        }
        panes
    }
}

/// The cells between the bars.
fn area(window: GridSize, top_bar: bool) -> GridSize {
    let bars = u16::from(top_bar) + 1;
    GridSize::new(window.cols.max(2), window.rows.saturating_sub(bars).max(1))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use tb_core::action::default_shortcuts;

    use super::*;

    /// A window with real shells, polled as the event loop does it.
    struct Window {
        terminal: Terminal,
        woken: Receiver<ViewId>,
        effects: Vec<Effect>,
    }

    impl Window {
        fn open() -> Self {
            let program = if cfg!(windows) {
                std::env::var_os("ComSpec").map_or_else(|| "cmd.exe".into(), PathBuf::from)
            } else {
                "/bin/sh".into()
            };
            let (sender, woken) = mpsc::channel();
            let spawner = Spawner {
                command: ShellCommand {
                    program,
                    args: Vec::new(),
                    env: Vec::new(),
                    cwd: None,
                },
                ids: Arc::new(AtomicU64::new(1)),
                wake: Arc::new(move |id| {
                    let _ = sender.send(id);
                }),
                home: None,
            };
            Self {
                terminal: Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts()),
                woken,
                effects: Vec::new(),
            }
        }

        fn press(&mut self, key: Key, mods: Modifiers, text: Option<&str>) {
            let event = KeyEvent {
                key,
                mods,
                text: text.map(Into::into),
                repeat: false,
            };
            let effects = self.terminal.key(&event);
            self.effects.extend(effects);
        }

        fn alt(&mut self, c: char) {
            self.press(Key::Char(c), Modifiers::ALT, None);
        }

        fn run(&mut self, line: &str) {
            for c in line.chars() {
                let text = c.to_string();
                self.press(Key::Char(c), Modifiers::empty(), Some(&text));
            }
            self.press(Key::Enter, Modifiers::empty(), None);
        }

        fn screen(&self) -> String {
            Self::text(self.terminal.panes(true).iter())
        }

        /// The grid of the tab in front, without the bars: a tab's name may hold the same words.
        fn view_text(&self) -> String {
            Self::text(self.terminal.panes(true).iter().take(1))
        }

        fn text<'a>(panes: impl Iterator<Item = &'a Pane>) -> String {
            let rows = panes.flat_map(|p| {
                let cols = usize::from(p.grid.size().cols);
                p.grid.cells().chunks(cols)
            });
            rows.map(|row| row.iter().map(|c| c.ch).collect::<String>() + "\n")
                .collect()
        }

        fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
            let started = Instant::now();
            while !done(self) {
                assert!(
                    started.elapsed() < Duration::from_secs(20),
                    "no {what}:\n{}",
                    self.screen()
                );
                if let Ok(id) = self.woken.recv_timeout(Duration::from_millis(20)) {
                    let effects = self.terminal.poll(id);
                    self.effects.extend(effects);
                }
            }
        }

        fn shows(&mut self, text: &str) {
            self.wait(text, |w| w.view_text().contains(text));
        }
    }

    // Bug: after opening and closing tabs, keys reach a shell other than the one on screen.
    #[test]
    fn keys_reach_the_tab_on_screen() {
        let mut window = Window::open();
        window.run("echo alpha");
        window.shows("alpha");
        window.alt('t');
        window.run("echo bravo");
        window.shows("bravo");
        window.alt('t');
        window.run("echo charlie");
        window.shows("charlie");

        window.alt('2');
        window.alt('x');
        // The left neighbour is in front now.
        window.run("echo delta");
        window.shows("delta");
        assert!(window.view_text().contains("alpha"), "{}", window.screen());

        window.alt('2');
        window.shows("charlie");
        assert!(!window.view_text().contains("delta"), "{}", window.screen());
    }

    // Bugs: the last shell exits and an empty window stays; or one exit closes every tab.
    #[test]
    fn the_window_closes_with_its_last_shell() {
        let mut window = Window::open();
        window.alt('t');
        window.run("exit");
        window.wait("closed tab", |w| w.terminal.tabs.len() == 1);
        assert!(window.effects.is_empty(), "{:?}", window.effects);

        window.run("exit");
        window.wait("closed window", |w| {
            w.effects.contains(&Effect::CloseWindow)
        });
    }

    // Bug: closing a tab or the window kills a running program without a question (BR-term-07).
    // Windows cannot tell without the shell's prompt marks, which this shell does not print.
    #[cfg(unix)]
    #[test]
    fn closing_a_running_program_asks_first() {
        let mut window = Window::open();
        window.run("sleep 60");
        window.wait("running program", |w| {
            w.terminal.tabs.active().is_some_and(Session::busy)
        });

        window.alt('x');
        assert!(window.screen().contains("still running in this tab"));
        window.press(Key::Char('n'), Modifiers::empty(), Some("n"));
        let asked = window.terminal.request_close();
        assert!(window.screen().contains("close window"));
        assert!(asked.is_empty() && window.effects.is_empty(), "{asked:?}");

        window.press(Key::Char('y'), Modifiers::empty(), Some("y"));
        assert_eq!(window.effects, [Effect::CloseWindow]);
    }

    // Bugs: a click leaves the keys with the other view; closing one view ends the other's shell
    // or leaves the window on a view that is gone (BR-term-03).
    #[test]
    fn a_click_picks_the_view_and_closing_it_leaves_the_other() {
        let mut window = Window::open();
        window.run("echo alpha");
        window.shows("alpha");
        window.alt('r');
        window.run("echo bravo");
        window.shows("bravo");
        for kind in [
            MouseKind::Press(MouseButton::Left),
            MouseKind::Release(MouseButton::Left),
        ] {
            window.terminal.mouse(MouseEvent {
                kind,
                pos: CellPos::new(5, 5),
                side: tb_core::input::CellSide::Left,
                mods: Modifiers::empty(),
                clicks: 1,
            });
        }
        window.run("echo charlie");
        window.shows("charlie");
        assert!(window.view_text().contains("alpha"), "{}", window.screen());
        assert!(window.screen().contains("bravo"), "{}", window.screen());

        window.run("exit");
        window.wait("closed view", |w| w.terminal.tabs.sessions.len() == 1);
        assert!(window.effects.is_empty(), "{:?}", window.effects);
        window.run("echo delta");
        window.shows("delta");
        assert!(window.view_text().contains("bravo"), "{}", window.screen());
    }

    // Bug: the close mark of a tab kills a program in a view that has no focus (BR-term-07).
    #[cfg(unix)]
    #[test]
    fn closing_a_tab_asks_about_every_view_in_it() {
        let mut window = Window::open();
        window.run("sleep 60");
        window.wait("running program", |w| {
            w.terminal.tabs.active().is_some_and(Session::busy)
        });
        window.alt('r');
        window.alt('t');
        let effects = window.terminal.close_tab(0);
        assert!(effects.is_empty() && window.terminal.tabs.len() == 2);
        assert!(window.screen().contains("still running in this tab"));
    }
}
