//! What one window holds and how input changes it, without the window itself: tabs, their shells,
//! the bars and the questions.

mod closing;
mod draw;
mod menu;
mod rename;
mod screens;
mod scroll;
mod shell_files;
mod slash;
mod splits;
mod start;
mod suggest;
mod views;

pub use scroll::Scrolled;
pub use start::as_in_view;

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tb_core::action::Shortcut;
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::{ThemeId, ViewId};
use tb_core::input::{Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_core::settings::{PaneStyle, Suggestions};
use tb_core::template::Field;
use tb_core::theme::Theme;
use tb_panes::{DividerId, SplitDirection, TabId, Workspace};
use tb_plugins::Tool;
use tb_settings::context_menu::ContextMenu;
use tb_settings::egui::{Vec2, vec2};
use tb_term::{ShellCommand, View, ViewEvent};

use crate::chrome::{self, BarHit, Hover};
use crate::keys::{self, Command, Scroll, Zoom};
use crate::library::{Page, Tools};

const SCROLLBACK: usize = 10_000;
/// A shell that fails this soon, before anything was typed, stays on screen with what it said.
const FAILED_AT_ONCE: Duration = Duration::from_secs(2);
/// Cells a divider moves for one press of a resize key.
const RESIZE_STEP: u16 = 2;
const NEEDS_GIT_BASH: &str =
    "Linux commands need Git for Windows: https://git-scm.com/download/win";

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
    /// Select this theme.
    Theme(ThemeId),
    OpenSettings,
    /// Run first-run setup again.
    Setup,
    /// Close every window.
    Quit,
    /// A question opened that nobody asked for with a key or a click: it must not stay covered.
    ShowQuestion,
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
    /// Set when the program ended and its view is kept: a shell that failed at once, or the last
    /// view while a plugin command runs.
    ended: Option<u32>,
    /// The line of a view that is kept when its program ends: one that runs one program and not a
    /// shell, or the last view while a plugin command runs.
    report: Option<Report>,
    /// Held while the program of a tab that runs one program runs, for whoever waits for its end.
    running: Option<Arc<()>>,
    suggest: suggest::State,
}

impl Session {
    fn view(&self) -> Option<&View> {
        self.shell.as_ref().ok()
    }

    fn view_mut(&mut self) -> Option<&mut View> {
        self.shell.as_mut().ok()
    }

    fn busy(&self) -> bool {
        // A program that is not a shell is busy for as long as it runs.
        let runs = |v: &View| v.is_busy() || self.report.is_some() && v.exit_status().is_none();
        self.view().is_some_and(runs)
    }
}

/// The window's tabs and their views: where they are, and the shell in each.
struct Tabs {
    panes: Workspace,
    /// Empty once the last view closed; the window goes then.
    sessions: HashMap<ViewId, Session>,
    /// The names the user gave. A tab without one is named after its shell.
    names: HashMap<TabId, String>,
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
    /// The `bool`: the question names a running change.
    CloseView(ViewId, bool),
    CloseTab(TabId, bool),
    /// `plugin`: it names a running plugin command.
    CloseWindow {
        plugin: bool,
    },
    Paste(ViewId, String),
}

