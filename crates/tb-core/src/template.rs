//! Start screen templates: text boxes and art placed on the character grid.

use serde::{Deserialize, Serialize};

use crate::color::ColorRole;
use crate::geom::GridSize;
use crate::id::{ArtId, PieceId, TemplateId};

/// Columns of the wide window that the wide size's piece positions are designed for.
pub const DESIGN_COLUMNS: u16 = 112;
/// Columns and rows of the window that the large size is designed for (BH-start-53).
pub const LARGE_COLUMNS: u16 = 200;
pub const LARGE_ROWS: u16 = 56;
/// The narrowest window of the large size.
pub const LARGE_FROM: u16 = 160;
/// Below this width a template that stacks puts its pieces in one column.
pub const STACK_COLUMNS: u16 = 58;
pub const MAX_PIECES: usize = 14;
pub const MAX_BOX_LINES: usize = 16;
/// The largest [`Piece::x`], `y`, `width` and `height`.
pub const MAX_PIECE_X: u16 = LARGE_COLUMNS;
pub const MAX_PIECE_Y: u16 = 200;
pub const MAX_PIECE_WIDTH: u16 = LARGE_COLUMNS;
pub const MAX_PIECE_HEIGHT: u16 = 60;
/// The most columns that the user can let a picture grow to in a wide window.
pub const MAX_WIDEST: u16 = 400;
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
    /// Stops at `max_width_px`.
    MaxWidth,
    /// Always one column.
    Stacked,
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
    Center,
    #[default]
    Left,
}

/// Where the start screen stands in a window that is wider than its size is designed for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Anchor {
    /// Pictures take the free width at both sides, text boxes stay where they were put, and a
    /// maximum width is centred: that of every template saved by 0.6.0 and older, where the text
    /// boxes moved apart too.
    Spread,
    /// Together at the left edge.
    #[default]
    Left,
    /// Together in the middle.
    Center,
}

impl Anchor {
    fn of_old_files() -> Self {
        Self::Spread
    }

    fn is_spread(&self) -> bool {
        *self == Self::Spread
    }
}

/// What the pictures of a size that fills the window do in one wider than it is designed for
/// (BH-start-48, BH-start-49).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WideArt {
    /// They grow to the edge or to the next piece. What is too tall for the window is cropped.
    #[default]
    Crop,
    /// They grow as far as they fit whole.
    Whole,
}

impl WideArt {
    fn is_crop(&self) -> bool {
        *self == Self::Crop
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub mode: LayoutMode,
    pub max_width_px: u16,
    pub stack_when_small: bool,
    pub stack_align: StackAlign,
    #[serde(
        default = "Anchor::of_old_files",
        skip_serializing_if = "Anchor::is_spread"
    )]
    pub anchor: Anchor,
    /// An older version drops it without harm.
    #[serde(default, skip_serializing_if = "WideArt::is_crop")]
    pub wide_art: WideArt,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            mode: LayoutMode::Responsive,
            max_width_px: 720,
            stack_when_small: true,
            stack_align: StackAlign::Left,
            anchor: Anchor::Left,
            wide_art: WideArt::Crop,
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
    #[serde(alias = "terminal_size")]
    TerminalSize,
    #[serde(alias = "theme_name")]
    ThemeName,
    Date,
    Tip,
    #[serde(alias = "color_dots")]
    ColorDots,
    #[serde(alias = "cpu_use")]
    CpuUse,
    #[serde(alias = "cpu_temp")]
    CpuTemp,
    #[serde(alias = "gpu_use")]
    GpuUse,
    #[serde(alias = "gpu_temp")]
    GpuTemp,
    #[serde(alias = "net_down")]
    NetDown,
    #[serde(alias = "net_up")]
    NetUp,
    #[serde(alias = "net_received")]
    NetReceived,
    #[serde(alias = "net_sent")]
    NetSent,
    #[serde(alias = "disk_name")]
    DiskName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineValue {
    Field(Field),
    Text(String),
    /// The first line of what a command of the user prints (BH-start-39). The text is what the
    /// user allows: it runs only once exactly this has been allowed on this computer (BR-start-40).
    Command(String),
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

/// The rows and columns that are cut off each side of a piece of art.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crop {
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

impl Crop {
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// The crop that leaves at least one cell of art of `size`. The left and top sides win.
    pub fn within(self, size: GridSize) -> Self {
        let left = self.left.min(size.cols.saturating_sub(1));
        let top = self.top.min(size.rows.saturating_sub(1));
        Self {
            left,
            top,
            right: self.right.min(size.cols.saturating_sub(left + 1)),
            bottom: self.bottom.min(size.rows.saturating_sub(top + 1)),
        }
    }

    /// What is left of art of `size`.
    pub fn of(self, size: GridSize) -> GridSize {
        let crop = self.within(size);
        GridSize::new(
            size.cols.saturating_sub(crop.left + crop.right),
            size.rows.saturating_sub(crop.top + crop.bottom),
        )
    }

    /// The same part of the picture in another size of it.
    pub fn scaled(self, from: GridSize, to: GridSize) -> Self {
        if from == to {
            return self.within(to);
        }
        let part = |v: u16, to: u16, from: u16| {
            let v = (u32::from(v) * u32::from(to) + u32::from(from) / 2) / u32::from(from.max(1));
            u16::try_from(v).unwrap_or(u16::MAX)
        };
        Self {
            left: part(self.left, to.cols, from.cols),
            top: part(self.top, to.rows, from.rows),
            right: part(self.right, to.cols, from.cols),
            bottom: part(self.bottom, to.rows, from.rows),
        }
        .within(to)
    }
}

/// The size a picture is drawn at, in cells, before it is cropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArtSize {
    pub columns: u16,
    pub rows: u16,
}

