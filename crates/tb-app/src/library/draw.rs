//! The screen as cells: a titled thin border with the tabs in it, the list or page, a status line
//! and the keys in the bottom border. Every colour is a role, so themes apply.

use std::ops::Range;

use tb_core::color::ColorRole;
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::{Attrs, CellColor, CursorState, GridSnapshot};
use tb_core::input::{Key, Modifiers};

use super::state::{Busy, Hit, RowId, Screen, Step, Tab, Target, tool_name};
use super::view::{Content, Item, Tone};
use super::{Library, Page};
use crate::chrome::{cut, drawable, outline, put, tail, text_width, width};

const TEXT: CellColor = CellColor::Role(ColorRole::Text);
const DIM: CellColor = CellColor::Role(ColorRole::Dim);
const FAINT: CellColor = CellColor::Role(ColorRole::Faint);
const ACCENT: CellColor = CellColor::Role(ColorRole::Accent);
const BAD: CellColor = CellColor::Role(ColorRole::Red);
/// The narrowest list that has room for a row's note.
const NOTE_FROM: usize = 34;
/// A list at least this wide keeps its second column and cuts the few names that are longer.
const WIDE: u16 = 60;
/// The least room that makes a second column worth having.
const ABOUT_MIN: usize = 8;

/// Text from a tool without what could steer the screen.
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c == '\t' || c == '\n' { ' ' } else { c })
        .filter(|&c| drawable(c))
        .collect()
}

/// `text` in lines of at most `room` cells, broken at spaces where it can be.
fn wrap(text: &str, room: u16) -> Vec<String> {
    let mut lines = Vec::new();
    if room == 0 {
        return lines;
    }
    for paragraph in text.lines() {
        let paragraph = clean(paragraph);
        let (mut line, mut used) = (String::new(), 0u16);
        for word in paragraph.split(' ').filter(|w| !w.is_empty()) {
            let wide = text_width(word);
            if used > 0 && used.saturating_add(wide).saturating_add(1) > room {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            if used > 0 {
                line.push(' ');
                used += 1;
            }
            for c in word.chars() {
                let cells = width(c);
                if used + cells > room && used > 0 {
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                }
                if cells <= room {
                    line.push(c);
                    used += cells;
                }
            }
        }
        lines.push(line);
    }
    lines
}

/// Writes at most `room` cells of `text`, and returns the next free column.
fn write(
    grid: &mut GridSnapshot,
    (col, row): (u16, u16),
    room: usize,
    text: &str,
    (fg, attrs): (CellColor, Attrs),
) -> u16 {
    if room == 0 {
        return col;
    }
    put(grid, col, row, &cut(&clean(text), room), fg, attrs)
}

/// A key, what it does, and what a click on it presses.
type Shortcut = (&'static str, &'static str, Option<(Key, Modifiers)>);

/// One line of the scrolling part.
enum Line<'a> {
    Text(Tone, String),
    /// Its label, about, note and check result.
    Row(&'a RowId, [&'a str; 4]),
}

impl Library {
    /// The screen at `size`, and where it can be clicked.
    pub fn draw(&mut self, size: GridSize) -> GridSnapshot {
        let mut grid = GridSnapshot::blank(size);
        self.hits.clear();
        self.long = None;
        if size != self.size {
            self.size = size;
            self.cursor_mut().free = false;
        }
        if size.cols < 4 || size.rows < 2 {
            return grid;
        }
        outline(&mut grid, FAINT);
        self.title(&mut grid);
        let content = self.content();
        let end = self.keys(&mut grid, &content);
        self.body(&mut grid, &content, end);
        grid
    }

