//! What templebash draws itself, all as text on the grid (BH-term-01): the two bars, the `/` menu,
//! questions and messages.

use tb_core::color::ColorRole;
use tb_core::geom::{CellPos, CellRect, GridSize};
use tb_core::grid::{Attrs, CellColor, CellWidth, GridSnapshot, Underline};
use tb_core::settings::PaneStyle;
use tb_core::template::LineStyle;

const COMMANDS: &str = "/ commands";
/// The longest a tab name gets before it is cut.
const LABEL: usize = 20;
/// The shortest it gets before the row scrolls instead.
const MIN_LABEL: usize = 3;
/// Between two tab names: room for the close mark and a gap.
const GAP: u16 = 3;

const TEXT: CellColor = CellColor::Role(ColorRole::Text);
const DIM: CellColor = CellColor::Role(ColorRole::Dim);
const FAINT: CellColor = CellColor::Role(ColorRole::Faint);
const ACCENT: CellColor = CellColor::Role(ColorRole::Accent);

/// Cells a character takes: 0 for marks that join the one before, 2 for wide ones.
fn width(c: char) -> u16 {
    match u32::from(c) {
        0x0300..=0x036f | 0x200b..=0x200f | 0x20d0..=0x20ff | 0xfe00..=0xfe0f => 0,
        0x1100..=0x115f
        | 0x2e80..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe30..=0xfe4f
        | 0xff00..=0xff60
        | 0xffe0..=0xffe6
        | 0x1f300..=0x1f64f
        | 0x1f900..=0x1f9ff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

fn text_width(text: &str) -> u16 {
    text.chars()
        .fold(0u16, |sum, c| sum.saturating_add(width(c)))
}

/// Writes `text` from `col` and returns the next free column. What does not fit is left out.
fn put(
    grid: &mut GridSnapshot,
    mut col: u16,
    row: u16,
    text: &str,
    fg: CellColor,
    attrs: Attrs,
) -> u16 {
    for ch in text.chars().filter(|c| !c.is_control()) {
        let wide = width(ch) == 2;
        if width(ch) == 0 {
            if let Some(cell) = col
                .checked_sub(1)
                .and_then(|c| grid.cell_mut(CellPos::new(c, row)))
            {
                let mut marks = cell.combining.take().map_or_else(String::new, String::from);
                marks.push(ch);
                cell.combining = Some(marks.into());
            }
            continue;
        }
        if col.saturating_add(width(ch)) > grid.size().cols {
            break;
        }
        if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
            (cell.ch, cell.fg, cell.attrs) = (ch, fg, attrs);
            cell.combining = None;
            cell.width = if wide {
                CellWidth::Wide
            } else {
                CellWidth::Narrow
            };
        }
        col += 1;
        if wide {
            if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
                cell.width = CellWidth::Spacer;
            }
            col += 1;
        }
    }
    col
}

/// Writes the text an input method is still composing over the cursor, underlined.
pub fn preedit(grid: &mut GridSnapshot, text: &str) {
    let at = grid.cursor.pos;
    let col = at
        .col
        .min(grid.size().cols.saturating_sub(text_width(text)));
    let end = put(grid, col, at.row, text, TEXT, Attrs::empty());
    for c in col..end {
        if let Some(cell) = grid.cell_mut(CellPos::new(c, at.row)) {
            cell.underline = Underline::Single;
        }
    }
    grid.cursor.pos.col = end.min(grid.size().cols.saturating_sub(1));
}

/// `text` cut to `max` cells, with an ellipsis where something is missing.
fn cut(text: &str, max: usize) -> String {
    if usize::from(text_width(text)) <= max {
        return text.to_owned();
    }
    let mut used = 1;
    let mut out: String = text
        .chars()
        .take_while(|&c| {
            used += usize::from(width(c));
            used <= max
        })
        .collect();
    out.push('…');
    out
}

/// Where one tab name stands in the top bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub tab: usize,
    pub col: u16,
    pub label: String,
}

impl Slot {
    /// The first column after the name.
    fn end(&self) -> u16 {
        self.col.saturating_add(text_width(&self.label))
    }
}

