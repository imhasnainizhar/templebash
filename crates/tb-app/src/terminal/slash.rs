//! The `/` menu (BH-term-09): what it lists, and how it follows what is typed at an empty prompt.
//!
//! Everything typed goes to the shell as usual, so a path arrives exactly as typed. The menu only
//! keeps a copy of the line. When a command is picked, that many characters are erased first.
//! Enter is the shell's too until a line is chosen, or two letters or more are typed that start a
//! command's name, and Tab until the arrows move the highlight, so that it completes a path as it
//! does anywhere else.

use std::path::Path;

use tb_core::action::Action;
use tb_core::builtin;
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::{ThemeId, ViewId};
use tb_core::input::{Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_panes::SplitDirection;
use tb_settings::PluginTool;
use tb_settings::context_menu::chord_label;
use tb_term::View;

use super::{Effect, Session, Terminal};
use crate::chrome::{self, MenuRow};
use crate::keys::{Command, Zoom};
use crate::settings_window;

/// `/name` is a folder of the system, so the user is typing a path.
const SYSTEM_FOLDERS: [&str; 17] = [
    "usr", "etc", "home", "bin", "var", "tmp", "opt", "dev", "proc", "sys", "lib", "root", "mnt",
    "srv", "boot", "run", "sbin",
];
/// The widest and the narrowest the box gets, the window allowing.
const WIDTH: std::ops::RangeInclusive<u16> = 40..=56;
/// The box's rows besides the commands: two borders and the line of keys.
const AROUND: u16 = 3;

/// The menu's copy of the prompt line. It lives while the line starts with the `/` that was typed
/// at an empty prompt.
pub(super) struct Slash {
    view: ViewId,
    typed: String,
    selected: usize,
    /// The arrows or the mouse moved to a line since the last typing.
    chosen: bool,
    /// Up or Down moved the highlight since the last typing: Tab fills in that line.
    arrowed: bool,
    /// The list of themes is open.
    themes: bool,
    /// What was selected when `/` was typed: typing drops the selection.
    copy: Option<String>,
    split_right: bool,
    split_down: bool,
    /// Codex is installed (BR-plug-02).
    codex: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    Run(Command),
    Themes,
    Theme(ThemeId),
    Setup,
}

struct Entry {
    /// Without the `/`.
    name: String,
    about: String,
    keys: Option<Action>,
    pick: Pick,
}

fn entry(name: &str, about: &str, keys: Option<Action>, pick: Pick) -> Entry {
    Entry {
        name: name.into(),
        about: about.into(),
        keys,
        pick,
    }
}

/// True once `query`, what follows the `/`, can only be a path or an argument of one.
fn is_path(query: &str) -> bool {
    let first = query.split_whitespace().next().unwrap_or_default();
    query.starts_with(char::is_whitespace) || first.contains('/') || SYSTEM_FOLDERS.contains(&first)
}

impl Slash {
    /// Enter runs the highlighted line of `entries`, instead of going to the shell with the text
    /// (BH-term-09).
    fn runs_on_enter(&self, entries: &[Entry]) -> bool {
        let query = self.typed.strip_prefix('/').unwrap_or_default();
        let letters = query.chars().filter(|c| c.is_alphabetic()).count();
        // Typing alone names a command only by the start of its name, not by letters inside it.
        let start = query.to_ascii_lowercase();
        let line = entries.get(self.selected.min(entries.len().saturating_sub(1)));
        let named = letters >= 2 && line.is_some_and(|e| e.name.starts_with(&start));
        // A bare `/` is a folder too, yet a line chosen from its list is meant.
        (self.themes || self.chosen || named)
            && (query.is_empty() || !Path::new(&self.typed).exists())
    }

    /// Tab writes the highlighted line, instead of going to the shell with the text.
    fn fills_on_tab(&self, entries: &[Entry]) -> bool {
        self.arrowed && self.runs_on_enter(entries)
    }

    /// What the menu shows now; nothing when it is not for this line.
    fn entries(&self, current: &ThemeId) -> Vec<Entry> {
        let themes = builtin::themes().iter().map(|theme| {
            let about = if theme.id == *current {
                format!("{}, in use", theme.name)
            } else {
                theme.name.clone()
            };
            let name = format!("theme {}", theme.id.as_str());
            entry(&name, &about, None, Pick::Theme(theme.id.clone()))
        });
        if self.themes {
            return themes.collect();
        }
        let query = self.typed.strip_prefix('/').unwrap_or_default();
        if is_path(query) {
            return Vec::new();
        }
        let query = query.to_ascii_lowercase();

        let run = |name, about, action, command| entry(name, about, action, Pick::Run(command));
        let mut all = vec![
            run("new", "New tab", Some(Action::NewTab), Command::NewTab),
            run(
                "window",
                "New window",
                Some(Action::NewWindow),
                Command::NewWindow,
            ),
        ];
        if self.split_right {
            all.push(run(
                "split right",
                "View on the right",
                Some(Action::SplitRight),
                Command::Split(SplitDirection::Right),
            ));
        }
        if self.split_down {
            all.push(run(
                "split down",
                "View below",
                Some(Action::SplitDown),
                Command::Split(SplitDirection::Down),
            ));
        }
        all.push(run(
            "close",
            "Close view or tab",
            Some(Action::CloseView),
            Command::CloseView,
        ));
        if self.copy.is_some() {
            all.push(run(
                "copy",
                "Copy the selection",
                Some(Action::Copy),
                Command::Copy,
            ));
        }
        all.push(run(
            "paste",
            "Paste the clipboard",
            Some(Action::Paste),
            Command::Paste,
        ));
        // One line for the themes until a theme is asked for.
        if "theme".starts_with(&query) {
            all.push(entry("theme", "Colour theme", None, Pick::Themes));
        } else {
            all.extend(themes);
        }
        for (name, about, zoom) in [
            ("zoom in", "Larger text", Zoom::In),
            ("zoom out", "Smaller text", Zoom::Out),
            ("zoom reset", "Default text size", Zoom::Reset),
        ] {
            all.push(run(name, about, None, Command::Zoom(zoom)));
        }
        all.push(run(
            "settings",
            "Open Settings",
            Some(Action::OpenSettings),
            Command::Settings,
        ));
        let plugins = |only| Pick::Run(Command::Plugins(only));
        all.push(entry(
            "plugins",
            "Manage plugins",
            Some(Action::OpenPlugins),
            plugins(None),
        ));
        all.push(entry(
            "plugins claude",
            "Claude only",
            None,
            plugins(Some(PluginTool::Claude)),
        ));
        if self.codex {
            all.push(entry(
                "plugins codex",
                "Codex only",
                None,
                plugins(Some(PluginTool::Codex)),
            ));
        } else if query == "plugins codex" {
            // Typed by hand: the screen says it is missing, rather than the shell.
            all.push(entry(
                "plugins codex",
                "Codex is not installed",
                None,
                plugins(Some(PluginTool::Codex)),
            ));
        }
        all.push(entry("setup", "Run setup again", None, Pick::Setup));

        all.retain(|e| e.name.contains(&query));
        // Names that start with what was typed come first.
        all.sort_by_key(|e| !e.name.starts_with(&query));
        all
    }
}

/// Where the box stands and which commands it has room for.
struct Placed {
    origin: CellPos,
    size: GridSize,
    first: usize,
}

impl Terminal {
    /// Starts following the line when `/` is typed at an empty prompt, before the shell gets it.
    pub(super) fn watch_for_slash(&mut self, event: &KeyEvent) {
        let Some(text) = event.text.as_deref().filter(|t| t.starts_with('/')) else {
            return;
        };
        // AltGr counts as Ctrl with Alt on Windows; either one alone makes a control character.
        let ctrl = event.mods.contains(Modifiers::CTRL);
        let alt = event.mods.contains(Modifiers::ALT);
        if ctrl != alt || event.mods.contains(Modifiers::SUPER) {
            return;
        }
        let view = self.view();
        if !view.is_some_and(View::at_empty_prompt) {
            return;
        }
        let copy = view.and_then(View::selection_text);
        let target = self.tabs.panes.focused();
        self.slash = Some(Slash {
            view: target,
            typed: text.into(),
            selected: 0,
            chosen: false,
            arrowed: false,
            themes: false,
            copy,
            split_right: self.can_split(SplitDirection::Right),
            split_down: self.can_split(SplitDirection::Down),
            codex: settings_window::plugins::codex_installed(),
        });
    }

    /// Opens the menu from somewhere else than the keyboard, by typing its `/`.
    pub(super) fn open_commands(&mut self) -> Vec<Effect> {
        if self.slash.is_some() || !self.view().is_some_and(View::at_empty_prompt) {
            return Vec::new();
        }
        self.key(&KeyEvent {
            key: Key::Char('/'),
            mods: Modifiers::empty(),
            text: Some("/".into()),
            repeat: false,
        })
    }

    /// A key while the line is followed. `None` when the shell must get it too.
    pub(super) fn slash_key(&mut self, event: &KeyEvent) -> Option<Vec<Effect>> {
        // A list that is not on screen takes no key.
        let shown = self.placed().is_some();
        let slash = self.slash.as_mut()?;
        let entries = slash.entries(&self.theme);
        let plain = event.mods.is_empty() || event.mods == Modifiers::SHIFT;
        self.dirty = true;
        match event.key {
            // Back in the main list, the line chosen among the themes means nothing.
            Key::Escape | Key::Left if plain && slash.themes => {
                slash.themes = false;
                slash.selected = 0;
                slash.chosen = false;
                slash.arrowed = false;
            }
            Key::Escape if plain && shown => self.slash = None,
            Key::Up | Key::Down if plain && shown => {
                let len = entries.len();
                let by = if event.key == Key::Up { len - 1 } else { 1 };
                // With nothing highlighted, Down starts at the first line and Up at the last.
                let from = if slash.runs_on_enter(&entries) {
                    slash.selected.min(len - 1)
                } else if event.key == Key::Up {
                    0
                } else {
                    len - 1
                };
                slash.selected = (from + by) % len;
                slash.chosen = true;
                slash.arrowed = true;
            }
            Key::Enter if plain && shown && slash.runs_on_enter(&entries) => {
                let selected = slash.selected.min(entries.len() - 1);
                return Some(if event.repeat {
                    Vec::new()
                } else {
                    self.pick(selected)
                });
            }
            // Only after the arrows: else Tab is the shell's, to complete a path.
            Key::Tab if event.mods.is_empty() && shown && slash.fills_on_tab(&entries) => {
                let selected = slash.selected.min(entries.len() - 1);
                self.fill(selected);
            }
            Key::Backspace if plain => {
                slash.themes = false;
                slash.selected = 0;
                slash.chosen = false;
                slash.arrowed = false;
                slash.typed.pop();
                if slash.typed.is_empty() {
                    self.slash = None;
                }
                return None;
            }
            _ => {
                // An Alt chord edits the line in the shell; it types nothing there.
                let chord = Modifiers::CTRL | Modifiers::ALT | Modifiers::SUPER;
                let typing = !event.mods.intersects(chord)
                    && !matches!(event.key, Key::Enter | Key::Tab | Key::Escape);
                match event.text.as_deref() {
                    Some(text) if typing && !text.chars().any(char::is_control) => {
                        slash.typed.push_str(text);
                        slash.themes = false;
                        slash.selected = 0;
                        slash.chosen = false;
                        slash.arrowed = false;
                    }
                    // Anything else may change the line in ways the copy cannot follow.
                    _ => self.slash = None,
                }
                return None;
            }
        }
        Some(Vec::new())
    }

    /// Writes the command in line `index` on the prompt line, to be run or added to.
    fn fill(&mut self, index: usize) {
        let Some(slash) = &mut self.slash else {
            return;
        };
        let Some(entry) = slash.entries(&self.theme).into_iter().nth(index) else {
            return;
        };
        let line = format!("/{}", entry.name);
        let same = slash.typed.chars().zip(line.chars());
        let kept = same.take_while(|(typed, new)| typed == new).count();
        let erased = slash.typed.chars().count() - kept;
        let view = slash.view;
        slash.typed.clone_from(&line);
        slash.themes = false;
        slash.selected = 0;
        slash.chosen = false;
        slash.arrowed = false;
        self.edit_line(view, erased, line.chars().skip(kept));
    }

    /// Erases the last `erased` characters of the line in `view`, then types `added`.
    fn edit_line(&mut self, view: ViewId, erased: usize, added: impl Iterator<Item = char>) {
        let session = self.tabs.sessions.get_mut(&view);
        let Some(view) = session.and_then(Session::view_mut) else {
            return;
        };
        let key = |key, text: Option<String>| KeyEvent {
            key,
            mods: Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        };
        let backspaces = std::iter::repeat_with(|| key(Key::Backspace, None)).take(erased);
        for event in backspaces.chain(added.map(|c| key(Key::Char(c), Some(c.to_string())))) {
            // Fails only for a shell that just exited.
            let _ = view.send_key(&event);
        }
    }

    /// Runs the command in line `index` of the menu.
    fn pick(&mut self, index: usize) -> Vec<Effect> {
        let Some(slash) = &mut self.slash else {
            return Vec::new();
        };
        let Some(entry) = slash.entries(&self.theme).into_iter().nth(index) else {
            return Vec::new();
        };
        if entry.pick == Pick::Themes {
            let current = builtin::themes().iter().position(|t| t.id == self.theme);
            slash.themes = true;
            slash.arrowed = false;
            slash.selected = current.unwrap_or(0);
            return Vec::new();
        }
        let Some(slash) = self.slash.take() else {
            return Vec::new();
        };
        self.edit_line(slash.view, slash.typed.chars().count(), std::iter::empty());
        match entry.pick {
            Pick::Run(Command::Copy) => slash.copy.map(Effect::Copy).into_iter().collect(),
            Pick::Run(command) => self.command(command),
            Pick::Theme(id) => vec![Effect::Theme(id)],
            Pick::Setup => vec![Effect::Setup],
            Pick::Themes => Vec::new(),
        }
    }

    fn placed(&self) -> Option<Placed> {
        let slash = self.slash.as_ref()?;
        let count = slash.entries(&self.theme).len();
        let layout = self.tabs.panes.layout();
        let pane = layout.panes.iter().find(|p| p.view == slash.view)?;
        let view = self.tabs.sessions.get(&slash.view)?.view()?;
        if count == 0 {
            return None;
        }
        let cols = pane
            .inner
            .size
            .cols
            .clamp(*WIDTH.start(), *WIDTH.end())
            .min(self.size.cols);
        // The typed line is never covered: the list shortens and scrolls.
        let cursor = view.snapshot().cursor.pos;
        let line = pane.inner.origin.row + self.top() + cursor.row;
        // A line that has wrapped starts higher up.
        let typed = u16::try_from(slash.typed.chars().count()).unwrap_or(u16::MAX);
        let wrapped = typed
            .saturating_sub(cursor.col)
            .div_ceil(pane.inner.size.cols.max(1));
        let first_line = line.saturating_sub(wrapped);
        let above = first_line.saturating_sub(self.top());
        let below = self.size.rows.saturating_sub(line + 2);
        let wanted = u16::try_from(count)
            .unwrap_or(u16::MAX)
            .saturating_add(AROUND);
        // Above it, else below it, else the side with more room.
        let (row, rows) = if wanted <= above {
            (first_line - wanted, wanted)
        } else if wanted <= below {
            (line + 1, wanted)
        } else if above >= below {
            (self.top(), above)
        } else {
            (line + 1, below)
        };
        let shown = rows.checked_sub(AROUND).filter(|&shown| shown > 0)?;
        let col = pane.inner.origin.col.min(self.size.cols - cols);
        let selected = slash.selected.min(count - 1);
        Some(Placed {
            origin: CellPos::new(col, row),
            size: GridSize::new(cols, rows),
            first: (selected + 1).saturating_sub(usize::from(shown)),
        })
    }

    /// The box and where it goes.
    pub(super) fn command_menu(&self) -> Option<(CellPos, GridSnapshot)> {
        let placed = self.placed()?;
        let slash = self.slash.as_ref()?;
        let entries = slash.entries(&self.theme);
        let shown = usize::from(placed.size.rows - AROUND);
        let rows: Vec<MenuRow> = entries
            .iter()
            .skip(placed.first)
            .take(shown)
            .map(|e| MenuRow {
                name: format!("/{}", e.name),
                about: e.about.clone(),
                keys: e.keys.map_or_else(String::new, |a| {
                    chord_label(&self.shortcuts, a).to_lowercase()
                }),
            })
            .collect();
        // Past the last row: none is highlighted.
        let selected = if slash.runs_on_enter(&entries) {
            slash.selected.min(entries.len() - 1) - placed.first
        } else {
            usize::MAX
        };
        let draw = if slash.fills_on_tab(&entries) {
            chrome::command_menu_filling
        } else {
            chrome::command_menu
        };
        Some((placed.origin, draw(placed.size.cols, &rows, selected)))
    }

    /// A mouse event while the menu is on screen. `None` when it is for what is under the menu.
    pub(super) fn command_menu_mouse(&mut self, event: &MouseEvent) -> Option<Vec<Effect>> {
        let placed = self.placed()?;
        let col = event.pos.col.checked_sub(placed.origin.col);
        let row = event.pos.row.checked_sub(placed.origin.row);
        let inside =
            col.is_some_and(|c| c < placed.size.cols) && row.is_some_and(|r| r < placed.size.rows);
        let pressed = match event.kind {
            MouseKind::Press(button) => Some(button),
            _ => None,
        };
        if !inside {
            return match pressed {
                Some(button) => {
                    self.slash = None;
                    self.dirty = true;
                    // A right click goes on to open the other menu.
                    (button != MouseButton::Right).then(|| {
                        self.swallow = true;
                        Vec::new()
                    })
                }
                None => None,
            };
        }
        let line = row
            .and_then(|r| r.checked_sub(1))
            .filter(|&r| r < placed.size.rows - AROUND)
            .map(|r| placed.first + usize::from(r));
        if let Some(index) = line
            && let Some(slash) = &mut self.slash
        {
            self.dirty |= slash.selected != index || !slash.chosen;
            slash.selected = index;
            slash.chosen = true;
            if pressed == Some(MouseButton::Left) {
                self.swallow = true;
                return Some(self.pick(index));
            }
        }
        if pressed.is_some() {
            self.swallow = true;
        }
        Some(Vec::new())
    }
}
