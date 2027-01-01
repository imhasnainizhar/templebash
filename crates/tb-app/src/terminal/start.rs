//! The start screen (BR-start-01): ordinary output in the first view of a new window, so that it
//! scrolls away and can be selected. Splits and new tabs never call this.

#[cfg(unix)]
mod command;
#[cfg(test)]
mod large_tests;
#[cfg(all(test, target_os = "linux"))]
mod line_tests;
mod motion;
#[cfg(test)]
mod narrow_tests;
mod readings;
mod refresh;
#[cfg(all(test, target_os = "linux"))]
mod refresh_tests;
#[cfg(test)]
mod sized_tests;
mod system;

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use tb_core::art::TextArt;
use tb_core::color::{ColorRole, Rgb};
use tb_core::geom::{CELL_ADVANCE, GridSize};
use tb_core::id::ArtId;
use tb_core::layout;
use tb_core::settings::Settings;
use tb_core::start::{self, Canvas, Cell, CommandValues, Screen, WIDE_REST, char_width};
use tb_core::template::{Field, Fill, Piece, PieceKind, SizeClass, Template};
use tb_core::theme::ThemeColors;
use tb_term::Space;

pub(super) use motion::Motion;
use motion::{Shared, lock};
pub(super) use refresh::Refresh;

use super::{Session, Terminal};

/// What the settings compose a start screen from. Of the theme, the picture and the name: its
/// colours have rules of their own, in [`Terminal::retheme_start_screen`].
#[derive(PartialEq)]
pub(super) struct Look {
    template: Template,
    own_art: Vec<TextArt>,
    font_size: u16,
    narrowest_box: u16,
    theme_art: Option<ArtId>,
    theme_name: Option<String>,
}

impl Look {
    /// `None` when the settings show no start screen.
    fn of(settings: &Settings) -> Option<Self> {
        let template = settings.find_template(&settings.template);
        let template = template.filter(|_| settings.start_screen)?;
        let theme = settings.find_theme(&settings.theme);
        Some(Self {
            template: template.clone(),
            own_art: settings.own_art.clone(),
            font_size: settings.font_size,
            narrowest_box: settings.narrowest_box,
            theme_art: theme.map(|t| t.art.clone()),
            theme_name: theme.map(|t| t.name.clone()),
        })
    }
}

impl Terminal {
    /// Prints the start screen in the view in front. Call it right after [`Terminal::new`]: the
    /// shell's output has not been read yet, so it lands below. On Windows that order also matters
    /// to ConPTY, which asks where the cursor is and draws from there.
    ///
    /// A new size of the view lays it out again until it has scrolled out of view (BH-start-15).
    pub fn show_start_screen(&mut self, settings: &Settings) {
        // Right after `new`, this is what the view in front runs.
        self.start_program.clone_from(&self.spawner.command.program);
        self.start_refresh
            .prepare(settings, &self.start_motion.shared);
        let Some(view) = self.tabs.active_mut().and_then(Session::view_mut) else {
            return;
        };
        let size = view.snapshot().size();
        let program = &self.start_program;
        view.open_with(composer_within(
            settings,
            size,
            program,
            &mut self.start_values,
            &self.start_motion.shared,
        ));
        self.drawn_from(settings);
    }

    /// Shows what a change of the settings does to the start screen that is open.
    pub fn follow_start_screen(&mut self, settings: &Settings) {
        self.retheme_start_screen(settings);
        let look = Look::of(settings);
        // Turned off, the one that is open stays as it is, and nothing is read for it.
        if look.is_none() {
            self.start_refresh.stop();
        } else if look == self.start_look {
            self.start_refresh.follow(settings);
        }
        if look.is_none() || self.start_look.is_none() || look == self.start_look {
            return;
        }
        self.start_refresh
            .prepare(settings, &self.start_motion.shared);
        // Only the view that opened with a start screen takes another.
        for view in self
            .tabs
            .sessions
            .values_mut()
            .filter_map(Session::view_mut)
        {
            let size = view.snapshot().size();
            view.reopen_with(composer_within(
                settings,
                size,
                &self.start_program,
                &mut self.start_values,
                &self.start_motion.shared,
            ));
        }
        self.drawn_from(settings);
    }