    fn title(&mut self, grid: &mut GridSnapshot) {
        let cols = grid.size().cols;
        let only = match self.shown_tools().as_slice() {
            [tool] => Some(tool_name(*tool)),
            _ => None,
        };
        let title = match (self.page, only) {
            (Page::Plugins, Some(tool)) => format!(" {tool} plugins "),
            (Page::Plugins, None) => " Plugins ".into(),
            (Page::Mcp, Some(tool)) => format!(" {tool} MCP "),
            (Page::Mcp, None) => " MCP ".into(),
            (Page::Skills, Some(tool)) => format!(" {tool} skills "),
            (Page::Skills, None) => " Skills ".into(),
        };
        let tabs = self.tab_list();
        let wanted: u16 = tabs.iter().map(|t| text_width(t.name()) + 3).sum();
        let right = cols - 1;
        let mut col = 1;
        if tabs.is_empty() || 1 + text_width(&title) + wanted <= right {
            col = write(
                grid,
                (col, 0),
                usize::from(right - col),
                &title,
                (ACCENT, Attrs::BOLD),
            );
            for &tab in tabs {
                let look = if tab == self.tab {
                    (ACCENT, Attrs::INVERSE | Attrs::BOLD)
                } else {
                    (DIM, Attrs::empty())
                };
                let label = format!(" {} ", tab.name());
                let end = write(
                    grid,
                    (col + 1, 0),
                    usize::from(right - col - 1),
                    &label,
                    look,
                );
                self.hits.push(Hit {
                    row: 0,
                    cols: col + 1..end,
                    target: Target::Tab(tab),
                });
                col = end;
            }
        } else if let Some(at) = tabs.iter().position(|&t| t == self.tab) {
            // No room for them all: the one shown, with arrows to the others.
            let before = tabs[(at + tabs.len() - 1) % tabs.len()];
            let after = tabs[(at + 1) % tabs.len()];
            let parts = [("‹ ", before), (self.tab.name(), self.tab), (" ›", after)];
            for (text, tab) in parts {
                let end = write(
                    grid,
                    (col, 0),
                    usize::from(right - col),
                    text,
                    (ACCENT, Attrs::BOLD),
                );
                self.hits.push(Hit {
                    row: 0,
                    cols: col..end,
                    target: Target::Tab(tab),
                });
                col = end;
            }
        }
    }

    /// The keys that work on this screen, the needed ones first.
    fn keys_here(&self, content: &Content, size: GridSize) -> Vec<Shortcut> {
        let top = self.stack.is_empty();
        let form = self.on_form();
        let searching = self.tab == Tab::Discover && !self.query.0.is_empty();
        let source = self.on_skill_source();
        let back = if top && !form && !source && !searching && !self.opened_from_list() {
            "close"
        } else {
            "back"
        };
        let mut keys = vec![("esc", back, Some((Key::Escape, Modifiers::empty())))];
        if self.busy.is_some() {
            keys.push(("ctrl+c", "cancel", Some((Key::Char('c'), Modifiers::CTRL))));
        }
        let rows = content.ids().len();
        let typed = matches!(
            self.form.step,
            Step::Agents | Step::Json | Step::Name | Step::Target | Step::Key | Step::Value
        );
        let enter = match self.stack.last() {
            Some((Screen::Error(_) | Screen::Results { .. }, _)) => None,
            Some((Screen::AddSource(..) | Screen::Targets(..), _)) => Some("add"),
            Some((Screen::SkillTargets(_), _)) => Some("install"),
            Some((Screen::AddFrom(..), _)) => Some("next"),
            None if source || form && typed => Some("next"),
            _ if rows == 0 => None,
            None if !form => Some("open"),
            _ => Some("choose"),
        };
        if self.on_ticks() {
            keys.push(("space", "tick", Some((Key::Char(' '), Modifiers::empty()))));
        }
        keys.extend(enter.map(|does| ("enter", does, Some((Key::Enter, Modifiers::empty())))));
        // The border, and the field above the text.
        let high = usize::from(size.rows).saturating_sub(2 + usize::from(content.field.is_some()));
        if rows > 1 {
            keys.push(("↑↓", "move", None));
        } else if lines(content, size.cols - 4).len() > high {
            keys.push(("↑↓", "scroll", None));
        }
        if top && !self.tab_list().is_empty() {
            keys.push(("tab", "next tab", Some((Key::Tab, Modifiers::empty()))));
            if self.tab == Tab::Discover {
                keys.push(("type", "search", None));
            }
        }
        keys.push(("f5", "refresh", Some((Key::F(5), Modifiers::empty()))));
        keys
    }