/// Names shrink to fit; if they still do not fit, the row scrolls so the active tab stays visible.
pub fn tab_slots(titles: &[String], active: usize, cols: u16) -> Vec<Slot> {
    let room = usize::from(cols.saturating_sub(3));
    let taken = |title: &String, max: usize| usize::from(text_width(&cut(title, max)) + GAP);
    let mut max = LABEL;
    while max > MIN_LABEL && titles.iter().map(|t| taken(t, max)).sum::<usize>() > room {
        max -= 1;
    }
    let mut first = 0;
    while first < active
        && titles[first..=active]
            .iter()
            .map(|t| taken(t, max))
            .sum::<usize>()
            > room
    {
        first += 1;
    }
    let mut col = 1;
    let mut slots = Vec::new();
    for (tab, title) in titles.iter().enumerate().skip(first) {
        let label = cut(title, max);
        let next = col + text_width(&label) + GAP;
        if usize::from(next - 1) > room && !slots.is_empty() {
            break;
        }
        slots.push(Slot { tab, col, label });
        col = next;
    }
    slots
}

/// What the pointer is over in the top bar. The close and add marks show on hover only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Hover {
    #[default]
    Away,
    Bar,
    Tab(usize),
}

/// A click target of the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarHit {
    Tab(usize),
    CloseTab(usize),
    NewTab,
    Nothing,
}

fn plus_column(slots: &[Slot]) -> u16 {
    slots.last().map_or(1, |s| s.end() + GAP)
}

/// What a click at `col` of the top bar means.
pub fn bar_hit(slots: &[Slot], col: u16) -> BarHit {
    for slot in slots {
        if (slot.col..=slot.end()).contains(&col) {
            return BarHit::Tab(slot.tab);
        }
        if col == slot.end() + 1 {
            return BarHit::CloseTab(slot.tab);
        }
    }
    if col == plus_column(slots) {
        BarHit::NewTab
    } else {
        BarHit::Nothing
    }
}

/// The name of a tab while it is typed in the top bar.
pub struct NameField {
    pub text: String,
    /// The name it had is still there, selected: typing replaces it.
    pub selected: bool,
}

/// The end of `text` in at most `max` cells, with an ellipsis where the start is missing.
fn tail(text: &str, max: usize) -> String {
    if usize::from(text_width(text)) <= max {
        return text.to_owned();
    }
    let mut used = 1;
    let kept: Vec<char> = text
        .chars()
        .rev()
        .take_while(|&c| {
            used += usize::from(width(c));
            used <= max
        })
        .collect();
    std::iter::once('…').chain(kept.into_iter().rev()).collect()
}

/// A name being typed, underlined in its tab's place, with a block for the cursor.
fn name_field(grid: &mut GridSnapshot, slot: &Slot, field: &NameField) {
    let room = usize::from(text_width(&slot.label).saturating_sub(1));
    let shown = tail(&field.text, room);
    let picked = if field.selected {
        Attrs::INVERSE
    } else {
        Attrs::empty()
    };
    let end = put(grid, slot.col, 0, &shown, TEXT, picked);
    if !field.selected {
        put(grid, end, 0, " ", TEXT, Attrs::INVERSE);
    }
    for col in slot.col..=end {
        if let Some(cell) = grid.cell_mut(CellPos::new(col, 0)) {
            cell.underline = Underline::Single;
        }
    }
}

/// The top bar: tab names only (BH-term-02). `field` is the tab whose name is being typed.
pub fn tab_bar(
    cols: u16,
    slots: &[Slot],
    active: usize,
    hover: Hover,
    field: Option<&(usize, NameField)>,
) -> GridSnapshot {
    let mut grid = GridSnapshot::blank(GridSize::new(cols, 1));
    for slot in slots {
        if let Some((_, field)) = field.filter(|(tab, _)| *tab == slot.tab) {
            name_field(&mut grid, slot, field);
            continue;
        }
        let (fg, attrs) = if slot.tab == active {
            (TEXT, Attrs::BOLD)
        } else {
            (DIM, Attrs::empty())
        };
        put(&mut grid, slot.col, 0, &slot.label, fg, attrs);
        if hover == Hover::Tab(slot.tab) {
            put(&mut grid, slot.end() + 1, 0, "×", DIM, Attrs::empty());
        }
    }
    if hover != Hover::Away {
        put(&mut grid, plus_column(slots), 0, "+", DIM, Attrs::empty());
    }
    grid
}