    /// Gives the start screen the colours of a theme chosen or edited before any command ran. What
    /// is above a command keeps its colours: accent and faint text are fixed ones.
    pub fn retheme_start_screen(&mut self, settings: &Settings) {
        let theme = settings.find_theme(&settings.theme);
        let (Some(theme), Some(old)) = (theme, &self.start_theme) else {
            return;
        };
        if theme == old {
            return;
        }
        let changed = [
            (old.colors.accent, theme.colors.accent),
            (old.colors.faint, theme.colors.faint),
        ];
        // On Windows the rows must not move: only the colours change where they stand. A view
        // that has run a command keeps what it shows, and has them when its start screen comes
        // back. Nor may the one that is open go away because start screens are turned off.
        let shown = Look::of(settings).is_some();
        for view in self
            .tabs
            .sessions
            .values_mut()
            .filter_map(Session::view_mut)
        {
            if cfg!(windows) || !shown || !view.has_opening() {
                view.recolor_opening(&changed);
            }
        }
        if shown && !cfg!(windows) {
            self.redraw_start_screen(settings);
        }
        self.start_theme = Some(theme.clone());
        self.dirty = true;
    }

    /// Lays out the start screen that the settings name now, in the view that has it and has run
    /// nothing yet: after setup.
    pub fn redraw_start_screen(&mut self, settings: &Settings) {
        let mut views = self
            .tabs
            .sessions
            .values_mut()
            .filter_map(Session::view_mut);
        if let Some(view) = views.find(|v| v.has_opening()) {
            let size = view.snapshot().size();
            let program = &self.start_program;
            self.start_refresh
                .prepare(settings, &self.start_motion.shared);
            view.reopen_with(composer_within(
                settings,
                size,
                program,
                &mut self.start_values,
                &self.start_motion.shared,
            ));
            self.drawn_from(settings);
        }
    }

    /// Notes what the start screen on show was composed from.
    fn drawn_from(&mut self, settings: &Settings) {
        self.start_motion.follow(settings);
        self.start_theme = settings.find_theme(&settings.theme).cloned();
        self.start_look = Look::of(settings);
        self.dirty = true;
    }
}

impl Terminal {
    /// The cells of the view that shows the start screen: the one in front if it does, else
    /// another that does, else the one in front.
    pub fn start_view_size(&self) -> Option<GridSize> {
        let shows = |view: &&tb_term::View| view.has_opening();
        let mut views = self.tabs.sessions.values().filter_map(Session::view);
        let front = self.view();
        let view = front.filter(shows).or_else(|| views.find(shows)).or(front);
        view.map(|view| view.snapshot().size())
    }
}

/// [`composer_within`] for the whole of a view.
#[cfg(test)]
fn composer(
    settings: &Settings,
    size: GridSize,
    program: &std::path::Path,
    known: &mut HashMap<Field, String>,
) -> impl FnMut(GridSize) -> Vec<u8> + Send + use<> {
    let mut compose = composer_within(settings, size, program, known, &Arc::default());
    move |size| compose(size.into())
}

/// What the view opens with in a given space: nothing when the start screen is off. What the system
/// said, or did not, is kept in `known`, so that another theme does not ask it again. Moving art
/// and values that change show what `shared` says whenever it is composed.
fn composer_within(
    settings: &Settings,
    size: GridSize,
    program: &std::path::Path,
    known: &mut HashMap<Field, String>,
    shared: &Arc<Shared>,
) -> impl FnMut(Space) -> Vec<u8> + Send + use<> {
    let shared = Arc::clone(shared);
    let template = settings.find_template(&settings.template);
    let theme = settings.find_theme(&settings.theme);
    let found = template.zip(theme).filter(|_| settings.start_screen);
    let mut shown = found.map(|(template, theme)| {
        // Read once: asking the system again could keep a resize waiting.
        let values = values(template, &theme.name, size, program, known);
        (template.clone(), theme.clone(), values)
    });
    let own_art = settings.own_art.clone();
    let cell_width = f32::from(settings.font_size) * CELL_ADVANCE;
    let narrowest = settings.narrowest_box;
    // The values of the last layout, which a redraw where it stands keeps the rows of.
    let mut laid = HashMap::new();
    let mut laid_commands = CommandValues::new();
    move |Space { size, rows }| {
        let Some((template, theme, values)) = &mut shown else {
            return Vec::new();
        };
        values.insert(Field::TerminalSize, size_text(size));
        let time_ms = shared.time.load(Ordering::Relaxed);
        let mut now = values.clone();
        let live = lock(&shared.live);
        now.extend(live.iter().map(|(field, value)| (*field, value.clone())));
        drop(live);
        let mut commands = lock(&shared.commands).clone();
        if shared.in_place.load(Ordering::Relaxed) {
            // An empty value clears its place; none at all would keep what stands there.
            for value in commands.values_mut() {
                value.get_or_insert_default();
            }
        } else {
            laid.clone_from(&now);
            laid_commands.clone_from(&commands);
        }
        let screen = Screen {
            template,
            columns: size.cols,
            // It leaves room for the blank line and the prompt under it.
            rows: rows.saturating_add(1),
            cell_width,
            theme_art: &theme.art,
            own_art: &own_art,
            values: &now,
            time_ms,
        };
        let (canvas, _) = in_view(&screen, &laid, &laid_commands, &commands, narrowest);
        ansi(&canvas, &theme.colors).into_bytes()
    }
}