    /// Writes the keys into the bottom border, and into the lines above it when they do not fit
    /// there. Returns the first row they take.
    fn keys(&mut self, grid: &mut GridSnapshot, content: &Content) -> u16 {
        let GridSize { cols, rows } = grid.size();
        let mut lines = vec![Vec::new()];
        let mut col = 2;
        for (key, does, press) in self.keys_here(content, grid.size()) {
            let wide = text_width(key) + text_width(does) + 1;
            if 2 + wide > cols - 1 {
                continue;
            }
            if col + wide > cols - 1 {
                lines.push(Vec::new());
                col = 2;
            }
            if let Some(line) = lines.last_mut() {
                line.push((col, key, does, press));
            }
            col += wide + 2;
        }
        // In a view this low the list matters more.
        lines.truncate(usize::from(rows.saturating_sub(5)).max(1));
        let first = rows - u16::try_from(lines.len()).unwrap_or(1);
        for (line, row) in lines.into_iter().zip(first..rows) {
            for (start, key, does, press) in line {
                let col = put(grid, start, row, key, ACCENT, Attrs::BOLD);
                let end = put(grid, col + 1, row, does, DIM, Attrs::empty());
                if let Some((key, mods)) = press {
                    self.hits.push(Hit {
                        row,
                        cols: start..end,
                        target: Target::Key(key, mods),
                    });
                }
            }
        }
        first
    }

    fn body(&mut self, grid: &mut GridSnapshot, content: &Content, end: u16) {
        let mut row = 1;
        if let Some((label, typed)) = &content.field
            && row < end
        {
            field(grid, label, typed);
            row += 1;
        }
        let end = self.status(grid, row, end);
        self.scrolling(grid, content, row..end);
    }

    /// The lines about the last thing done, or what runs, below the list. Returns the row the
    /// list ends before.
    fn status(&self, grid: &mut GridSnapshot, row: u16, end: u16) -> u16 {
        let status = self
            .note
            .clone()
            .or_else(|| self.busy.as_ref().map(Busy::line));
        // In a view this low the list matters more.
        let Some(status) = status.filter(|_| end.saturating_sub(row) >= 2) else {
            return end;
        };
        let room = grid.size().cols - 4;
        let mut lines = wrap(&status, room);
        // One line stays for the list.
        lines.truncate(usize::from(end - row - 1));
        let first = end - u16::try_from(lines.len()).unwrap_or(0);
        for (line, at) in lines.iter().zip(first..end) {
            let look = (ACCENT, Attrs::empty());
            write(grid, (2, at), usize::from(room), line, look);
        }
        first
    }

    /// The part that scrolls, in `rows`.
    fn scrolling(&mut self, grid: &mut GridSnapshot, content: &Content, rows: Range<u16>) {
        let cols = grid.size().cols;
        let room = cols - 4;
        let lines = lines(content, room);
        // The column the second part of every row starts in.
        let names = content.items.iter().filter_map(|item| match item {
            Item::Row { label, about, .. } if !about.is_empty() => Some(text_width(label)),
            _ => None,
        });
        let longest = names.max().unwrap_or(0);
        let most = room.saturating_mul(2) / 5;
        // In a narrow view the second column goes before a name is cut.
        let second = (longest <= most || room >= WIDE).then_some(longest.min(most));

        let ids = content.ids();
        let chosen = self.cursor().among(&ids);
        let chosen_line = chosen.and_then(|at| {
            let id = ids[at];
            lines
                .iter()
                .position(|l| matches!(l, Line::Row(other, ..) if *other == id))
        });
        let scroll = self.scroll_to(lines.len(), chosen, chosen_line, rows.len());
        self.long =
            (!rows.is_empty() && lines.len() > rows.len()).then(|| (rows.clone(), lines.len()));

        for ((index, line), row) in lines.iter().enumerate().skip(scroll).zip(rows) {
            match line {
                Line::Text(tone, text) => {
                    let look = match tone {
                        Tone::Plain => (TEXT, Attrs::empty()),
                        Tone::Dim => (DIM, Attrs::empty()),
                        Tone::Head => (ACCENT, Attrs::BOLD),
                        Tone::Bad => (BAD, Attrs::empty()),
                    };
                    write(grid, (2, row), usize::from(room), text.as_str(), look);
                }
                Line::Row(id, texts) => {
                    row_line(grid, row, *texts, second);
                    if Some(index) == chosen_line {
                        highlight(grid, row);
                    }
                    self.hits.push(Hit {
                        row,
                        cols: 1..cols - 1,
                        target: Target::Row((*id).clone()),
                    });
                }
            }
        }
    }

