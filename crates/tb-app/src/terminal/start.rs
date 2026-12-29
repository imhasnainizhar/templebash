//! The start screen (BR-start-01): ordinary output in the first view of a new window, so that it
//! scrolls away and can be selected. Splits and new tabs never call this.

mod system;

use std::collections::HashMap;
use std::fmt::Write;

use tb_core::color::{ColorRole, Rgb};
use tb_core::geom::{CELL_ADVANCE, GridSize};
use tb_core::layout;
use tb_core::settings::Settings;
use tb_core::start::{self, Canvas, Cell, Screen, WIDE_REST, char_width};
use tb_core::template::{DESIGN_COLUMNS, Field, Fill, LineValue, Piece, PieceKind, Template};
use tb_core::theme::ThemeColors;

use super::{Session, Terminal};

impl Terminal {
    /// Prints the start screen in the view in front. Call it right after [`Terminal::new`]: the
    /// shell's output has not been read yet, so it lands below. On Windows that order also matters
    /// to ConPTY, which asks where the cursor is and draws from there.
    ///
    /// Until a command runs, a new size of the view lays it out again (BH-start-13).
    pub fn show_start_screen(&mut self, settings: &Settings) {
        let program = self.spawner.command.program.clone();
        let Some(view) = self.tabs.active_mut().and_then(Session::view_mut) else {
            return;
        };
        let size = view.snapshot().size();
        view.open_with(composer(settings, size, &program, &mut self.start_values));
        self.start_theme = settings.find_theme(&settings.theme).cloned();
        self.dirty = true;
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
        // On Windows the rows must not move: only the colours change where they stand.
        if cfg!(windows) {
            let changed = [
                (old.colors.accent, theme.colors.accent),
                (old.colors.faint, theme.colors.faint),
            ];
            for session in self.tabs.sessions.values_mut() {
                if let Some(view) = session.view_mut() {
                    view.recolor_opening(&changed);
                }
            }
            self.start_theme = Some(theme.clone());
            self.dirty = true;
        } else {
            self.redraw_start_screen(settings);
        }
    }

    /// Lays out the start screen that the settings name now, in the view that has it and has run
    /// nothing yet: after setup.
    pub fn redraw_start_screen(&mut self, settings: &Settings) {
        let program = self.spawner.command.program.clone();
        let mut views = self
            .tabs
            .sessions
            .values_mut()
            .filter_map(Session::view_mut);
        if let Some(view) = views.find(|v| v.has_opening()) {
            let size = view.snapshot().size();
            view.reopen_with(composer(settings, size, &program, &mut self.start_values));
            self.start_theme = settings.find_theme(&settings.theme).cloned();
            self.dirty = true;
        }
    }
}

/// What the view opens with at a given size: nothing when the start screen is off. What the system
/// said, or did not, is kept in `known`, so that another theme does not ask it again.
fn composer(
    settings: &Settings,
    size: GridSize,
    program: &std::path::Path,
    known: &mut HashMap<Field, String>,
) -> impl FnMut(GridSize) -> Vec<u8> + Send + use<> {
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
    move |size| {
        let Some((template, theme, values)) = &mut shown else {
            return Vec::new();
        };
        values.insert(Field::TerminalSize, size_text(size));
        let compose = |template: &Template| {
            start::compose(&Screen {
                template,
                columns: size.cols,
                rows: size.rows,
                cell_width,
                theme_art: &theme.art,
                own_art: &own_art,
                values,
            })
        };
        let mut canvas = compose(template);
        // With the blank line and the prompt under it, it would scroll away at the top.
        let too_tall = |canvas: &Canvas| canvas.rows().len() + 2 > usize::from(size.rows);
        if too_tall(&canvas) {
            let mut bare = without_art(template);
            canvas = compose(&bare);
            let stacked = layout::area(&bare.layout, size.cols, cell_width).stacked;
            while too_tall(&canvas) && drop_lowest(&mut bare, stacked) {
                canvas = compose(&bare);
            }
        }
        ansi(&canvas, &theme.colors).into_bytes()
    }
}

/// `template` without its art, the boxes moved up into its place and across the whole width: for a
/// view too low for both (BR-start-09).
fn without_art(template: &Template) -> Template {
    let mut bare = template.clone();
    let art = |p: &Piece| p.visible && matches!(p.kind, PieceKind::Art { .. });
    let had_art = bare.pieces.iter().any(art);
    bare.pieces
        .retain(|p| p.visible && !matches!(p.kind, PieceKind::Art { .. }));
    let top = bare.pieces.iter().map(|p| p.y).min().unwrap_or(0);
    for piece in &mut bare.pieces {
        piece.y -= top;
        // As `layout::place` does when it is the one that leaves the art out.
        if had_art {
            (piece.x, piece.width) = (0, DESIGN_COLUMNS);
        }
    }
    bare
}

/// Takes the lowest box out of a template [`without_art`]: for a view too low for all of them.
/// Stacked boxes follow the template's order, the others their row. `false` when none is left.
fn drop_lowest(template: &mut Template, stacked: bool) -> bool {
    let pieces = template.pieces.iter().enumerate();
    let lowest = pieces.max_by_key(|(at, p)| if stacked { (0, *at) } else { (p.y, *at) });
    let lowest = lowest.map(|(at, _)| at);
    lowest.map(|at| template.pieces.remove(at)).is_some()
}

/// What the fields of `template` say. A value that the system does not give in time is left out.
fn values(
    template: &Template,
    theme: &str,
    size: GridSize,
    shell: &std::path::Path,
    known: &mut HashMap<Field, String>,
) -> HashMap<Field, String> {
    let fields = template
        .pieces
        .iter()
        .filter_map(|p| match &p.kind {
            PieceKind::Text(text) if p.visible => Some(&text.lines),
            _ => None,
        })
        .flatten()
        .filter_map(|l| match l.value {
            LineValue::Field(field) => Some(field),
            LineValue::Text(_) => None,
        });
    let mut values = recall(fields, known, |unasked| {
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
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;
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

    // Bugs: a split re-wraps the printed start screen into scrambled lines (BH-start-13); bash
    // redraws a half typed line that now wraps one row down and leaves a copy of it above.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_split_lays_it_out_again_until_a_command_has_run() {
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

        // The half typed line still runs, and from then on the screen is ordinary output.
        type_line(&mut terminal, "");
        wait(&mut terminal, "output", &|seen| {
            seen.lines().any(|row| row.starts_with("half and"))
        });
        terminal.resize(GridSize::new(150, 40));
        let settled = Instant::now() + Duration::from_secs(1);
        while Instant::now() < settled {
            if let Ok(id) = woken.recv_timeout(Duration::from_millis(20)) {
                terminal.poll(id);
            }
        }
        let seen = rows(&terminal).join("\n");
        assert!(seen.contains(&new_size), "{seen}");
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