impl ArtSize {
    pub const MIN_COLUMNS: u16 = 8;
    pub const MIN_ROWS: u16 = 3;
    /// Columns or rows. A size can be much larger than the largest piece: a picture that is
    /// cropped to a strip is drawn at its whole size first.
    pub const MAX_CELLS: u16 = 2000;

    /// Within the smallest picture and the largest one.
    pub fn new(columns: u16, rows: u16) -> Self {
        Self {
            columns: columns.clamp(Self::MIN_COLUMNS, Self::MAX_CELLS),
            rows: rows.clamp(Self::MIN_ROWS, Self::MAX_CELLS),
        }
    }

    pub fn cells(self) -> GridSize {
        GridSize::new(self.columns, self.rows)
    }
}

/// A border round a picture, with an optional title in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtFrame {
    /// Shown in the border. Empty for none.
    pub title: String,
    pub border: LineStyle,
    pub border_color: ColorRole,
    pub title_color: ColorRole,
}

impl ArtFrame {
    /// Where the picture sits inside the frame: past the border and one blank cell from the left,
    /// and past the border from the top. The frame takes as much again on the far sides.
    pub const INSET: GridSize = GridSize::new(2, 1);

    /// A frame whose border is [`LineStyle::None`] draws nothing.
    pub fn is_drawn(&self) -> bool {
        self.border != LineStyle::None
    }
}

impl Default for ArtFrame {
    fn default() -> Self {
        Self {
            title: String::new(),
            border: LineStyle::Thin,
            border_color: ColorRole::Faint,
            title_color: ColorRole::Text,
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
        /// In cells of the piece that `source` names, or of `size`; a smaller version shows the
        /// same part.
        #[serde(default, skip_serializing_if = "Crop::is_none")]
        crop: Crop,
        /// `None`: the size it was drawn in.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<ArtSize>,
        /// Round the picture; the piece's own rectangle then counts the frame too.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<ArtFrame>,
        /// The most columns the piece grows to in a wider window (BH-start-50). `None`: to the edge
        /// for a detailed picture, and not at all for a simple one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        widest: Option<u16>,
    },
    Text(TextBox),
}

impl PieceKind {
    /// Where the picture sits in the piece's rectangle: [`ArtFrame::INSET`] under a drawn frame,
    /// in its corner for text and for no frame.
    pub fn inset(&self) -> GridSize {
        match self {
            Self::Art {
                frame: Some(frame), ..
            } if frame.is_drawn() => ArtFrame::INSET,
            _ => GridSize::new(0, 0),
        }
    }

    /// The size of the piece's rectangle round a picture of size `picture`.
    pub fn outer(&self, picture: GridSize) -> GridSize {
        let inset = self.inset();
        GridSize::new(
            picture.cols.saturating_add(2 * inset.cols),
            picture.rows.saturating_add(2 * inset.rows),
        )
    }

    /// The room for the picture in a piece's rectangle of size `outer`: nothing where the frame
    /// takes it all.
    pub fn inner(&self, outer: GridSize) -> GridSize {
        let inset = self.inset();
        GridSize::new(
            outer.cols.saturating_sub(2 * inset.cols),
            outer.rows.saturating_sub(2 * inset.rows),
        )
    }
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

/// Which of a template's four sizes a view takes, by its own width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SizeClass {
    Large,
    Wide,
    Medium,
    Small,
}

impl SizeClass {
    pub fn of(columns: u16) -> Self {
        match columns {
            LARGE_FROM.. => Self::Large,
            100.. => Self::Wide,
            60.. => Self::Medium,
            _ => Self::Small,
        }
    }