/// The columns of `/ commands` on a bottom bar `cols` wide.
pub fn commands_hint(cols: u16) -> std::ops::Range<u16> {
    let width = text_width(COMMANDS);
    let start = cols.saturating_sub(width + 1);
    start..start + width
}

/// The bottom bar: the folder and `/ commands` (BH-term-02). A notice takes the line instead.
/// `folder` is empty when the shell does not report one.
pub fn status_bar(cols: u16, folder: &str, notice: Option<&str>) -> GridSnapshot {
    let mut grid = GridSnapshot::blank(GridSize::new(cols, 1));
    if let Some(notice) = notice {
        let line = fit_notice(notice, usize::from(cols.saturating_sub(2)));
        put(&mut grid, 1, 0, &line, ACCENT, Attrs::empty());
        return grid;
    }
    let commands = commands_hint(cols).start;
    let room = usize::from(commands.saturating_sub(3));
    // The end of a long path says more than its start.
    let folder = if usize::from(text_width(folder)) > room {
        let keep = room.saturating_sub(1);
        let tail: Vec<char> = folder.chars().rev().take(keep).collect();
        format!("…{}", tail.into_iter().rev().collect::<String>())
    } else {
        folder.to_owned()
    };
    put(&mut grid, 1, 0, &folder, DIM, Attrs::empty());
    put(&mut grid, commands, 0, COMMANDS, DIM, Attrs::empty());
    grid
}

/// The notice in at most `room` cells. A link in it stays whole: the words before it are cut
/// first, then everything but the link.
fn fit_notice(notice: &str, room: usize) -> String {
    let line = format!("▌ {notice}");
    if usize::from(text_width(&line)) <= room {
        return line;
    }
    let Some(at) = notice.find("https://") else {
        return cut(&line, room);
    };
    let link = notice[at..].split_whitespace().next().unwrap_or_default();
    // Three cells are the mark, its space and the space before the link.
    let before = room.saturating_sub(usize::from(text_width(link)) + 3);
    if before < 2 {
        return cut(link, room);
    }
    format!("▌ {} {link}", cut(notice[..at].trim_end(), before))
}

/// One command of the `/` menu.
pub struct MenuRow {
    pub name: String,
    pub about: String,
    pub keys: String,
}

/// The `/` menu as a box of text: the commands, the selected one inverted, and the keys it takes.
pub fn command_menu(cols: u16, rows: &[MenuRow], selected: usize) -> GridSnapshot {
    menu_box(cols, rows, selected, false)
}

/// The same box once Tab fills in the highlighted line, which the last line then says.
pub fn command_menu_filling(cols: u16, rows: &[MenuRow], selected: usize) -> GridSnapshot {
    menu_box(cols, rows, selected, true)
}

fn menu_box(cols: u16, rows: &[MenuRow], selected: usize, fills: bool) -> GridSnapshot {
    let shown = u16::try_from(rows.len()).unwrap_or(u16::MAX);
    let size = GridSize::new(cols, shown.saturating_add(3));
    let mut grid = GridSnapshot::blank(size);
    for row in 0..size.rows {
        for col in 0..cols {
            if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
                (cell.fg, cell.bg) = (ACCENT, CellColor::Surface);
                let (top, bottom) = (row == 0, row + 1 == size.rows);
                let (left, right) = (col == 0, col + 1 == cols);
                cell.ch = match (top, bottom, left, right) {
                    (true, _, true, _) => '┌',
                    (true, _, _, true) => '┐',
                    (_, true, true, _) => '└',
                    (_, true, _, true) => '┘',
                    (true, ..) | (_, true, ..) => '─',
                    (_, _, true, _) | (_, _, _, true) => '│',
                    _ => ' ',
                };
            }
        }
    }
    put(&mut grid, 2, 0, " commands ", ACCENT, Attrs::BOLD);
    let names = 16.min(cols / 2);
    for (index, (row, command)) in (1..).zip(rows).enumerate() {
        let picked = index == selected;
        let ink = |plain| if picked { TEXT } else { plain };
        let keys = if cols >= 36 { &*command.keys } else { "" };
        let end = cols.saturating_sub(2);
        let keys_at = end.saturating_sub(text_width(keys));
        let name_room = usize::from(names.saturating_sub(1));
        let name = cut(&command.name, name_room);
        put(&mut grid, 2, row, &name, ink(ACCENT), Attrs::BOLD);
        let gap = if keys.is_empty() { 0 } else { 1 };
        let about_room = keys_at.saturating_sub(2 + names + gap);
        let about = cut(&command.about, usize::from(about_room));
        put(&mut grid, 2 + names, row, &about, ink(DIM), Attrs::empty());
        put(&mut grid, keys_at, row, keys, ink(DIM), Attrs::empty());
        if picked {
            for col in 1..cols.saturating_sub(1) {
                if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
                    cell.attrs |= Attrs::INVERSE;
                    if cell.ch == ' ' {
                        cell.fg = TEXT;
                    }
                }
            }
        }
    }
    let mut col = 2;
    // With no line highlighted, Enter goes to the shell.
    let enter = (selected < rows.len()).then_some(("enter", " run  "));
    let tab = fills.then_some(("tab", " fill  "));
    for (key, does) in enter.into_iter().chain(tab).chain([("esc", " close")]) {
        col = put(
            &mut grid,
            col,
            shown.saturating_add(1),
            key,
            ACCENT,
            Attrs::BOLD,
        );
        col = put(
            &mut grid,
            col,
            shown.saturating_add(1),
            does,
            DIM,
            Attrs::empty(),
        );
    }
    grid
}

