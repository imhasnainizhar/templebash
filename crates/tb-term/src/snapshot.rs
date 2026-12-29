//! The grid of `alacritty_terminal` as a `GridSnapshot`.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell as TermCell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, CursorShape as TermShape, NamedColor};
use tb_core::color::Rgb;
use tb_core::geom::{CellPos, GridSize};
use tb_core::grid::{
    Attrs, Cell, CellColor, CellWidth, CursorState, GridSnapshot, Selection, Underline,
};
use tb_core::theme::CursorShape;

use crate::MARKS_MAX;

fn color(color: Color, colors: &Colors) -> CellColor {
    let index = match color {
        Color::Spec(c) => {
            return CellColor::Rgb(Rgb {
                r: c.r,
                g: c.g,
                b: c.b,
            });
        }
        Color::Indexed(i) => usize::from(i),
        Color::Named(name) => name as usize,
    };
    // A colour that the program redefined with OSC 4, 10 or 11.
    if let Some(c) = colors[index] {
        return CellColor::Rgb(Rgb {
            r: c.r,
            g: c.g,
            b: c.b,
        });
    }
    match color {
        Color::Indexed(i) => CellColor::Indexed(i),
        _ => {
            let dim = NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize;
            match u8::try_from(index) {
                Ok(ansi) => CellColor::Indexed(ansi),
                // The cell also carries the dim attribute.
                Err(_) if dim.contains(&index) => {
                    CellColor::Indexed((index - NamedColor::DimBlack as usize) as u8)
                }
                Err(_) => CellColor::Default,
            }
        }
    }
}

fn cell(from: &TermCell, colors: &Colors) -> Cell {
    let flags = from.flags;
    let mut attrs = Attrs::empty();
    for (flag, attr) in [
        (Flags::BOLD, Attrs::BOLD),
        (Flags::DIM, Attrs::DIM),
        (Flags::ITALIC, Attrs::ITALIC),
        (Flags::STRIKEOUT, Attrs::STRIKEOUT),
        (Flags::INVERSE, Attrs::INVERSE),
        (Flags::HIDDEN, Attrs::HIDDEN),
    ] {
        attrs.set(attr, flags.contains(flag));
    }
    let underline = [
        (Flags::UNDERLINE, Underline::Single),
        (Flags::DOUBLE_UNDERLINE, Underline::Double),
        (Flags::UNDERCURL, Underline::Curly),
        (Flags::DOTTED_UNDERLINE, Underline::Dotted),
        (Flags::DASHED_UNDERLINE, Underline::Dashed),
    ]
    .into_iter()
    .find(|(flag, _)| flags.contains(*flag))
    .map_or(Underline::None, |(_, u)| u);
    let width = if flags.contains(Flags::WIDE_CHAR) {
        CellWidth::Wide
    } else if flags.contains(Flags::WIDE_CHAR_SPACER) {
        CellWidth::Spacer
    } else if flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
        CellWidth::LeadingSpacer
    } else {
        CellWidth::Narrow
    };
    Cell {
        // The grid keeps a tab in its first cell.
        ch: if from.c.is_control() { ' ' } else { from.c },
        // Alternate screen rows that a resize brought back may not be trimmed yet.
        combining: from
            .zerowidth()
            .map(|z| z.iter().take(MARKS_MAX).collect::<String>().into()),
        fg: color(from.fg, colors),
        bg: color(from.bg, colors),
        attrs,
        underline,
        underline_color: from.underline_color().map(|c| color(c, colors)),
        width,
    }
}

pub(crate) fn take<T: EventListener>(term: &Term<T>) -> GridSnapshot {
    let grid = term.grid();
    let size = GridSize::new(grid.columns() as u16, grid.screen_lines() as u16);
    let offset = grid.display_offset();
    let mut out = GridSnapshot::blank(size);
    for row in 0..size.rows {
        let line = &grid[Line(i32::from(row) - offset as i32)];
        for col in 0..size.cols {
            if let Some(to) = out.cell_mut(CellPos::new(col, row)) {
                *to = cell(&line[Column(usize::from(col))], term.colors());
            }
        }
    }

    let cursor = grid.cursor.point;
    let row = cursor.line.0 + offset as i32;
    let visible = term.mode().contains(TermMode::SHOW_CURSOR) && row < i32::from(size.rows);
    // The configured default shape is `Hidden`, which no program can ask for.
    let style = term.cursor_style();
    let shape = match style.shape {
        TermShape::Block | TermShape::HollowBlock => Some(CursorShape::Block),
        TermShape::Underline => Some(CursorShape::Underline),
        TermShape::Beam => Some(CursorShape::Bar),
        TermShape::Hidden => None,
    };
    out.cursor = CursorState {
        pos: CellPos::new(
            cursor.column.0 as u16,
            row.min(i32::from(size.rows) - 1) as u16,
        ),
        visible,
        shape,
        blink: shape.map(|_| style.blinking),
    };
    out.selection = selection(term, size);
    out.scroll_offset = offset;
    out.history_len = grid.history_size();
    out.alt_screen = term.mode().contains(TermMode::ALT_SCREEN);
    out
}

/// The part of the selection that is on the screen.
fn selection<T>(term: &Term<T>, size: GridSize) -> Option<Selection> {
    let range = term.selection.as_ref()?.to_range(term)?;
    let offset = term.grid().display_offset() as i32;
    let (first, last) = (range.start.line.0 + offset, range.end.line.0 + offset);
    if last < 0 || first >= i32::from(size.rows) {
        return None;
    }
    let (bottom, right) = (size.rows - 1, size.cols - 1);
    let start = if first < 0 {
        let col = if range.is_block {
            range.start.column.0 as u16
        } else {
            0
        };
        CellPos::new(col, 0)
    } else {
        CellPos::new(range.start.column.0 as u16, first as u16)
    };
    let end = if last > i32::from(bottom) {
        let col = if range.is_block {
            range.end.column.0 as u16
        } else {
            right
        };
        CellPos::new(col, bottom)
    } else {
        CellPos::new(range.end.column.0 as u16, last as u16)
    };
    Some(Selection {
        start,
        end,
        block: range.is_block,
    })
}