pub struct Terminal {
    spawner: Spawner,
    tabs: Tabs,
    /// The whole window in cells.
    size: GridSize,
    shortcuts: Vec<Shortcut>,
    ask: Option<Ask>,
    /// Shells of closed views that may still be ending.
    ending: Vec<JoinHandle<()>>,
    /// What a plugin command of this window is changing, while it runs.
    plugin_job: Option<String>,
    /// The plugin and MCP screens of the views.
    screens: Vec<screens::Panel>,
    /// What the screens run.
    pub tools: Tools,
    /// The shell's `PATH` is still asked for.
    pub looking: bool,
    /// The screen asked for meanwhile: its view, page and agent.
    screen_waits: Option<(ViewId, Page, Option<Tool>)>,
    notice: Option<String>,
    shell_files: shell_files::ShellFiles,
    hover: Hover,
    /// This view holds the mouse until the button is released.
    grab: Option<ViewId>,
    /// The divider under a held button, its split, and how far off its first cell it was taken.
    drag: Option<(DividerId, SplitDirection, u16)>,
    style: PaneStyle,
    suggestions: Suggestions,
    preedit: String,
    /// The theme in use, for the menus to mark.
    theme: ThemeId,
    /// The theme the start screen was drawn in.
    start_theme: Option<Theme>,
    /// What else it was drawn from.
    start_look: Option<start::Look>,
    /// The program of the view that has the start screen, whatever new views run since.
    start_program: PathBuf,
    /// What the system said for the start screen.
    start_values: HashMap<Field, String>,
    start_motion: start::Motion,
    start_refresh: start::Refresh,
    /// The line the `/` menu follows.
    slash: Option<slash::Slash>,
    /// The right-click menu.
    pub menu: ContextMenu,
    /// The tab the open menu is about.
    menu_tab: Option<TabId>,
    /// The tab whose name is being typed in the top bar.
    renaming: Option<rename::Rename>,
    /// The button that closed or used a menu is still down: its release is nobody's.
    swallow: bool,
    /// A cell in the right-click menu's units.
    cell: Vec2,
    /// How many of the panes last given are views and their borders.
    base_panes: Cell<usize>,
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
                names: HashMap::new(),
            },
            spawner,
            size,
            shortcuts,
            ask: None,
            ending: Vec::new(),
            plugin_job: None,
            screens: Vec::new(),
            tools: Tools::default(),
            looking: false,
            screen_waits: None,
            notice: None,
            shell_files: shell_files::ShellFiles::default(),
            hover: Hover::Away,
            grab: None,
            drag: None,
            style: PaneStyle::default(),
            suggestions: Suggestions::default(),
            preedit: String::new(),
            theme: tb_core::builtin::default_theme().id.clone(),
            start_theme: None,
            start_look: None,
            start_program: PathBuf::new(),
            start_values: HashMap::new(),
            start_motion: start::Motion::default(),
            start_refresh: start::Refresh::default(),
            slash: None,
            menu: ContextMenu::default(),
            menu_tab: None,
            renaming: None,
            swallow: false,
            cell: vec2(8.0, 16.0),
            base_panes: Cell::new(0),
            dirty: true,
        };
        terminal.start(id, None);
        terminal
    }

    /// Takes on shortcuts changed in Settings.
    pub fn set_shortcuts(&mut self, shortcuts: Vec<Shortcut>) {
        self.shortcuts = shortcuts;
    }

    /// The shell that new tabs and splits run. Views already open keep theirs.
    pub fn set_shell(&mut self, command: ShellCommand) {
        self.spawner.command = command;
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

    /// Says why Linux commands are missing when the default shell is the command prompt.
    pub fn explain_command_prompt(&mut self, fell_back: bool) {
        if fell_back {
            self.set_notice(NEEDS_GIT_BASH.into());
        }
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

    pub fn key(&mut self, event: &KeyEvent) -> Vec<Effect> {
        if self.ask.is_some() {
            // Ctrl+Y is bash's yank, not a yes.
            let plain = event.mods.is_empty() || event.mods == Modifiers::SHIFT;
            return match event.key {
                Key::Char('y' | 'Y') if plain && !event.repeat => self.answer(true),
                Key::Char('n') | Key::Escape => self.answer(false),
                _ => Vec::new(),
            };
        }
        if self.menu.is_open() {
            return self.menu_key(event);
        }
        if self.renaming.is_some() {
            return self.rename_key(event);
        }
        if self.notice.take().is_some() {
            self.dirty = true;
        }
        if let Some(index) = self.screen_of(self.tabs.panes.focused()) {
            return self.screen_key(index, event);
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
            // The command may change the line or leave the view.
            self.slash = None;
            return if event.repeat && !repeats {
                Vec::new()
            } else {
                self.command(command)
            };
        }
        if self.slash.is_some() {
            if let Some(effects) = self.slash_key(event) {
                return effects;
            }
        } else {
            self.watch_for_slash(event);
        }
        if let Some(effects) = self.suggest_key(event) {
            return effects;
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
            _ if event.key == Key::Enter => self.close_view(id),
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
            Command::Menu => self.open_menu_at_cursor(),
            Command::Commands => return self.open_commands(),
            Command::Settings => return vec![Effect::OpenSettings],
            Command::Plugins(only) => self.open_screen(Page::Plugins, only),
            Command::Mcp(only) => self.open_screen(Page::Mcp, only),
            Command::Skills(only) => self.open_screen(Page::Skills, only),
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
        if self.renaming.is_some() {
            self.type_name(text.lines().next().unwrap_or_default());
            return;
        }
        self.slash = None;
        if let Some(index) = self.screen_of(self.tabs.panes.focused()) {
            self.screen_paste(index, text);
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
        let asks = view.paste_needs_confirmation(text);
        if !asks {
            session.typed = true;
        }
        self.note_paste(text);
        if asks {
            self.ask = Some(Ask::Paste(id, text.to_owned()));
        } else if let Some(view) = self.view_mut() {
            let _ = view.paste(text);
        }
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

        // The click that closes the menu goes no further.
        if self.menu.is_open() {
            if pressed.is_some() {
                self.swallow = true;
                self.close_menu();
            }
            return Vec::new();
        }
        if self.swallow && pressed.is_none() {
            match event.kind {
                MouseKind::Release(_) | MouseKind::Move { held: None } => self.swallow = false,
                _ => {}
            }
            return Vec::new();
        }
        self.swallow = false;
        // The bar as the user sees it: a name field pushes the tabs to its right along.
        let free = self.grab.is_none() && self.drag.is_none();
        let in_bar = self.top() == 1 && event.pos.row == 0 && free;
        let slots = if in_bar { self.slots() } else { Vec::new() };
        // Only Enter keeps a name that is being typed.
        if pressed.is_some() && self.renaming.take().is_some() {
            self.dirty = true;
        }
        if let Some(effects) = self.command_menu_mouse(&event) {
            return effects;
        }
        if let Some(effects) = self.suggest_mouse(&event) {
            return effects;
        }
        let on_status = event.pos.row + 1 == self.size.rows;
        if on_status
            && pressed == Some(MouseButton::Left)
            && chrome::commands_hint(self.size.cols).contains(&event.pos.col)
        {
            return self.open_commands();
        }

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
                (Some(MouseButton::Right), _) => self.open_menu_on(event.pos, hit),
                (Some(MouseButton::Left), BarHit::Nothing) if event.clicks == 2 => {
                    self.open_menu_on(event.pos, hit);
                }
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
        if events
            .as_ref()
            .is_some_and(|e| e.contains(&ViewEvent::OutputReady))
        {
            self.echoed(id);
        }
        self.refresh_suggestions(id);
        self.take_answers();
        // A program took the terminal: the line is no longer the prompt's.
        if self.slash.is_some() && self.view().is_some_and(View::is_busy) {
            self.slash = None;
            self.dirty = true;
        }
        let mut effects = Vec::new();
        for event in events.into_iter().flatten().chain(self.due_exit(id)) {
            match event {
                ViewEvent::OutputReady => self.dirty |= shown,
                ViewEvent::Title(_) | ViewEvent::Cwd(_) => self.dirty = true,
                ViewEvent::Bell => {}
                ViewEvent::StartupOutputHidden { rows } => self.banner_hidden(rows),
                ViewEvent::StartupTakenOver { program } => self.taken_over(program),
                ViewEvent::CopyToClipboard(text) => effects.push(Effect::Copy(text)),
                ViewEvent::Exit(status) => {
                    if let Some(session) = self.tabs.sessions.get_mut(&id) {
                        session.running = None;
                    }
                    // A screen goes with its shell, after its change (BR-plug-17).
                    if self.holds_exit(id, status) {
                        continue;
                    }
                    self.drop_screens(id);
                    // The window's end is the command's end, so the last view does not go alone.
                    let asks = self.plugin_job.is_some() && self.tabs.sessions.len() == 1;
                    let Some(session) = self.tabs.sessions.get_mut(&id) else {
                        continue;
                    };
                    let at_once = !session.typed && session.born.elapsed() < FAILED_AT_ONCE;
                    if session.report.is_some() || status.code != 0 && at_once {
                        session.ended = Some(status.code);
                        self.dirty = true;
                    } else if asks {
                        session.ended = Some(status.code);
                        session.report = Some(Report::ExitCode);
                        self.slash = None;
                        effects.extend(self.request_close());
                        effects.push(Effect::ShowQuestion);
                    } else {
                        // The shell left by itself, so there is nothing to show in its view (BR-term-06).
                        effects.extend(self.close(id));
                    }
                }
            }
        }
        effects
    }
}

/// The last line of a tab whose program, not a shell, has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    /// Says whether the program did its job.
    Says {
        done: &'static str,
        failed: &'static str,
    },
    ExitCode,
}

impl Report {
    fn line(self, code: u32) -> String {
        match self {
            Self::Says { done, .. } if code == 0 => done.to_owned(),
            Self::Says { failed, .. } => failed.to_owned(),
            Self::ExitCode => format!("Ended with exit code {code}. Press Enter to close."),
        }
    }
}

/// The cells between the bars.
fn area(window: GridSize, top_bar: bool) -> GridSize {
    let bars = u16::from(top_bar) + 1;
    GridSize::new(window.cols.max(2), window.rows.saturating_sub(bars).max(1))
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    mod issues;
    mod last_review;
    mod menu_enter;
    mod menus;
    mod plugin_close;
    #[cfg(unix)]
    mod program_tab;
    mod review;
    mod screen_end;
    mod screens;
    #[cfg(unix)]
    mod scrollbar;
    mod slash;
    mod splits;
    mod start_screen;
    mod start_settings;
    #[cfg(unix)]
    mod start_shell;
    mod suggest;
    mod tabs;

    use std::sync::mpsc::{self, Receiver};

    use tb_core::action::{Action, default_shortcuts};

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

        /// Presses the chord the default set binds to `action`, which differs between systems.
        fn act(&mut self, action: Action) {
            let shortcut = default_shortcuts().into_iter().find(|s| s.action == action);
            let chord = shortcut.expect("a default chord").chord;
            self.press(chord.key, chord.mods, None);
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
        window.act(Action::NewTab);
        window.run("echo bravo");
        window.shows("bravo");
        window.act(Action::NewTab);
        window.run("echo charlie");
        window.shows("charlie");

        window.act(Action::SelectTab(2));
        window.act(Action::CloseView);
        // The left neighbour is in front now.
        window.run("echo delta");
        window.shows("delta");
        assert!(window.view_text().contains("alpha"), "{}", window.screen());

        window.act(Action::SelectTab(2));
        window.shows("charlie");
        assert!(!window.view_text().contains("delta"), "{}", window.screen());
    }

    // Bugs: the last shell exits and an empty window stays; or one exit closes every tab.
    #[test]
    fn the_window_closes_with_its_last_shell() {
        let mut window = Window::open();
        window.act(Action::NewTab);
        window.run("exit");
        window.wait("closed tab", |w| w.terminal.tabs.len() == 1);
        assert!(window.effects.is_empty(), "{:?}", window.effects);

        window.run("exit");
        window.wait("closed window", |w| {
            w.effects.contains(&Effect::CloseWindow)
        });
    }

    // Bug: a shell picked in Settings does not reach the new views of a window already open
    // (BR-shell-07).
    #[cfg(unix)]
    #[test]
    fn new_views_run_the_shell_picked_after_the_window_opened() {
        let mut window = Window::open();
        let mut picked = window.terminal.spawner.command.clone();
        picked.env.push(("TB_PICKED".into(), "yes".into()));
        window.terminal.set_shell(picked);
        window.run("echo old=$TB_PICKED.");
        window.shows("old=.");
        window.act(Action::NewTab);
        window.run("echo new=$TB_PICKED.");
        window.shows("new=yes.");
    }

    // Bug: closing a tab or the window kills a running program without a question (BR-term-07).
    #[test]
    fn closing_a_running_program_asks_first() {
        let mut window = Window::open();
        // The command prompt's marks tell that a built-in runs, from an Enter at a marked prompt.
        if cfg!(windows) {
            window.wait("empty prompt", |w| {
                w.terminal.view().is_some_and(View::at_empty_prompt)
            });
        }
        // It has no `sleep`; `pause` waits for a key.
        window.run(if cfg!(windows) { "pause" } else { "sleep 60" });
        window.wait("running program", |w| {
            w.terminal.tabs.active().is_some_and(Session::busy)
        });

        window.act(Action::CloseView);
        assert!(window.screen().contains("still running in this tab"));
        window.press(Key::Char('n'), Modifiers::empty(), Some("n"));
        let asked = window.terminal.request_close();
        assert!(window.screen().contains("close window"));
        assert!(asked.is_empty() && window.effects.is_empty(), "{asked:?}");

        window.press(Key::Char('y'), Modifiers::empty(), Some("y"));
        assert_eq!(window.effects, [Effect::CloseWindow]);
    }

    // Bug: without Git for Windows the command prompt opens and nothing says why `ls` is missing.
    #[test]
    fn a_fall_back_to_the_command_prompt_is_explained_until_a_key() {
        let line = "Linux commands need Git for Windows: https://git-scm.com/download/win";
        let mut window = Window::open();
        window.terminal.explain_command_prompt(false);
        assert!(!window.screen().contains(line), "{}", window.screen());

        window.terminal.explain_command_prompt(true);
        assert!(window.screen().contains(line), "{}", window.screen());
        window.press(Key::Char('d'), Modifiers::empty(), Some("d"));
        assert!(!window.screen().contains(line), "{}", window.screen());
    }
}