/// A boxed question with a yes and a no.
pub struct Question {
    pub grid: GridSnapshot,
    /// The columns of the two answers, on row `buttons`.
    pub yes: std::ops::Range<u16>,
    pub no: std::ops::Range<u16>,
    pub buttons: u16,
}

/// Draws a question no larger than `room`.
pub fn question(room: GridSize, lines: &[String], yes: &str, no: &str) -> Question {
    let widest = lines
        .iter()
        .map(|l| text_width(l))
        .chain([text_width(yes) + text_width(no) + 3])
        .max()
        .unwrap_or(0);
    let cols = widest.saturating_add(6).min(room.cols);
    let shown = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    // In a low window the blank rows around the text and the answers go.
    let roomy = shown.saturating_add(6) <= room.rows;
    let (around, first, below) = if roomy { (6, 2, 3) } else { (3, 1, 2) };
    let rows = shown.saturating_add(around).min(room.rows);
    let mut grid = GridSnapshot::blank(GridSize::new(cols, rows));
    for row in 0..rows {
        for col in 0..cols {
            if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
                cell.fg = FAINT;
                let (top, bottom) = (row == 0, row + 1 == rows);
                let (left, right) = (col == 0, col + 1 == cols);
                cell.ch = match (top, bottom, left, right) {
                    (true, _, true, _) => '┌',
                    (true, _, _, true) => '┐',
                    (_, true, true, _) => '└',
                    (_, true, _, true) => '┘',
                    (true, ..) | (_, true, ..) => '─',
                    (_, _, true, _) | (_, _, _, true) => '│',
                    _ => ' ',
                };
            }
        }
    }
    let inner = usize::from(cols.saturating_sub(6));
    let buttons = rows.saturating_sub(below);
    let end = if roomy {
        buttons.saturating_sub(1)
    } else {
        buttons
    };
    for (row, line) in (first..end).zip(lines) {
        put(&mut grid, 3, row, &cut(line, inner), TEXT, Attrs::empty());
    }
    let yes_end = put(&mut grid, 3, buttons, yes, ACCENT, Attrs::BOLD);
    let no_start = yes_end + 3;
    let no_end = put(&mut grid, no_start, buttons, no, DIM, Attrs::empty());
    Question {
        grid,
        yes: 3..yes_end,
        no: no_start..no_end,
        buttons,
    }
}