    /// The first line on show, with `high` rows for `lines` of them.
    fn scroll_to(
        &mut self,
        lines: usize,
        chosen: Option<usize>,
        chosen_line: Option<usize>,
        high: usize,
    ) -> usize {
        self.page_rows = high.max(1);
        let cursor = self.cursor_mut();
        cursor.scroll = cursor.scroll.min(lines.saturating_sub(high));
        if let Some(line) = chosen_line.filter(|_| !cursor.free && high > 0) {
            if chosen == Some(0) && line < high {
                // With what stands above the first row.
                cursor.scroll = 0;
            } else {
                cursor.scroll = cursor.scroll.clamp((line + 1).saturating_sub(high), line);
            }
        }
        let scroll = cursor.scroll;
        self.hidden = chosen_line.is_some_and(|line| line < scroll || line >= scroll + high);
        scroll
    }
}

/// The field that is typed into, on the first row, with the cursor after it.
fn field(grid: &mut GridSnapshot, label: &str, typed: &str) {
    let cols = grid.size().cols;
    let room = usize::from(cols - 4);
    let at = write(grid, (2, 1), room, label, (ACCENT, Attrs::BOLD));
    let left = usize::from((cols - 2).saturating_sub(at + 1));
    let col = if left == 0 {
        at
    } else {
        put(
            grid,
            at,
            1,
            &tail(&clean(typed), left),
            TEXT,
            Attrs::empty(),
        )
    };
    grid.cursor = CursorState {
        pos: CellPos::new(col.min(cols - 2), 1),
        visible: true,
        ..CursorState::default()
    };
}

/// The content as lines of `room` cells.
fn lines(content: &Content, room: u16) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    for item in &content.items {
        match item {
            Item::Text(tone, text) => {
                lines.extend(wrap(text, room).into_iter().map(|l| Line::Text(*tone, l)));
            }
            Item::Row {
                id,
                label,
                about,
                note,
                checked,
            } => lines.push(Line::Row(id, [label, about, note, checked])),
        }
    }
    lines
}

/// Marks the chosen row, between the borders.
fn highlight(grid: &mut GridSnapshot, row: u16) {
    for col in 1..grid.size().cols - 1 {
        if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
            // One colour, or the reversed bar takes a shade per column.
            cell.fg = TEXT;
            cell.attrs |= Attrs::INVERSE;
        }
    }
}

/// The note of a checked server. Where there is no room, what it starts with goes, the scope
/// first, and what the check said stays whole.
fn checked_note(note: &str, checked: &str, room: usize) -> String {
    let mut parts: Vec<&str> = note.split(" · ").chain([checked]).collect();
    while parts.len() > 1 && usize::from(text_width(&parts.join(" · "))) > room {
        parts.remove(0);
    }
    parts.join(" · ")
}

/// A row: its name, what it is, and a note at the right, in columns. `second` is the width of the
/// names beside what they are, or `None` in a list that has no room to say that.
fn row_line(
    grid: &mut GridSnapshot,
    row: u16,
    [label, about, note, checked]: [&str; 4],
    second: Option<u16>,
) {
    let room = usize::from(grid.size().cols - 4);
    // What the name leaves of the row.
    let spare = room.saturating_sub(usize::from(text_width(label)) + 1);
    let (note, note_wide) = if checked.is_empty() {
        let note = clean(note);
        // A short note, such as `off`, fits anywhere; a long one only where there is room, and
        // it gives way to the name down to a third of the row.
        let wanted = usize::from(text_width(&note));
        let wide = if wanted <= room / 3 || room >= NOTE_FROM {
            wanted.min(room / 2).min(spare.max(room / 3))
        } else {
            0
        };
        (note, wide)
    } else {
        let note = checked_note(note, checked, spare);
        let wide = usize::from(text_width(&note)).min(room);
        (note, wide)
    };
    let left = room.saturating_sub(note_wide + usize::from(note_wide > 0));
    let names =
        second.filter(|&names| !about.is_empty() && left >= usize::from(names) + 2 + ABOUT_MIN);
    let name_room = names.map_or(left, usize::from);
    write(grid, (2, row), name_room, label, (TEXT, Attrs::empty()));
    if let Some(names) = names {
        let at = 2 + names + 2;
        let about_room = left - usize::from(names) - 2;
        write(grid, (at, row), about_room, about, (DIM, Attrs::empty()));
    }
    if note_wide > 0 {
        let at = grid.size().cols - 2 - u16::try_from(note_wide).unwrap_or(0);
        write(grid, (at, row), note_wide, &note, (DIM, Attrs::empty()));
    }
}