    /// The columns that `x` and `width` of this size's own pieces count in.
    pub fn design_columns(self) -> u16 {
        match self {
            Self::Large => LARGE_COLUMNS,
            Self::Wide => DESIGN_COLUMNS,
            Self::Medium => 76,
            Self::Small => 44,
        }
    }
}

/// One value for each [`SizeClass`] but the large one, which takes the wide value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    default,
    bound(deserialize = "T: Deserialize<'de>, PerSize<T>: Default")
)]
pub struct PerSize<T> {
    pub wide: T,
    pub medium: T,
    pub small: T,
}

impl<T> PerSize<T> {
    pub fn get(&self, size: SizeClass) -> &T {
        match size {
            SizeClass::Large | SizeClass::Wide => &self.wide,
            SizeClass::Medium => &self.medium,
            SizeClass::Small => &self.small,
        }
    }
}

/// A large, medium or small size with its own layout and pieces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrangement {
    pub layout: Layout,
    pub pieces: Vec<Piece>,
}

/// What one size of a template is drawn from.
#[derive(Debug, Clone, Copy)]
pub struct Arranged<'a> {
    pub layout: &'a Layout,
    pub pieces: &'a [Piece],
    pub design_columns: u16,
    /// The size has no arrangement of its own and follows the wide one.
    pub automatic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "TemplateFile", into = "TemplateFile")]
pub struct Template {
    pub id: TemplateId,
    pub name: String,
    /// One line on what it shows. Empty for none.
    pub note: String,
    /// The wide size's, as `pieces` is.
    pub layout: Layout,
    /// The order is the stacking order on small windows.
    pub pieces: Vec<Piece>,
    /// `None`: automatic, which is the wide size with its pictures grown (BH-start-53).
    pub large: Option<Arrangement>,
    /// `None`: automatic.
    pub medium: Option<Arrangement>,
    /// `None`: automatic.
    pub small: Option<Arrangement>,
}

impl Template {
    /// A template whose large, medium and small sizes are automatic.
    pub fn new(
        id: TemplateId,
        name: impl Into<String>,
        layout: Layout,
        pieces: Vec<Piece>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            note: String::new(),
            layout,
            pieces,
            large: None,
            medium: None,
            small: None,
        }
    }

    /// The commands that the boxes on screen ask to run, in any size, each once.
    pub fn commands(&self) -> Vec<&str> {
        let pieces = self.own_sizes().flat_map(|own| &own.pieces);
        let lines = self
            .pieces
            .iter()
            .chain(pieces)
            .filter_map(|p| match &p.kind {
                PieceKind::Text(text) if p.visible => Some(&text.lines),
                _ => None,
            });
        let mut commands = Vec::new();
        for line in lines.flatten() {
            if let LineValue::Command(command) = &line.value
                && !command.trim().is_empty()
                && !commands.contains(&command.as_str())
            {
                commands.push(command.as_str());
            }
        }
        commands
    }

    /// The large, medium and small sizes that have an arrangement of their own.
    pub fn own_sizes(&self) -> impl Iterator<Item = &Arrangement> {
        let own = [&self.large, &self.medium, &self.small];
        own.into_iter().flatten()
    }

    /// The size that a window of `columns` is drawn as: that of its width, but the wide one where
    /// the large size is automatic. Its [`SizeClass::design_columns`] are those the pieces take.
    pub fn drawn(&self, columns: u16) -> SizeClass {
        match SizeClass::of(columns) {
            SizeClass::Large if self.large.is_none() => SizeClass::Wide,
            size => size,
        }
    }

    pub fn at(&self, size: SizeClass) -> Arranged<'_> {
        let own = match size {
            SizeClass::Large => self.large.as_ref(),
            SizeClass::Wide => None,
            SizeClass::Medium => self.medium.as_ref(),
            SizeClass::Small => self.small.as_ref(),
        };
        match own {
            Some(own) => Arranged {
                layout: &own.layout,
                pieces: &own.pieces,
                design_columns: size.design_columns(),
                automatic: false,
            },
            None => Arranged {
                layout: &self.layout,
                pieces: &self.pieces,
                design_columns: DESIGN_COLUMNS,
                automatic: size != SizeClass::Wide,
            },
        }
    }
}