/// The start screen of `screen` as a view of its rows shows it, and how many of its pieces that
/// leaves out. `laid` and `laid_commands` are the values that keep their rows. A large size of its
/// own that would leave a piece out gives way to the wide size, where that leaves out fewer
/// (BH-start-55).
fn in_view(
    screen: &Screen<'_>,
    laid: &HashMap<Field, String>,
    laid_commands: &CommandValues,
    commands: &CommandValues,
    narrowest: u16,
) -> (Canvas, usize) {
    let shown = trimmed(screen, laid, laid_commands, commands, narrowest);
    let own_large = screen.template.drawn(screen.columns) == SizeClass::Large;
    if shown.1 == 0 || !own_large {
        return shown;
    }
    let wide = Template {
        large: None,
        ..screen.template.clone()
    };
    let screen = Screen {
        template: &wide,
        ..*screen
    };
    let other = trimmed(&screen, laid, laid_commands, commands, narrowest);
    if other.1 < shown.1 { other } else { shown }
}

/// The template of `screen` as it fits. Where it would not fit above the prompt, it goes without
/// its art, and then without its lowest boxes (BR-start-09).
fn trimmed(
    screen: &Screen<'_>,
    laid: &HashMap<Field, String>,
    laid_commands: &CommandValues,
    commands: &CommandValues,
    narrowest: u16,
) -> (Canvas, usize) {
    let compose = |template: &Template| {
        let screen = Screen {
            template,
            ..*screen
        };
        start::compose_counted(&screen, laid, laid_commands, commands, narrowest)
    };
    let (mut canvas, mut shown) = compose(screen.template);
    // With the blank line under it, it would scroll away at the top.
    let too_tall = |canvas: &Canvas| canvas.rows().len() + 2 > usize::from(screen.rows);
    if too_tall(&canvas) {
        let mut bare = without_art(screen.template);
        (canvas, shown) = compose(&bare);
        let stacked = layout::area(&bare, screen.columns, screen.cell_width).stacked;
        while too_tall(&canvas) && drop_lowest(&mut bare, stacked) {
            (canvas, shown) = compose(&bare);
        }
    }
    let arranged = screen.template.at(screen.template.drawn(screen.columns));
    let pieces = arranged.pieces.iter().filter(|p| p.visible).count();
    (canvas, pieces.saturating_sub(shown))
}

/// [`in_view`] of a screen that is composed anew: what "As in this window" of Settings shows.
pub fn as_in_view(screen: &Screen<'_>, commands: &CommandValues, narrowest: u16) -> Canvas {
    in_view(screen, screen.values, commands, commands, narrowest).0
}

/// The pieces of the wide size and of each own size, with the columns their positions count in.
fn sizes(template: &mut Template) -> impl Iterator<Item = (&mut Vec<Piece>, u16)> {
    let wide = (&mut template.pieces, SizeClass::Wide.design_columns());
    let large = template.large.as_mut().map(|a| (a, SizeClass::Large));
    let medium = template.medium.as_mut().map(|a| (a, SizeClass::Medium));
    let small = template.small.as_mut().map(|a| (a, SizeClass::Small));
    let own = large.into_iter().chain(medium).chain(small);
    let own = own.map(|(a, size)| (&mut a.pieces, size.design_columns()));
    std::iter::once(wide).chain(own)
}

