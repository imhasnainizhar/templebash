//! The start screen as a grid of characters and colour roles: the art and the text boxes of a
//! template, drawn where [`crate::layout`] puts them.

use std::collections::HashMap;

use crate::art::{self, TextArt};
use crate::color::ColorRole;
use crate::geom::GridSize;
use crate::id::ArtId;
use crate::layout::{self, Placed};
use crate::template::{
    ArtColor, ArtSource, Field, Fill, LineStyle, LineValue, Piece, PieceKind, StackAlign, Template,
    TextAlign, TextBox,
};

/// The second cell of a wide character.
pub const WIDE_REST: char = '\0';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub role: ColorRole,
    pub bold: bool,
    pub fill: Fill,
}

impl Cell {
    const BLANK: Self = Self {
        ch: ' ',
        role: ColorRole::Text,
        bold: false,
        fill: Fill::None,
    };
}

/// Rows of cells. No row is longer than the width it was made with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canvas {
    width: u16,
    rows: Vec<Vec<Cell>>,
}

/// One cell for the characters that every terminal draws narrow, two for all the others. Too wide
/// only leaves a gap; too narrow would break the line.
pub fn char_width(c: char) -> u16 {
    match u32::from(c) {
        0x20..=0x7e | 0xa0..=0x2e9 | 0x370..=0x482 | 0x48a..=0x52f => 1,
        0x2010..=0x2027 | 0x2030..=0x205e | 0x2500..=0x25fc | 0x2800..=0x28ff => 1,
        _ => 2,
    }
}

fn width(text: &str) -> u16 {
    text.chars().map(char_width).fold(0, u16::saturating_add)
}

/// The longest start of `text` that is at most `most` cells.
fn cut(text: &str, most: u16) -> &str {
    let mut used = 0u16;
    let end = text.char_indices().find(|&(_, c)| {
        used = used.saturating_add(char_width(c));
        used > most
    });
    end.map_or(text, |(at, _)| &text[..at])
}

/// Text without control characters, and without the invisible ones that reorder or join, so that a
/// host name cannot send the terminal a command.
pub fn clean(text: &str) -> String {
    let hidden = |c: char| matches!(u32::from(c), 0x300..=0x36f | 0x200b..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfeff);
    text.chars()
        .filter(|&c| !c.is_control() && !hidden(c))
        .collect()
}

impl Canvas {
    fn new(width: u16) -> Self {
        Self {
            width,
            rows: Vec::new(),
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn rows(&self) -> &[Vec<Cell>] {
        &self.rows
    }

    fn set(&mut self, col: u16, row: u16, cell: Cell) {
        while self.rows.len() <= usize::from(row) {
            self.rows.push(vec![Cell::BLANK; usize::from(self.width)]);
        }
        self.rows[usize::from(row)][usize::from(col)] = cell;
    }

    /// Writes `text` from `col`, up to the edge. Returns the column after it.
    fn put(&mut self, mut col: u16, row: u16, text: &str, ink: Cell) -> u16 {
        for ch in text.chars().filter(|c| !c.is_control()) {
            let wide = char_width(ch);
            if col.saturating_add(wide) > self.width {
                break;
            }
            self.set(col, row, Cell { ch, ..ink });
            if wide == 2 {
                self.set(
                    col + 1,
                    row,
                    Cell {
                        ch: WIDE_REST,
                        ..ink
                    },
                );
            }
            col += wide;
        }
        col
    }

    fn blit(&mut self, other: &Self, col: u16, row: u16) {
        for (y, cells) in other.rows.iter().enumerate() {
            for (x, &cell) in cells.iter().enumerate() {
                let x = col.saturating_add(x as u16);
                if x < self.width {
                    self.set(x, row.saturating_add(y as u16), cell);
                }
            }
        }
    }
}

/// What the start screen is drawn from.
pub struct Screen<'a> {
    pub template: &'a Template,
    pub columns: u16,
    /// Rows of the view. Art gives way to its smaller version when the screen would not fit.
    pub rows: u16,
    /// Logical pixels of one cell.
    pub cell_width: f32,
    pub theme_art: &'a ArtId,
    /// The art the user made.
    pub own_art: &'a [TextArt],
    /// A field without a value is left out. [`Field::App`] takes the version, and
    /// [`Field::ColorDots`] needs none.
    pub values: &'a HashMap<Field, String>,
}

impl Screen<'_> {
    fn art(&self, id: &ArtId) -> Option<&TextArt> {
        self.own_art
            .iter()
            .chain(art::library())
            .find(|a| &a.id == id)
    }

