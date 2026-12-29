//! Sizes and positions on the character grid.

/// The width of a cell of the bundled font (JetBrains Mono), in em.
pub const CELL_ADVANCE: f32 = 0.6;

/// A size in character cells.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct GridSize {
    pub cols: u16,
    pub rows: u16,
}

impl GridSize {
    pub const fn new(cols: u16, rows: u16) -> Self {
        Self { cols, rows }
    }

    pub const fn cells(self) -> usize {
        self.cols as usize * self.rows as usize
    }
}

/// A cell position, zero based from the top left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CellPos {
    pub col: u16,
    pub row: u16,
}

impl CellPos {
    pub const fn new(col: u16, row: u16) -> Self {
        Self { col, row }
    }
}

/// A rectangle of cells.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CellRect {
    pub origin: CellPos,
    pub size: GridSize,
}

/// A size in physical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct PixelSize {
    pub width: u32,
    pub height: u32,
}