/// `template` without its art, the boxes moved up into its place and across the whole width: for a
/// view too low for both (BR-start-09).
fn without_art(template: &Template) -> Template {
    let mut bare = template.clone();
    let art = |p: &Piece| p.visible && matches!(p.kind, PieceKind::Art { .. });
    for (pieces, design_columns) in sizes(&mut bare) {
        let had_art = pieces.iter().any(art);
        pieces.retain(|p| p.visible && !matches!(p.kind, PieceKind::Art { .. }));
        let top = pieces.iter().map(|p| p.y).min().unwrap_or(0);
        for piece in pieces {
            piece.y -= top;
            // As `layout::place` does when it is the one that leaves the art out.
            if had_art {
                (piece.x, piece.width) = (0, design_columns);
            }
        }
    }
    bare
}

/// Takes the lowest box out of every size of a template [`without_art`]: for a view too low for all
/// of them. `stacked` is that of the size the view takes: stacked boxes follow the template's order,
/// the others their row. `false` when none is left.
fn drop_lowest(template: &mut Template, stacked: bool) -> bool {
    let mut dropped = false;
    for (pieces, _) in sizes(template) {
        let each = pieces.iter().enumerate();
        let lowest = each.max_by_key(|(at, p)| if stacked { (0, *at) } else { (p.y, *at) });
        if let Some(at) = lowest.map(|(at, _)| at) {
            pieces.remove(at);
            dropped = true;
        }
    }
    dropped
}

/// What the fields of `template` say. A value that the system does not give in time is left out.
fn values(
    template: &Template,
    theme: &str,
    size: GridSize,
    shell: &std::path::Path,
    known: &mut HashMap<Field, String>,
) -> HashMap<Field, String> {
    // Of every size: a new width may take another one, and the values are read only once.
    let mut values = recall(refresh::fields(template), known, |unasked| {
        system::read(unasked.into_iter(), shell)
    });
    values.insert(Field::App, env!("CARGO_PKG_VERSION").into());
    values.insert(Field::ThemeName, theme.into());
    values.insert(Field::TerminalSize, size_text(size));
    values
}

/// What is `known` of `fields`, after `read` has been asked for the others. A field that gave
/// nothing is remembered as empty, so that it is not asked for again.
pub(super) fn recall(
    fields: impl IntoIterator<Item = Field>,
    known: &mut HashMap<Field, String>,
    read: impl FnOnce(Vec<Field>) -> HashMap<Field, String>,
) -> HashMap<Field, String> {
    let fields = fields.into_iter();
    let unasked: Vec<Field> = fields.filter(|f| !known.contains_key(f)).collect();
    let asked = unasked.clone();
    let found = read(unasked);
    known.extend(asked.into_iter().map(|field| (field, String::new())));
    known.extend(found);
    let mut values = known.clone();
    values.retain(|_, value| !value.is_empty());
    values
}

fn size_text(size: GridSize) -> String {
    format!("{}×{}", size.cols, size.rows)
}

/// The index from `among` whose colour in the theme is closest to `color`.
fn nearest(colors: &ThemeColors, color: Rgb, among: &[u8]) -> u8 {
    let distance = |i: &u8| {
        let other = colors.ansi[usize::from(*i)];
        let square = |a: u8, b: u8| u32::from(a.abs_diff(b)).pow(2);
        square(color.r, other.r) + square(color.g, other.g) + square(color.b, other.b)
    };
    among.iter().copied().min_by_key(distance).unwrap_or(0)
}