    /// `id`, or the first of its smaller versions that is `width` columns or less and leaves the
    /// prompt and the line before it on the screen (BR-start-03, BR-start-09).
    fn fitting(&self, id: &ArtId, width: u16) -> Option<&TextArt> {
        let mut art = self.art(id)?;
        // A bounded walk, so that two pieces that name each other cannot loop.
        for _ in 0..8 {
            if art.columns <= width && art.rows.saturating_add(2) <= self.rows {
                return Some(art);
            }
            art = self.art(art.fallback.as_ref()?)?;
        }
        None
    }
}

/// The start screen. It is never wider than the window, and no piece is cut: art that is wider or
/// taller than the view is replaced by its smaller version, or left out.
pub fn compose(screen: &Screen<'_>) -> Canvas {
    let mut smaller = HashMap::new();
    loop {
        let (canvas, used) = draw(screen, &smaller);
        if canvas.rows.len() + 2 <= usize::from(screen.rows) || smaller.len() > 8 {
            return canvas;
        }
        let next = used.iter().find_map(|id| {
            let fallback = screen.art(id)?.fallback.clone()?;
            (!smaller.contains_key(id)).then(|| (id.clone(), fallback))
        });
        let Some((id, fallback)) = next else {
            return canvas;
        };
        smaller.insert(id, fallback);
    }
}

/// One pass, with some pieces of art replaced. Also returns the art it drew.
fn draw(screen: &Screen<'_>, smaller: &HashMap<ArtId, ArtId>) -> (Canvas, Vec<ArtId>) {
    let template = screen.template;
    let area = layout::area(&template.layout, screen.columns, screen.cell_width);
    let mut blocks: HashMap<_, Canvas> = HashMap::new();
    let mut used = Vec::new();
    let placed = layout::place(
        template,
        screen.columns,
        screen.cell_width,
        |piece, width| {
            let block = match &piece.kind {
                PieceKind::Art { source, color, .. } => {
                    let mut id = match source {
                        ArtSource::Theme => screen.theme_art,
                        ArtSource::Piece(id) => id,
                    };
                    for _ in 0..8 {
                        id = smaller.get(id).unwrap_or(id);
                    }
                    let art = screen.fitting(id, width)?;
                    used.push(art.id.clone());
                    picture(art, *color)
                }
                PieceKind::Text(text) => {
                    let centred = area.stacked
                        && template.layout.stack_align == StackAlign::Center
                        && text.border == LineStyle::None;
                    let align = if centred {
                        TextAlign::Center
                    } else {
                        text.align
                    };
                    text_box(screen, piece, text, align, width)?
                }
            };
            let size = GridSize::new(block.width, block.rows.len() as u16);
            blocks.insert(piece.id.clone(), block);
            Some(size)
        },
    );
    let mut canvas = Canvas::new(screen.columns);
    for Placed { piece, rect } in placed {
        if let Some(block) = blocks.get(&piece) {
            canvas.blit(block, rect.origin.col, rect.origin.row);
        }
    }
    (canvas, used)
}

