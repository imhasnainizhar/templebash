//! Start screen templates: text boxes and art placed on the character grid.

use serde::{Deserialize, Serialize};

use crate::color::ColorRole;
use crate::id::{ArtId, PieceId, TemplateId};

/// Columns of the wide window that piece positions are designed for.
pub const DESIGN_COLUMNS: u16 = 112;
/// Below this width a template that stacks puts its pieces in one column.
pub const STACK_COLUMNS: u16 = 58;
pub const MAX_PIECES: usize = 14;
pub const MAX_BOX_LINES: usize = 16;
/// The largest [`Piece::x`], `y`, `width` and `height`.
pub const MAX_PIECE_X: u16 = 170;
pub const MAX_PIECE_Y: u16 = 200;
pub const MAX_PIECE_WIDTH: u16 = 170;
pub const MAX_PIECE_HEIGHT: u16 = 60;
/// The smallest and the largest [`Layout::max_width_px`].
pub const MIN_LAYOUT_WIDTH_PX: u16 = 360;
pub const MAX_LAYOUT_WIDTH_PX: u16 = 960;

/// Line styles of borders and dividers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineStyle {
    #[default]
    None,
    Thin,
    Rounded,
    Heavy,
    Dashed,
    Double,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    /// Fills the window.
    #[default]
    Responsive,
    /// Stops at `max_width_px` and centres.
    MaxWidth,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// How pieces sit when they are stacked in one column.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StackAlign {
    #[default]
    Center,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub mode: LayoutMode,
    pub max_width_px: u16,
    pub stack_when_small: bool,
    pub stack_align: StackAlign,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            mode: LayoutMode::Responsive,
            max_width_px: 720,
            stack_when_small: true,
            stack_align: StackAlign::Center,
        }
    }
}

/// The characters an art piece is drawn with when it is made from an image.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Charset {
    #[default]
    Ascii,
    Blocks,
    Dots,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtSource {
    /// The active theme's art.
    #[default]
    Theme,
    Piece(ArtId),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtColor {
    /// The colours stored in the piece.
    #[default]
    Theme,
    Role(ColorRole),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    #[default]
    None,
    Soft,
    Solid,
}

/// A live value on the start screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    /// App name and version.
    App,
    Greeting,
    User,
    Host,
    Os,
    Kernel,
    Shell,
    Cpu,
    Gpu,
    Memory,
    Disk,
    Uptime,
    Load,
    Processes,
    TerminalSize,
    ThemeName,
    Date,
    Tip,
    ColorDots,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineValue {
    Field(Field),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoxLine {
    /// Empty for no label.
    pub label: String,
    pub value: LineValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextBox {
    /// Shown in the border. Empty for none.
    pub title: String,
    pub border: LineStyle,
    pub fill: Fill,
    pub border_color: ColorRole,
    pub title_color: ColorRole,
    pub label_color: ColorRole,
    pub value_color: ColorRole,
    pub align: TextAlign,
    pub lines: Vec<BoxLine>,
}

impl Default for TextBox {
    fn default() -> Self {
        Self {
            title: String::new(),
            border: LineStyle::None,
            fill: Fill::None,
            border_color: ColorRole::Faint,
            title_color: ColorRole::Text,
            label_color: ColorRole::Dim,
            value_color: ColorRole::Text,
            align: TextAlign::Left,
            lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceKind {
    Art {
        source: ArtSource,
        charset: Charset,
        color: ArtColor,
    },
    Text(TextBox),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub id: PieceId,
    pub visible: bool,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    /// 0 fits a text box to its content.
    pub height: u16,
    pub kind: PieceKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Template {
    pub id: TemplateId,
    pub name: String,
    pub layout: Layout,
    /// The order is the stacking order on small windows.
    pub pieces: Vec<Piece>,
}
