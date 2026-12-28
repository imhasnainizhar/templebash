//! The character grid that views and chrome hand to the renderer.

use bitflags::bitflags;

use crate::color::{ColorRole, Rgb};
use crate::geom::{CellPos, GridSize};
use crate::theme::CursorShape;

/// A cell colour before the theme is applied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CellColor {
    /// The theme's text colour as foreground, its background as background.
    #[default]
    Default,
    /// The 256 colour palette. 0 to 15 are the theme's ANSI colours.
    Indexed(u8),
    Rgb(Rgb),
    /// A theme colour that programs cannot name. Used by chrome.
    Role(ColorRole),
    /// The theme's raised surface, for soft fills.
    Surface,
    /// The theme's higher surface, for solid fills.
    SurfaceHigh,
}

bitflags! {
    /// Text attributes of a cell.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    pub struct Attrs: u8 {
        const BOLD = 1;
        const DIM = 1 << 1;
        const ITALIC = 1 << 2;
        const STRIKEOUT = 1 << 3;
        const INVERSE = 1 << 4;
        const HIDDEN = 1 << 5;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

/// How a cell takes part in a character's width.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CellWidth {
    #[default]
    Narrow,
    /// The character covers this cell and the next.
    Wide,
    /// The second cell of a wide character. Draws its background only.
    Spacer,
    /// Padding at the end of a row, before a wide character that wrapped.
    LeadingSpacer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// A space for an empty cell.
    pub ch: char,
    /// Combining characters that follow `ch`.
    pub combining: Option<Box<str>>,
    pub fg: CellColor,
    pub bg: CellColor,
    pub attrs: Attrs,
    pub underline: Underline,
    /// `None` underlines in the foreground colour.
    pub underline_color: Option<CellColor>,
    pub width: CellWidth,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            combining: None,
            fg: CellColor::Default,
            bg: CellColor::Default,
            attrs: Attrs::empty(),
            underline: Underline::None,
            underline_color: None,
            width: CellWidth::Narrow,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CursorState {
    pub pos: CellPos,
    /// False when the program hid it or it is scrolled out of the snapshot.
    pub visible: bool,
    /// The shape a program asked for. `None` follows the user's setting.
    pub shape: Option<CursorShape>,
    /// The blink a program asked for. `None` follows the user's setting.
    pub blink: Option<bool>,
}

/// The selected part of a snapshot, both ends included, `start` before `end` in reading order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub start: CellPos,
    pub end: CellPos,
    /// A rectangle instead of running text.
    pub block: bool,
}

/// What one grid shows at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridSnapshot {
    size: GridSize,
    cells: Vec<Cell>,
    pub cursor: CursorState,
    pub selection: Option<Selection>,
    /// Lines scrolled up from the bottom.
    pub scroll_offset: usize,
    /// Lines kept above the screen.
    pub history_len: usize,
    /// A full screen program owns the screen.
    pub alt_screen: bool,
}

impl GridSnapshot {
    /// A grid of empty cells with a hidden cursor.
    pub fn blank(size: GridSize) -> Self {
        Self {
            size,
            cells: vec![Cell::default(); size.cells()],
            cursor: CursorState::default(),
            selection: None,
            scroll_offset: 0,
            history_len: 0,
            alt_screen: false,
        }
    }

    pub fn size(&self) -> GridSize {
        self.size
    }

    /// All cells, row by row.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn cell(&self, pos: CellPos) -> Option<&Cell> {
        self.index(pos).map(|i| &self.cells[i])
    }

    pub fn cell_mut(&mut self, pos: CellPos) -> Option<&mut Cell> {
        self.index(pos).map(|i| &mut self.cells[i])
    }

    fn index(&self, pos: CellPos) -> Option<usize> {
        (pos.col < self.size.cols && pos.row < self.size.rows)
            .then(|| usize::from(pos.row) * usize::from(self.size.cols) + usize::from(pos.col))
    }
}