/// Accent and faint are the theme's exact colours. The rest is the default colour or one of the
/// palette's, which another theme recolours.
fn style(cell: Cell, colors: &ThemeColors) -> String {
    let mut style = String::from("\x1b[0");
    if cell.bold {
        style.push_str(";1");
    }
    let mut exact = |color: Rgb| {
        let _ = write!(style, ";38;2;{};{};{}", color.r, color.g, color.b);
    };
    match cell.role {
        ColorRole::Text => {}
        ColorRole::Accent => exact(colors.accent),
        ColorRole::Faint => exact(colors.faint),
        ColorRole::Dim => style.push_str(";90"),
        ColorRole::Red => style.push_str(";31"),
        ColorRole::Green => style.push_str(";32"),
        ColorRole::Yellow => style.push_str(";33"),
        ColorRole::Blue => style.push_str(";34"),
        ColorRole::Magenta => style.push_str(";35"),
        ColorRole::Cyan => style.push_str(";36"),
    }
    let fill = match cell.fill {
        Fill::None => None,
        Fill::Soft => Some(colors.surface),
        Fill::Solid => Some(colors.surface_high),
    };
    if let Some(fill) = fill {
        let code = match nearest(colors, fill, &[0, 7, 8]) {
            8 => 100,
            index => 40 + index,
        };
        let _ = write!(style, ";{code}");
    }
    style.push('m');
    style
}