/// The border around one view with its title, as the strips left of, right of, above and below
/// `inner`, so that nothing is drawn under the view. The focused view's border takes the accent.
pub fn frame(
    outer: CellRect,
    inner: CellRect,
    style: PaneStyle,
    title: &str,
    focused: bool,
) -> Vec<(CellPos, GridSnapshot)> {
    let [top_left, top_right, bottom_left, bottom_right, across, down] = match style.line {
        LineStyle::Thin => ['┌', '┐', '└', '┘', '─', '│'],
        LineStyle::Rounded => ['╭', '╮', '╰', '╯', '─', '│'],
        LineStyle::Heavy => ['┏', '┓', '┗', '┛', '━', '┃'],
        LineStyle::Dashed => ['┌', '┐', '└', '┘', '┄', '┆'],
        LineStyle::Double => ['╔', '╗', '╚', '╝', '═', '║'],
        LineStyle::None => [' '; 6],
    };
    let GridSize { cols, rows } = outer.size;
    let line = if focused {
        ACCENT
    } else {
        CellColor::Role(style.color)
    };
    let mut full = GridSnapshot::blank(outer.size);
    for row in 0..rows {
        for col in 0..cols {
            if let Some(cell) = full.cell_mut(CellPos::new(col, row)) {
                let (top, bottom) = (row == 0, row + 1 == rows);
                let (left, right) = (col == 0, col + 1 == cols);
                cell.fg = line;
                cell.ch = match (top, bottom, left, right) {
                    (true, _, true, _) => top_left,
                    (true, _, _, true) => top_right,
                    (_, true, true, _) => bottom_left,
                    (_, true, _, true) => bottom_right,
                    (true, ..) | (_, true, ..) => across,
                    (_, _, true, _) | (_, _, _, true) => down,
                    _ => ' ',
                };
            }
        }
    }
    let room = usize::from(cols.saturating_sub(6));
    if room >= 3 && !title.is_empty() {
        let (fg, attrs) = if focused {
            (TEXT, Attrs::BOLD)
        } else {
            (DIM, Attrs::empty())
        };
        let title = format!(" {} ", cut(title, room));
        put(&mut full, 2, 0, &title, fg, attrs);
    }

    // Rows and columns of `inner`, counted from `outer`.
    let left = inner.origin.col.saturating_sub(outer.origin.col).min(cols);
    let top = inner.origin.row.saturating_sub(outer.origin.row).min(rows);
    let right = left.saturating_add(inner.size.cols).min(cols);
    let bottom = top.saturating_add(inner.size.rows).min(rows);
    [
        (0, 0, cols, top),
        (0, bottom, cols, rows - bottom),
        (0, top, left, bottom - top),
        (right, top, cols - right, bottom - top),
    ]
    .into_iter()
    .filter(|&(.., wide, high)| wide > 0 && high > 0)
    .map(|(col, row, wide, high)| {
        let mut strip = GridSnapshot::blank(GridSize::new(wide, high));
        for y in 0..high {
            for x in 0..wide {
                if let (Some(to), Some(from)) = (
                    strip.cell_mut(CellPos::new(x, y)),
                    full.cell(CellPos::new(col + x, row + y)),
                ) {
                    *to = from.clone();
                }
            }
        }
        let at = CellPos::new(outer.origin.col + col, outer.origin.row + row);
        (at, strip)
    })
    .collect()
}

/// A screen with only these lines, for a view that has no shell.
pub fn message(size: GridSize, lines: &[&str]) -> GridSnapshot {
    let mut grid = GridSnapshot::blank(size);
    let cols = usize::from(size.cols.saturating_sub(1)).max(1);
    let mut row = 0;
    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        for part in chars.chunks(cols) {
            let part: String = part.iter().collect();
            put(&mut grid, 0, row, &part, TEXT, Attrs::empty());
            row += 1;
        }
        row += 1;
    }
    grid
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: a narrow window cuts the end off a link in the notice, and the link leads nowhere.
    #[test]
    fn a_narrow_status_bar_keeps_a_link_whole() {
        let link = "https://git-scm.com/download/win";
        let notice = format!("Linux commands need Git for Windows: {link}");
        for cols in [80, 60, 35] {
            let bar = status_bar(cols, "", Some(&notice));
            let shown: String = bar.cells().iter().map(|c| c.ch).collect();
            assert!(shown.contains(link), "{cols}: {shown}");
        }
    }

    // Bug: the footer said "enter run" while no line was highlighted and Enter went to the shell.
    #[test]
    fn the_command_menu_offers_enter_only_for_a_highlighted_line() {
        let rows = [MenuRow {
            name: "/new".into(),
            about: "New tab".into(),
            keys: String::new(),
        }];
        let footer = |selected| {
            let grid = command_menu(40, &rows, selected);
            let cells = grid.cells().iter().skip(2 * 40).take(40);
            cells.map(|c| c.ch).collect::<String>()
        };
        assert!(footer(0).contains("enter run"), "{}", footer(0));
        assert!(
            !footer(usize::MAX).contains("enter"),
            "{}",
            footer(usize::MAX)
        );
    }
}