fn picture(art: &TextArt, color: ArtColor) -> Canvas {
    let mut canvas = Canvas::new(art.columns);
    for (row, (line, roles)) in art.lines.iter().zip(&art.roles).enumerate() {
        for (col, (ch, code)) in line.chars().zip(roles.chars()).enumerate() {
            let col = col as u16;
            if col >= art.columns || ch.is_control() || ch == ' ' {
                continue;
            }
            let role = match color {
                ArtColor::Theme => ColorRole::from_art_code(code).unwrap_or(ColorRole::Text),
                ArtColor::Role(role) => role,
            };
            let ink = Cell {
                ch,
                role,
                ..Cell::BLANK
            };
            canvas.set(col, row as u16, ink);
        }
    }
    // Rows that are blank at the end still count: the piece is `rows` tall.
    while canvas.rows.len() < usize::from(art.rows) {
        canvas
            .rows
            .push(vec![Cell::BLANK; usize::from(art.columns)]);
    }
    canvas
}

/// Text in one colour.
type Run = (String, ColorRole, bool);

fn value_runs(screen: &Screen<'_>, value: &LineValue, color: ColorRole) -> Option<Vec<Run>> {
    let one = |text: &str, color, bold| (clean(text), color, bold);
    let field = match value {
        LineValue::Text(text) => return Some(vec![one(text, color, false)]),
        LineValue::Field(field) => *field,
    };
    let value = screen.values.get(&field).map(String::as_str);
    Some(match field {
        Field::App => {
            let mut runs = vec![one("templebash", color, true)];
            runs.extend(value.map(|v| one(&format!("  {v}"), ColorRole::Dim, false)));
            runs
        }
        Field::ColorDots => {
            use ColorRole::{Blue, Cyan, Faint, Green, Magenta, Red, Text, Yellow};
            [Faint, Red, Yellow, Green, Cyan, Blue, Magenta, Text]
                .into_iter()
                .map(|role| one("● ", role, false))
                .collect()
        }
        Field::Greeting => vec![one(value?, ColorRole::Accent, true)],
        Field::Date | Field::Tip => vec![one(value?, ColorRole::Dim, false)],
        _ => vec![one(value?, color, false)],
    })
}