/// A template as the settings file holds it. With every size automatic this is the 0.5.0 form. With
/// an own size the mode is one that 0.4.0 to 0.5.0 do not know, so that they leave the whole
/// template alone and write it back as it was. An anchor or a crop does the same for 0.6.0, a
/// picture size for 1.0.0-beta.1, a frame for 1.0.0-beta.2, and a large size for 1.1.0, which
/// would read the rest and drop the large size on save. A note is plain text that an older version
/// drops without harm.
#[derive(Serialize, Deserialize)]
struct TemplateFile {
    id: TemplateId,
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    note: String,
    layout: FileLayout,
    pieces: Vec<Piece>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    large: Option<Arrangement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    medium: Option<Arrangement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    small: Option<Arrangement>,
}

#[derive(Serialize, Deserialize)]
struct FileLayout {
    mode: FileMode,
    /// The real mode when `mode` is not the name of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wide_mode: Option<LayoutMode>,
    max_width_px: u16,
    stack_when_small: bool,
    stack_align: StackAlign,
    #[serde(
        default = "Anchor::of_old_files",
        skip_serializing_if = "Anchor::is_spread"
    )]
    anchor: Anchor,
    #[serde(default, skip_serializing_if = "WideArt::is_crop")]
    wide_art: WideArt,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FileMode {
    Responsive,
    MaxWidth,
    Stacked,
    BySize,
    /// Some size has an [`Anchor`] or a [`Crop`].
    Anchored,
    /// Some picture has an [`ArtSize`].
    Sized,
    /// Some picture has an [`ArtFrame`].
    Framed,
    /// The large size is own.
    Large,
}

impl From<TemplateFile> for Template {
    fn from(file: TemplateFile) -> Self {
        let mode = match file.layout.mode {
            FileMode::Responsive => LayoutMode::Responsive,
            FileMode::MaxWidth => LayoutMode::MaxWidth,
            FileMode::Stacked => LayoutMode::Stacked,
            FileMode::BySize
            | FileMode::Anchored
            | FileMode::Sized
            | FileMode::Framed
            | FileMode::Large => file.layout.wide_mode.unwrap_or_default(),
        };
        Self {
            id: file.id,
            name: file.name,
            note: file.note,
            layout: Layout {
                mode,
                max_width_px: file.layout.max_width_px,
                stack_when_small: file.layout.stack_when_small,
                stack_align: file.layout.stack_align,
                anchor: file.layout.anchor,
                wide_art: file.layout.wide_art,
            },
            pieces: file.pieces,
            large: file.large,
            medium: file.medium,
            small: file.small,
        }
    }
}

impl From<Template> for TemplateFile {
    fn from(template: Template) -> Self {
        let real = template.layout.mode;
        let cropped = |p: &Piece| matches!(&p.kind, PieceKind::Art { crop, .. } if !crop.is_none());
        let framed = |p: &Piece| matches!(p.kind, PieceKind::Art { frame: Some(_), .. });
        let sized = |p: &Piece| matches!(p.kind, PieceKind::Art { size: Some(_), .. });
        let arranged = || {
            let own = template.own_sizes();
            own.map(|own| (&own.layout, &own.pieces))
                .chain([(&template.layout, &template.pieces)])
        };
        let anchored = arranged()
            .any(|(layout, pieces)| !layout.anchor.is_spread() || pieces.iter().any(cropped));
        // Before the others: a version that knows them would still drop the large size.
        let (mode, wide_mode) = if template.large.is_some() {
            (FileMode::Large, Some(real))
        } else if arranged().any(|(_, pieces)| pieces.iter().any(framed)) {
            (FileMode::Framed, Some(real))
        } else if arranged().any(|(_, pieces)| pieces.iter().any(sized)) {
            (FileMode::Sized, Some(real))
        } else if anchored {
            (FileMode::Anchored, Some(real))
        } else if template.medium.is_some() || template.small.is_some() {
            (FileMode::BySize, Some(real))
        } else {
            let mode = match real {
                LayoutMode::Responsive => FileMode::Responsive,
                LayoutMode::MaxWidth => FileMode::MaxWidth,
                LayoutMode::Stacked => FileMode::Stacked,
            };
            (mode, None)
        };
        Self {
            id: template.id,
            name: template.name,
            note: template.note,
            layout: FileLayout {
                mode,
                wide_mode,
                max_width_px: template.layout.max_width_px,
                stack_when_small: template.layout.stack_when_small,
                stack_align: template.layout.stack_align,
                anchor: template.layout.anchor,
                wide_art: template.layout.wide_art,
            },
            pieces: template.pieces,
            large: template.large,
            medium: template.medium,
            small: template.small,
        }
    }
}