/// The canvas as terminal output, with a blank line before the prompt. Each stretch of text names
/// its column, so that a character the grid draws narrower than planned shifts nothing.
fn ansi(canvas: &Canvas, colors: &ThemeColors) -> String {
    let mut out = String::new();
    for row in canvas.rows() {
        let mut current = None;
        for (col, &cell) in row.iter().enumerate() {
            if cell.ch == WIDE_REST {
                current = None;
                continue;
            }
            if cell.ch == ' ' && cell.fill == Fill::None {
                current = None;
                continue;
            }
            let next = style(cell, colors);
            if current.is_none() {
                let _ = write!(out, "\x1b[{}G", col + 1);
            }
            if current.as_ref() != Some(&next) {
                out.push_str(&next);
            }
            out.push(cell.ch);
            current = (char_width(cell.ch) == 1).then_some(next);
        }
        out.push_str("\x1b[0m\r\n");
    }
    if !canvas.rows().is_empty() {
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    #[cfg(target_os = "linux")]
    use tb_core::action::Direction;
    use tb_core::action::{Action, default_shortcuts};
    use tb_core::builtin;
    use tb_core::grid::CellColor;
    use tb_core::id::{ArtId, TemplateId, ViewId};
    use tb_core::input::{Key, KeyEvent, Modifiers};
    use tb_term::ShellCommand;

    use super::*;
    use crate::terminal::Spawner;

    fn open(cols: u16) -> (Terminal, Receiver<ViewId>) {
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
        let size = GridSize::new(cols, 40);
        (Terminal::new(spawner, size, default_shortcuts()), woken)
    }

    /// The rows of the focused view.
    fn rows(terminal: &Terminal) -> Vec<String> {
        let grid = &terminal.panes(true)[0].grid;
        grid.cells()
            .chunks(usize::from(grid.size().cols))
            .map(|row| row.iter().map(|c| c.ch).collect())
            .collect()
    }

    fn type_line(terminal: &mut Terminal, line: &str) {
        let keys = line.chars().map(|c| (Key::Char(c), Some(c.to_string())));
        for (key, text) in keys.chain([(Key::Enter, None)]) {
            terminal.key(&KeyEvent {
                key,
                mods: Modifiers::empty(),
                text: text.map(Into::into),
                repeat: false,
            });
        }
    }

    fn press(terminal: &mut Terminal, action: Action) {
        let shortcuts = default_shortcuts();
        let chord = shortcuts.iter().find(|s| s.action == action).unwrap().chord;
        terminal.key(&KeyEvent {
            key: chord.key,
            mods: chord.mods,
            text: None,
            repeat: false,
        });
    }

    // The size is on the start screen only; its sign tells the screen from the shell's own words.
    fn shown(terminal: &Terminal) -> bool {
        rows(terminal).iter().any(|row| row.contains('×'))
    }

    // Bugs: the shell's first repaint (ConPTY) wipes the start screen; splits and new tabs repeat
    // it; it keeps its colours when the theme changes.
    #[test]
    fn the_first_view_keeps_it_and_splits_and_tabs_do_not_get_it() {
        let (mut terminal, woken) = open(112);
        terminal.show_start_screen(&Settings::default());

        type_line(&mut terminal, "echo ready");
        let started = Instant::now();
        while !rows(&terminal).iter().any(|row| row.trim_end() == "ready") {
            let seen = rows(&terminal).join("\n");
            assert!(started.elapsed() < Duration::from_secs(20), "{seen}");
            if let Ok(id) = woken.recv_timeout(Duration::from_millis(20)) {
                terminal.poll(id);
            }
        }
        assert!(shown(&terminal), "{}", rows(&terminal).join("\n"));
        let grid = &terminal.panes(true)[0].grid;
        let colors = &builtin::themes()[1].colors;
        let fixed = grid.cells().iter().find(|c| match c.fg {
            CellColor::Rgb(rgb) => rgb != colors.accent && rgb != colors.faint,
            CellColor::Indexed(i) => i > 15,
            _ => false,
        });
        assert_eq!(fixed, None);

        press(&mut terminal, Action::SplitRight);
        assert!(!shown(&terminal), "{}", rows(&terminal).join("\n"));
        press(&mut terminal, Action::NewTab);
        assert!(!shown(&terminal), "{}", rows(&terminal).join("\n"));
    }

    // Bugs: a split re-wraps the printed start screen into scrambled lines, or a new size does once
    // a command has run (BH-start-15); bash redraws a half typed line that now wraps one row down
    // and leaves a copy of it above.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_split_lays_it_out_again_before_and_after_a_command() {
        let (sender, woken) = mpsc::channel();
        let spawner = Spawner {
            command: ShellCommand {
                program: "/bin/bash".into(),
                args: Vec::new(),
                // No startup files of the user's.
                env: vec![("HOME".into(), "/nonexistent".into())],
                // Without it the shell starts in `HOME`.
                cwd: Some("/".into()),
            },
            ids: Arc::new(AtomicU64::new(1)),
            wake: Arc::new(move |id| {
                let _ = sender.send(id);
            }),
            home: None,
        };
        let mut terminal = Terminal::new(spawner, GridSize::new(112, 40), default_shortcuts());
        let wait = |terminal: &mut Terminal, what: &str, done: &dyn Fn(&str) -> bool| {
            let started = Instant::now();
            loop {
                let seen = rows(terminal).join("\n");
                if done(&seen) {
                    return seen;
                }
                let late = started.elapsed() > Duration::from_secs(10);
                assert!(!late, "no {what}:\n{seen}");
                if let Ok(id) = woken.recv_timeout(Duration::from_millis(20)) {
                    terminal.poll(id);
                }
            }
        };
        terminal.show_start_screen(&Settings::default());
        wait(&mut terminal, "prompt", &|seen| {
            seen.lines().any(|row| row.trim_end().ends_with(['$', '#']))
        });
        let line = format!("echo half{}", " and more".repeat(6));
        for c in line.chars() {
            let text = Some(c.to_string().into());
            terminal.key(&KeyEvent {
                key: Key::Char(c),
                mods: Modifiers::empty(),
                text,
                repeat: false,
            });
        }
        wait(&mut terminal, "echo", &|seen| seen.contains(&line));

        press(&mut terminal, Action::SplitRight);
        press(&mut terminal, Action::Focus(Direction::Left));
        let size = terminal.panes(true)[0].grid.size();
        let new_size = format!("{}×{}", size.cols, size.rows);
        let seen = wait(&mut terminal, "new layout", &|seen| {
            seen.contains(&new_size)
        });
        assert_eq!(seen.matches('×').count(), 1, "{seen}");
        assert_eq!(seen.matches("echo half").count(), 1, "{seen}");

        // The half typed line still runs, and its output stays below the start screen.
        type_line(&mut terminal, "");
        let ran = |seen: &str| seen.lines().any(|row| row.starts_with("half and"));
        wait(&mut terminal, "output", &ran);
        terminal.resize(GridSize::new(150, 40));
        let size = terminal.panes(true)[0].grid.size();
        let new_size = format!("{}×{}", size.cols, size.rows);
        let seen = wait(&mut terminal, "layout after a command", &|seen| {
            seen.contains(&new_size) && ran(seen)
        });
        assert_eq!(seen.matches('×').count(), 1, "{seen}");
    }

    // Bug: the setting that turns it off is ignored.
    #[test]
    fn it_can_be_turned_off() {
        let (mut terminal, _woken) = open(112);
        terminal.show_start_screen(&Settings {
            start_screen: false,
            ..Settings::default()
        });
        assert_eq!(rows(&terminal).concat().trim(), "");
    }

    // Bugs: a host name with escape sequences clears the screen; wide characters push the right
    // border of its box out of line.
    #[test]
    fn a_hostile_and_wide_host_name_cannot_break_a_box() {
        let (mut terminal, _woken) = open(80);
        let host = "\x1b[2J東京東京\u{202e}\r\nbox".to_owned();
        let values = HashMap::from([(Field::Host, host)]);
        let template = Settings::default();
        let template = template
            .find_template(&TemplateId::new("sym-boxes"))
            .unwrap();
        let theme = &builtin::themes()[1];
        let canvas = start::compose(&Screen {
            template,
            columns: 80,
            rows: 40,
            cell_width: 8.4,
            theme_art: &ArtId::new("midnight-moon"),
            own_art: &[],
            values: &values,
            time_ms: 0,
        });
        let view = terminal.tabs.active_mut().and_then(Session::view_mut);
        view.unwrap()
            .feed_output(ansi(&canvas, &theme.colors).as_bytes());

        let rows = rows(&terminal);
        let seen = rows.join("\n");
        let title = rows.iter().position(|r| r.contains("Hardware"));
        let title = title.unwrap_or_else(|| panic!("no box:\n{seen}"));
        let edge = |row: &str| row.chars().collect::<Vec<_>>();
        let right = edge(&rows[title]).iter().rposition(|&c| c == '┐').unwrap();
        // Title, the host line, the bottom edge.
        assert_eq!(edge(&rows[title + 1])[right], '│', "{seen}");
        assert_eq!(edge(&rows[title + 2])[right], '┘', "{seen}");
        assert!(rows[title + 1].contains('東'), "{seen}");
    }

    // Bug: boxes taller than the view scroll it at open and leave the first one cut in half.
    #[test]
    fn boxes_too_tall_for_the_view_are_left_out_whole_from_the_bottom() {
        let settings = Settings {
            template: TemplateId::new("sym-boxes"),
            ..Settings::default()
        };
        // Said in advance, so that the machine does not decide how tall the boxes are.
        let mut known: HashMap<Field, String> = [
            Field::Host,
            Field::Cpu,
            Field::Gpu,
            Field::Memory,
            Field::Disk,
            Field::Os,
            Field::Kernel,
            Field::Shell,
            Field::Uptime,
            Field::Load,
            Field::Processes,
        ]
        .map(|field| (field, "x".to_owned()))
        .into();
        let mut at = |rows| {
            let size = GridSize::new(60, rows);
            let program = PathBuf::from("/bin/sh");
            let out = composer(&settings, size, &program, &mut known)(size);
            String::from_utf8(out).unwrap()
        };

        let low = at(18);
        // The blank line after the boxes is counted; the prompt takes one more row.
        assert!(low.matches("\r\n").count() < 18, "{low}");
        assert!(
            low.contains("Software") && !low.contains("Session"),
            "{low}"
        );
        assert_eq!(low.matches('┌').count(), low.matches('└').count(), "{low}");
        assert_eq!(at(6), "");
    }

    // Bug: with the art left out of a low view, the boxes keep to its right and the left side is
    // empty.
    #[test]
    fn boxes_without_their_art_start_at_the_left() {
        let settings = Settings {
            template: TemplateId::new("sym-boxes"),
            ..Settings::default()
        };
        let size = GridSize::new(60, 18);
        let out = composer(&settings, size, Path::new("/bin/sh"), &mut HashMap::new())(size);
        let out = String::from_utf8(out).unwrap();
        assert!(out.starts_with("\x1b[1G"), "{out:?}");
    }

    // Bug: what setup chose shows only in the next window.
    #[cfg(unix)]
    #[test]
    fn a_start_screen_chosen_in_setup_is_drawn_in_the_first_view() {
        let (mut terminal, _woken) = open(112);
        let mut settings = Settings {
            start_screen: false,
            ..Settings::default()
        };
        terminal.show_start_screen(&settings);
        assert!(!shown(&terminal), "{}", rows(&terminal).join("\n"));

        settings.start_screen = true;
        terminal.redraw_start_screen(&settings);
        assert!(shown(&terminal), "{}", rows(&terminal).join("\n"));
    }
}