/// The runs cut into lines of at most `most` cells, between words where it can.
fn wrap(runs: &[Run], most: u16) -> Vec<Vec<Run>> {
    let mut lines = Vec::new();
    let mut line: Vec<Run> = Vec::new();
    let mut used = 0;
    for (text, color, bold) in runs {
        let mut rest = text.as_str();
        while let Some(first) = rest.chars().next() {
            let space = first.is_whitespace();
            let end = rest
                .find(|c: char| c.is_whitespace() != space)
                .unwrap_or(rest.len());
            let (mut word, after) = rest.split_at(end);
            rest = after;
            if space {
                if used > 0 && used + width(word) <= most {
                    used += width(word);
                    line.push((word.into(), *color, *bold));
                }
                continue;
            }
            if used > 0 && used + width(word) > most {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            // A word longer than a line is cut.
            while width(word) > most {
                let head = cut(word, most);
                if head.is_empty() {
                    return lines;
                }
                lines.push(vec![(head.into(), *color, *bold)]);
                word = &word[head.len()..];
            }
            used += width(word);
            line.push((word.into(), *color, *bold));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Top left, top right, bottom left, bottom right, across, down.
fn border(style: LineStyle) -> Option<[char; 6]> {
    let chars = match style {
        LineStyle::None => return None,
        LineStyle::Thin => "┌┐└┘─│",
        LineStyle::Rounded => "╭╮╰╯─│",
        LineStyle::Heavy => "┏┓┗┛━┃",
        LineStyle::Dashed => "┌┐└┘┄┆",
        LineStyle::Double => "╔╗╚╝═║",
    };
    let mut chars = chars.chars();
    Some(std::array::from_fn(|_| chars.next().unwrap_or(' ')))
}

/// `None` when the box has lines and none of them has a value.
fn text_box(
    screen: &Screen<'_>,
    piece: &Piece,
    text: &TextBox,
    align: TextAlign,
    width_given: u16,
) -> Option<Canvas> {
    let frame = border(text.border);
    let pad = if frame.is_some() { 2 } else { 0 };
    let wide = width_given.max(2 * pad + 1);
    let inner = wide - 2 * pad;

    let shown: Vec<(String, Vec<Run>)> = text
        .lines
        .iter()
        .filter_map(|l| {
            Some((
                clean(&l.label),
                value_runs(screen, &l.value, text.value_color)?,
            ))
        })
        .collect();
    if shown.is_empty() && !text.lines.is_empty() {
        return None;
    }
    let labels = shown.iter().map(|(l, _)| width(l)).max().unwrap_or(0);
    // Labels take at most half, so that the values keep some room.
    let labels = (labels + u16::from(labels > 0)).min(inner / 2);

    // A row: the label column if its line has a label (empty on the rows after the first), the
    // value, and the length of both.
    let mut rows: Vec<(Option<&str>, Vec<Run>, u16)> = Vec::new();
    for (label, runs) in &shown {
        let beside = !label.is_empty() && labels > 0;
        let indent = if beside { labels } else { 0 };
        let lines = wrap(runs, inner.saturating_sub(indent).max(1));
        for (i, line) in lines.into_iter().enumerate() {
            let label = beside.then(|| if i == 0 { cut(label, labels) } else { "" });
            let length = indent + line.iter().map(|r| width(&r.0)).sum::<u16>();
            rows.push((label, line, length));
        }
    }
    // Labelled rows move together, so that their values stay in one column.
    let labelled = rows
        .iter()
        .filter(|r| r.0.is_some())
        .map(|r| r.2)
        .max()
        .unwrap_or(0);

    let title = clean(&text.title);
    let own_line = u16::from(frame.is_none() && !title.is_empty());
    let content = (rows.len() as u16).max(1) + own_line;
    let edge_rows = u16::from(frame.is_some());
    let tall = (content + 2 * edge_rows).max(piece.height);

    let ink = |role, bold| Cell {
        role,
        bold,
        fill: text.fill,
        ..Cell::BLANK
    };
    let mut canvas = Canvas::new(wide);
    for row in 0..tall {
        for col in 0..wide {
            canvas.set(col, row, ink(ColorRole::Text, false));
        }
    }
    if let Some([top_left, top_right, bottom_left, bottom_right, across, down]) = frame {
        let edge = ink(text.border_color, false);
        for row in 1..tall - 1 {
            canvas.put(0, row, &down.to_string(), edge);
            canvas.put(wide - 1, row, &down.to_string(), edge);
        }
        let middle = across.to_string().repeat(usize::from(wide - 2));
        canvas.put(0, 0, &format!("{top_left}{middle}{top_right}"), edge);
        canvas.put(
            0,
            tall - 1,
            &format!("{bottom_left}{middle}{bottom_right}"),
            edge,
        );
        // Five columns are the corners, a stroke and the space around the title.
        if !title.is_empty() && wide >= 8 {
            let at = canvas.put(2, 0, " ", edge);
            let at = canvas.put(at, 0, cut(&title, wide - 5), ink(text.title_color, true));
            canvas.put(at, 0, " ", edge);
        }
    } else if own_line == 1 {
        canvas.put(0, 0, &title, ink(text.title_color, true));
    }

    let top = edge_rows + own_line;
    for (y, (label, line, length)) in rows.into_iter().enumerate() {
        let y = top + y as u16;
        let length = if label.is_some() { labelled } else { length };
        let offset = match align {
            TextAlign::Left => 0,
            TextAlign::Center => inner.saturating_sub(length) / 2,
            TextAlign::Right => inner.saturating_sub(length),
        };
        let start = pad + offset;
        let mut x = start;
        if let Some(label) = label {
            canvas.put(x, y, label, ink(text.label_color, false));
            x = start + labels;
        }
        for (run, color, bold) in line {
            x = canvas.put(x, y, &run, ink(color, bold));
        }
    }
    Some(canvas)
}
