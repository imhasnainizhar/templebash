//! The start screen as a grid of characters and colour roles: the art and the text boxes of a
//! template, drawn where [`crate::layout`] puts them.

mod pictures;
mod view;

use std::collections::HashMap;

use crate::art::{self, TextArt};
use crate::color::ColorRole;
use crate::geom::{CellRect, GridSize};
use crate::id::{ArtId, PieceId};
use crate::layout::{self, Placed};
use crate::settings::DEFAULT_NARROWEST_BOX;
use crate::template::{
    ArtColor, ArtSize, ArtSource, Crop, Field, Fill, LARGE_COLUMNS, LARGE_ROWS, LineStyle,
    LineValue, Piece, PieceKind, SizeClass, StackAlign, Template, TextAlign, TextBox, WideArt,
};

use pictures::{Base, grown, widest};
pub use pictures::{cropped, fit_readable, may_crop};
pub use view::{InView, in_view, size_in_view};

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
    /// Milliseconds that moving art has been running. 0 shows its first frame.
    pub time_ms: u64,
}

/// What the lines with a command show, by the command's exact text. A command without an entry is
/// not allowed, and its line says so (BR-start-40). `None` is an allowed command with nothing to
/// show: its line is left out. `Some` is what it printed, of which the first line is shown.
pub type CommandValues = HashMap<String, Option<String>>;

/// What the line of a command without an entry in [`CommandValues`] says.
const NOT_ALLOWED: &str = "command not allowed";
/// The most characters of a command's line that are shown.
const MAX_COMMAND_CHARS: usize = 256;

/// The values that lines are drawn with.
#[derive(Clone, Copy)]
struct Values<'a> {
    fields: &'a HashMap<Field, String>,
    commands: &'a CommandValues,
}

/// The piece `id` of the user's art or, without one, of the library.
fn find<'a>(own_art: &'a [TextArt], id: &ArtId) -> Option<&'a TextArt> {
    let own = own_art.iter().find(|a| &a.id == id);
    own.or_else(|| art::find(id))
}

impl Screen<'_> {
    fn art(&self, id: &ArtId) -> Option<&TextArt> {
        find(self.own_art, id)
    }

    /// `id`, or the first of its smaller versions of which the part that `crop` leaves is `width`
    /// columns or less and leaves the prompt and the line before it on the screen (BR-start-03,
    /// BR-start-09). `crop` is that of `whole`; the one returned is that of the piece found. Where
    /// none is narrow enough and `may_crop`, the last one is cropped to `width` (BH-start-45).
    fn fitting(
        &self,
        id: &ArtId,
        whole: &ArtId,
        crop: Crop,
        width: u16,
        kind: &PieceKind,
        may_crop: bool,
    ) -> Option<(&TextArt, Crop)> {
        let whole = self.art(whole)?;
        let mut art = self.art(id)?;
        let low = |part| kind.outer(part).rows.saturating_add(2) <= self.rows;
        // A bounded walk, so that two pieces that name each other cannot loop.
        for _ in 0..8 {
            let crop = whole.crop_in(crop, art);
            let part = crop.of(art.cells());
            if part.cols <= width && low(part) {
                return Some((art, crop));
            }
            let Some(smaller) = art.fallback.as_ref().and_then(|id| self.art(id)) else {
                break;
            };
            art = smaller;
        }
        let crop = cropped(art, whole.crop_in(crop, art), width).filter(|_| may_crop)?;
        low(crop.of(art.cells())).then_some((art, crop))
    }
}

/// `size` within the limits of [`ArtSize`], with the same part of the picture cropped.
fn bounded(size: ArtSize, crop: Crop) -> (ArtSize, Crop) {
    let held = ArtSize::new(size.columns, size.rows);
    if held == size {
        return (size, crop);
    }
    (held, crop.scaled(size.cells(), held.cells()))
}

/// The size a picture of the user's chosen `size` is drawn at in `width` columns and `rows` rows,
/// and its crop there: the same proportions, smaller where it does not fit. `None` where not even
/// the smallest picture does.
pub fn fit(size: ArtSize, crop: Crop, width: u16, rows: u16) -> Option<(ArtSize, Crop)> {
    let (size, crop) = bounded(size, crop);
    let part = crop.of(size.cells());
    // The prompt and the line before it stay on the screen (BR-start-03).
    let rows = rows.saturating_sub(2);
    if part.cols <= width && part.rows <= rows {
        return Some((size, crop.within(size.cells())));
    }
    let shrink = (f32::from(width) / f32::from(part.cols.max(1)))
        .min(f32::from(rows) / f32::from(part.rows.max(1)));
    let less = |v: u16| (f32::from(v) * shrink).floor() as u16;
    let (mut columns, mut lines) = (less(size.columns), less(size.rows));
    loop {
        if columns < ArtSize::MIN_COLUMNS || lines < ArtSize::MIN_ROWS {
            return None;
        }
        let next = ArtSize::new(columns, lines);
        let cut = crop.scaled(size.cells(), next.cells());
        let part = cut.of(next.cells());
        if part.cols <= width && part.rows <= rows {
            return Some((next, cut));
        }
        // Rounding the crop can leave one column or row too many.
        columns -= u16::from(part.cols > width);
        lines -= u16::from(part.rows > rows);
    }
}

/// How long the quickest moving art of `template` shows a frame, in milliseconds, its smaller
/// versions and every size of the template counted. `None` when nothing in it moves.
pub fn pace(template: &Template, theme_art: &ArtId, own_art: &[TextArt]) -> Option<u16> {
    let find = |id: &ArtId| find(own_art, id);
    let pieces = template.own_sizes().flat_map(|own| &own.pieces);
    let shown = pieces
        .chain(&template.pieces)
        .filter_map(|piece| match &piece.kind {
            PieceKind::Art { source, size, .. } if piece.visible => {
                let art = find(match source {
                    ArtSource::Theme => theme_art,
                    ArtSource::Piece(id) => id,
                })?;
                // A picture of another size is drawn from its largest drawing.
                Some(size.map_or(art, |_| art::largest(art, own_art)))
            }
            _ => None,
        });
    shown
        .flat_map(|art| {
            let smaller = |a: &&TextArt| a.fallback.as_ref().and_then(find);
            // Bounded, for two pieces that name each other.
            std::iter::successors(Some(art), smaller).take(8)
        })
        .filter(|art| art.moves())
        .map(|art| art.frame_ms)
        .min()
}

/// The start screen. It is never wider than the window. Art that is wider or taller than the view
/// is replaced by its smaller version; what is still too wide is cropped round its best point
/// unless the user cropped it, and what is too tall is left out. No command has a value: see
/// [`compose_with`].
pub fn compose(screen: &Screen<'_>) -> Canvas {
    compose_in_place(screen, screen.values)
}

/// [`compose`] with what the lines with a command show.
pub fn compose_with(screen: &Screen<'_>, commands: &CommandValues) -> Canvas {
    compose_in_place_with(screen, screen.values, commands, commands)
}

/// [`compose`] with the rows and columns that `laid` gave, for values that changed on a screen
/// already drawn (BR-start-38): no row or label moves. A new value too long for its place is cut
/// with a mark. A field that `laid` lacks stays left out, and one that `screen` no longer has keeps
/// what it said.
pub fn compose_in_place(screen: &Screen<'_>, laid: &HashMap<Field, String>) -> Canvas {
    let none = CommandValues::new();
    compose_in_place_with(screen, laid, &none, &none)
}

/// [`compose_in_place`] for a screen that [`compose_with`] laid out: `laid_commands` is what it was
/// given then, `commands` what the lines with a command show now.
pub fn compose_in_place_with(
    screen: &Screen<'_>,
    laid: &HashMap<Field, String>,
    laid_commands: &CommandValues,
    commands: &CommandValues,
) -> Canvas {
    let narrowest = DEFAULT_NARROWEST_BOX;
    compose_narrowest_with(screen, laid, laid_commands, commands, narrowest)
}

/// [`compose_in_place_with`] with `narrowest` as the narrowest text box, in columns (BH-start-44).
pub fn compose_narrowest_with(
    screen: &Screen<'_>,
    laid: &HashMap<Field, String>,
    laid_commands: &CommandValues,
    commands: &CommandValues,
    narrowest: u16,
) -> Canvas {
    compose_counted(screen, laid, laid_commands, commands, narrowest).0
}

/// [`compose_narrowest_with`], and how many pieces are on the screen it made.
pub fn compose_counted(
    screen: &Screen<'_>,
    laid: &HashMap<Field, String>,
    laid_commands: &CommandValues,
    commands: &CommandValues,
    narrowest: u16,
) -> (Canvas, usize) {
    let laid = Values {
        fields: laid,
        commands: laid_commands,
    };
    let now = Values {
        fields: screen.values,
        commands,
    };
    let drawing = draw_to_fit(screen, laid, now, narrowest);
    (drawing.canvas, drawing.shown.len())
}

/// What the window of the large size's design shows of `template`, every value taken as there:
/// what the first edit of an automatic large size starts from.
pub(crate) fn shown_at_large(
    template: &Template,
    narrowest: u16,
    cell_width: f32,
    theme_art: &ArtId,
    own_art: &[TextArt],
) -> Vec<Shown> {
    let lines = template.pieces.iter().filter_map(|p| match &p.kind {
        PieceKind::Text(text) => Some(&text.lines),
        PieceKind::Art { .. } => None,
    });
    let values: HashMap<Field, String> = lines
        .flatten()
        .filter_map(|line| match line.value {
            LineValue::Field(field) => Some((field, "0".to_owned())),
            _ => None,
        })
        .collect();
    let commands = CommandValues::new();
    let screen = Screen {
        template,
        columns: LARGE_COLUMNS,
        rows: LARGE_ROWS,
        cell_width,
        theme_art,
        own_art,
        values: &values,
        time_ms: 0,
    };
    let all = Values {
        fields: &values,
        commands: &commands,
    };
    draw_to_fit(&screen, all, all, narrowest).shown
}

/// [`draw`], with as much given way as it takes for the screen to fit.
fn draw_to_fit(screen: &Screen<'_>, laid: Values<'_>, now: Values<'_>, narrowest: u16) -> Drawing {
    let mut less = Less::default();
    loop {
        let drawing = draw(screen, laid, now, &less, narrowest);
        let Drawing { canvas, used, .. } = &drawing;
        let over = (canvas.rows.len() + 2).saturating_sub(usize::from(screen.rows));
        if over == 0 || less.smaller.len() + less.rows.len() > 8 {
            return drawing;
        }
        let next = used.iter().any(|used| match used {
            Drawn::Version(id) => screen
                .art(id)
                .and_then(|art| art.fallback.clone())
                .filter(|_| !less.smaller.contains_key(id))
                .is_some_and(|fallback| less.smaller.insert(id.clone(), fallback).is_none()),
            Drawn::Sized(piece, rows) => {
                let over = u16::try_from(over).unwrap_or(u16::MAX);
                let fewer = rows.saturating_sub(over).max(ArtSize::MIN_ROWS);
                fewer < *rows
                    && !less.rows.contains_key(piece)
                    && less.rows.insert(piece.clone(), fewer).is_none()
            }
        });
        if !next {
            return drawing;
        }
    }
}

/// What gives way so that the screen fits: pieces of art shown in their smaller version, and
/// pictures with a size of their own held to fewer rows.
#[derive(Default)]
struct Less {
    smaller: HashMap<ArtId, ArtId>,
    rows: HashMap<PieceId, u16>,
}

/// A piece of art as a pass drew it.
enum Drawn {
    Version(ArtId),
    Sized(PieceId, u16),
}

/// A piece as a pass put it on the screen.
pub(crate) struct Shown {
    pub piece: PieceId,
    pub rect: CellRect,
    /// `None`: a box, or a picture drawn as its piece says it.
    pub picture: Option<Picture>,
}

/// How a picture was drawn, where that is not what its piece says.
pub(crate) enum Picture {
    /// At this size, with this crop.
    Sized(ArtSize, Crop),
    /// As a smaller version of the picture that the piece names, with this crop.
    Version(ArtId, Crop),
}

/// What one pass drew.
struct Drawing {
    canvas: Canvas,
    /// The art that can give way in another pass.
    used: Vec<Drawn>,
    shown: Vec<Shown>,
}

/// One pass.
fn draw(
    screen: &Screen<'_>,
    laid: Values<'_>,
    now: Values<'_>,
    less: &Less,
    narrowest: u16,
) -> Drawing {
    let template = screen.template;
    let size_drawn = template.drawn(screen.columns);
    let arranged = template.at(size_drawn);
    let area = layout::area(template, screen.columns, screen.cell_width);
    // An own large size places its pictures at their full height, and they get lower after where
    // the view has too few rows (BH-start-55).
    let lowers = size_drawn == SizeClass::Large;
    let most_rows = if lowers { u16::MAX } else { screen.rows };
    let roomy = Screen {
        rows: most_rows,
        ..*screen
    };
    let mut blocks: HashMap<_, Canvas> = HashMap::new();
    let mut used = Vec::new();
    // What each picture on screen is drawn from, for those that grow.
    let mut bases: HashMap<PieceId, Base<'_>> = HashMap::new();
    let placed = layout::place_narrowest(
        template,
        screen.columns,
        screen.cell_width,
        narrowest,
        |piece, width| {
            let block = match &piece.kind {
                PieceKind::Art {
                    source,
                    color,
                    crop,
                    size,
                    ..
                } => {
                    let room = piece.kind.inner(GridSize::new(width, most_rows));
                    let width = room.cols;
                    let whole = match source {
                        ArtSource::Theme => screen.theme_art,
                        ArtSource::Piece(id) => id,
                    };
                    let may = may_crop(template, *crop);
                    if let Some(size) = *size {
                        let whole = screen.art(whole)?;
                        let rows = less.rows.get(&piece.id).map_or(room.rows, |r| r + 2);
                        let (size, crop) = if may {
                            fit_readable(whole, screen.own_art, size, *crop, width, rows)?
                        } else {
                            fit(size, *crop, width, rows)?
                        };
                        used.push(Drawn::Sized(piece.id.clone(), crop.of(size.cells()).rows));
                        let art = whole;
                        bases.insert(piece.id.clone(), Base { art, size, crop });
                        // At its own size the piece is read where it is, so that no frame is
                        // copied. Another size is drawn from the largest drawing of the picture.
                        let made;
                        let art = if size.cells() == whole.cells() {
                            whole
                        } else {
                            let largest = art::largest(whole, screen.own_art);
                            made = art::drawn(largest, size, screen.time_ms);
                            &made
                        };
                        framed(picture(art, *color, crop, screen.time_ms), &piece.kind)
                    } else {
                        let mut id = whole;
                        for _ in 0..8 {
                            id = less.smaller.get(id).unwrap_or(id);
                        }
                        let (art, crop) =
                            roomy.fitting(id, whole, *crop, width, &piece.kind, may)?;
                        used.push(Drawn::Version(art.id.clone()));
                        let size = ArtSize {
                            columns: art.columns,
                            rows: art.rows,
                        };
                        bases.insert(piece.id.clone(), Base { art, size, crop });
                        framed(picture(art, *color, crop, screen.time_ms), &piece.kind)
                    }
                }
                PieceKind::Text(text) => {
                    let centred = area.stacked
                        && arranged.layout.stack_align == StackAlign::Center
                        && text.border == LineStyle::None;
                    let align = if centred {
                        TextAlign::Center
                    } else {
                        text.align
                    };
                    text_box(laid, now, piece, text, align, width)?
                }
            };
            let size = GridSize::new(block.width, block.rows.len() as u16);
            blocks.insert(piece.id.clone(), block);
            Some(size)
        },
    );
    let mut placed = layout::grow(
        template,
        screen.columns,
        screen.rows,
        screen.cell_width,
        placed,
        |piece| {
            let base = bases.get(&piece.id);
            base.map_or(0, |base| widest(&piece.kind, base.art, screen.own_art))
        },
    );
    // The sizes before any picture gets lower.
    let full: Vec<GridSize> = placed.iter().map(|p| p.rect.size).collect();
    let kind_of = |id: &PieceId| {
        arranged
            .pieces
            .iter()
            .find(|p| &p.id == id)
            .map(|p| &p.kind)
    };
    let lettering = |id: &PieceId| {
        let base = bases.get(id);
        base.is_some_and(|base| art::is_lettering(&base.art.id))
    };
    if lowers {
        let most = screen.rows.saturating_sub(2);
        let words = |at: &Placed| lettering(&at.piece);
        layout::lower(&mut placed, most, arranged.layout, arranged.pieces, words);
    }
    let mut shown = Vec::new();
    for (Placed { piece, rect }, full) in placed.iter().zip(full) {
        let mut picture_as = None;
        if let Some(&base) = bases.get(piece)
            && let Some(kind) = kind_of(piece)
            && let PieceKind::Art {
                color, size: own, ..
            } = kind
        {
            let same = |block: &Canvas| GridSize::new(block.width, block.rows.len() as u16) == full;
            let larger = !blocks.get(piece).is_some_and(same);
            let lower = rect.size.rows < full.rows;
            let (size, mut crop) = if larger {
                grown(base, kind.inner(full))
            } else {
                (base.size, base.crop)
            };
            let mut size = size;
            let never = arranged.layout.wide_art == WideArt::Whole;
            if lower && (never || lettering(piece)) {
                (size, crop) = smaller(size, crop, kind.inner(full), kind.inner(rect.size));
            } else if lower {
                let rows = kind.inner(rect.size).rows;
                crop = base.art.focus.crop_rows(size.cells(), crop, rows);
            }
            if larger || lower {
                let made;
                let art = if !larger && size.cells() == base.art.cells() {
                    base.art
                } else {
                    let largest = art::largest(base.art, screen.own_art);
                    made = art::drawn(largest, size, screen.time_ms);
                    &made
                };
                let block = framed(self::picture(art, *color, crop, screen.time_ms), kind);
                blocks.insert(piece.clone(), block);
            }
            if larger || lower || own.is_some() {
                picture_as = Some(Picture::Sized(size, crop));
            } else if let PieceKind::Art { source, .. } = kind {
                let named = match source {
                    ArtSource::Theme => screen.theme_art,
                    ArtSource::Piece(id) => id,
                };
                if &base.art.id != named {
                    picture_as = Some(Picture::Version(base.art.id.clone(), base.crop));
                }
            }
        }
        shown.push(Shown {
            piece: piece.clone(),
            rect: *rect,
            picture: picture_as,
        });
    }
    let mut canvas = Canvas::new(screen.columns);
    for Placed { piece, rect } in placed {
        if let Some(block) = blocks.get(&piece) {
            canvas.blit(block, rect.origin.col, rect.origin.row);
        }
    }
    Drawing {
        canvas,
        used,
        shown,
    }
}

/// The size and the crop at which the part of a picture that `was` shows is drawn in `now`.
fn smaller(size: ArtSize, crop: Crop, was: GridSize, now: GridSize) -> (ArtSize, Crop) {
    let scaled = |v: u16| {
        let v = (u32::from(v) * u32::from(now.rows) + u32::from(was.rows) / 2)
            / u32::from(was.rows.max(1));
        u16::try_from(v).unwrap_or(u16::MAX)
    };
    let near = GridSize::new(scaled(size.columns), scaled(size.rows));
    let cut = crop.scaled(size.cells(), near);
    let next = ArtSize {
        columns: now.cols.saturating_add(cut.left + cut.right),
        rows: now.rows.saturating_add(cut.top + cut.bottom),
    };
    (next, cut)
}

/// The part of `art` that `crop` leaves, at `ms` milliseconds.
fn picture(art: &TextArt, color: ArtColor, crop: Crop, ms: u64) -> Canvas {
    let size = crop.of(art.cells());
    let mut canvas = Canvas::new(size.cols);
    // Blank rows count too: the piece is that tall.
    let blank = vec![Cell::BLANK; usize::from(size.cols)];
    canvas.rows.resize(usize::from(size.rows), blank);
    let (lines, roles) = art.at(ms);
    let lines = lines.iter().zip(roles).skip(usize::from(crop.top));
    for (row, (line, roles)) in canvas.rows.iter_mut().zip(lines) {
        let cells = line.chars().zip(roles.chars());
        for (cell, (ch, code)) in row.iter_mut().zip(cells.skip(usize::from(crop.left))) {
            if ch.is_control() || ch == ' ' {
                continue;
            }
            let role = match color {
                ArtColor::Theme => ColorRole::from_art_code(code).unwrap_or(ColorRole::Text),
                ArtColor::Role(role) => role,
            };
            *cell = Cell {
                ch,
                role,
                ..Cell::BLANK
            };
        }
    }
    canvas
}

/// `picture` inside the frame of `kind`, if it draws one.
fn framed(picture: Canvas, kind: &PieceKind) -> Canvas {
    let PieceKind::Art {
        frame: Some(frame), ..
    } = kind
    else {
        return picture;
    };
    if !frame.is_drawn() {
        return picture;
    }
    let size = kind.outer(GridSize::new(picture.width, picture.rows.len() as u16));
    let blank = Cell::BLANK;
    let mut canvas = Canvas::new(size.cols);
    for row in 0..size.rows {
        for col in 0..size.cols {
            canvas.set(col, row, blank);
        }
    }
    let edge = Cell {
        role: frame.border_color,
        ..blank
    };
    let title = Cell {
        role: frame.title_color,
        bold: true,
        ..blank
    };
    draw_border(
        &mut canvas,
        frame.border,
        size.rows,
        &clean(&frame.title),
        edge,
        title,
    );
    let inset = kind.inset();
    canvas.blit(&picture, inset.cols, inset.rows);
    canvas
}

/// The border of `style` round a canvas that is `tall` rows high, and the title in its top edge.
fn draw_border(
    canvas: &mut Canvas,
    style: LineStyle,
    tall: u16,
    title: &str,
    edge: Cell,
    ink: Cell,
) {
    let Some([top_left, top_right, bottom_left, bottom_right, across, down]) = border(style) else {
        return;
    };
    let wide = canvas.width;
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
        let at = canvas.put(at, 0, cut(title, wide - 5), ink);
        canvas.put(at, 0, " ", edge);
    }
}

/// Text in one colour.
type Run = (String, ColorRole, bool);

fn value_runs(values: Values<'_>, value: &LineValue, color: ColorRole) -> Option<Vec<Run>> {
    let one = |text: &str, color, bold| (clean(text), color, bold);
    let field = match value {
        LineValue::Text(text) => return Some(vec![one(text, color, false)]),
        LineValue::Command(command) => {
            return match values.commands.get(command) {
                None => Some(vec![one(NOT_ALLOWED, ColorRole::Dim, false)]),
                Some(printed) => {
                    let first = printed.as_deref()?.lines().next().unwrap_or_default();
                    let short: String = first.chars().take(MAX_COMMAND_CHARS).collect();
                    Some(vec![one(&short, color, false)])
                }
            };
        }
        LineValue::Field(field) => *field,
    };
    let value = values.fields.get(&field).map(String::as_str);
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

/// `line` in `room` cells, ending in a mark when it is longer or when `more` of the value follows.
fn cut_line(mut line: Vec<Run>, room: u16, more: bool) -> Vec<Run> {
    while let Some(last) = line.last_mut() {
        last.0.truncate(last.0.trim_end().len());
        if !last.0.is_empty() {
            break;
        }
        line.pop();
    }
    if !more && line.iter().map(|r| width(&r.0)).sum::<u16>() <= room {
        return line;
    }
    let mut left = room.saturating_sub(1);
    let mut kept: Vec<Run> = Vec::new();
    for (text, color, bold) in line {
        let head = cut(&text, left);
        left -= width(head);
        let whole = head.len() == text.len();
        kept.push((head.into(), color, bold));
        if !whole {
            break;
        }
    }
    match kept.last_mut() {
        Some(last) => last.0.push('…'),
        None => kept.push(("…".into(), ColorRole::Dim, false)),
    }
    kept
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

/// `None` when the box has lines and none of them has a value. The rows and columns are those of
/// the values in `laid`; what they say is from the screen.
/// Whether a box has lines and none of them a value, so that it is not drawn.
fn silent(values: Values<'_>, text: &TextBox) -> bool {
    let mut lines = text.lines.iter();
    !text.lines.is_empty()
        && lines.all(|l| value_runs(values, &l.value, text.value_color).is_none())
}

fn text_box(
    laid: Values<'_>,
    now_values: Values<'_>,
    piece: &Piece,
    text: &TextBox,
    align: TextAlign,
    width_given: u16,
) -> Option<Canvas> {
    let frame = border(text.border);
    let pad = if frame.is_some() { 2 } else { 0 };
    let wide = width_given.max(2 * pad + 1);
    let inner = wide - 2 * pad;

    // Each line: its label, what it was laid out with and, where that differs, what it says now.
    let shown: Vec<(String, Vec<Run>, Option<Vec<Run>>)> = text
        .lines
        .iter()
        .filter_map(|l| {
            let runs = value_runs(laid, &l.value, text.value_color)?;
            let now = value_runs(now_values, &l.value, text.value_color);
            let now = now.filter(|now| *now != runs);
            Some((clean(&l.label), runs, now))
        })
        .collect();
    if shown.is_empty() && !text.lines.is_empty() {
        return None;
    }
    let labels = shown.iter().map(|(l, ..)| width(l)).max().unwrap_or(0);
    // Labels take at most half, so that the values keep some room.
    let labels = (labels + u16::from(labels > 0)).min(inner / 2);

    // A row: the label column if its line has a label (empty on the rows after the first), the
    // value, the length of both, and the changed value with whether more of it follows.
    type Row<'a> = (Option<&'a str>, Vec<Run>, u16, Option<(Vec<Run>, bool)>);
    let mut rows: Vec<Row<'_>> = Vec::new();
    for (label, runs, now) in &shown {
        let beside = !label.is_empty() && labels > 0;
        let indent = if beside { labels } else { 0 };
        let wide = inner.saturating_sub(indent).max(1);
        let lines = wrap(runs, wide);
        let count = lines.len();
        let mut now = now.as_ref().map(|now| wrap(now, wide).into_iter());
        for (i, line) in lines.into_iter().enumerate() {
            // A label that is cut leaves the last cell of its column free (BH-start-47).
            let room = labels.saturating_sub(1);
            let label = beside.then(|| if i == 0 { cut(label, room) } else { "" });
            let length = indent + line.iter().map(|r| width(&r.0)).sum::<u16>();
            let now = now.as_mut().map(|now| {
                let line = now.next().unwrap_or_default();
                (line, i + 1 == count && now.len() > 0)
            });
            rows.push((label, line, length, now));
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
    if frame.is_some() {
        let edge = ink(text.border_color, false);
        let heading = ink(text.title_color, true);
        draw_border(&mut canvas, text.border, tall, &title, edge, heading);
    } else if own_line == 1 {
        canvas.put(0, 0, &title, ink(text.title_color, true));
    }

    let top = edge_rows + own_line;
    for (y, (label, line, length, now)) in rows.into_iter().enumerate() {
        let y = top + y as u16;
        let length = match (&label, &now) {
            (Some(_), _) => labelled,
            (None, Some((now, _))) => now.iter().map(|r| width(&r.0)).sum::<u16>().min(inner),
            (None, None) => length,
        };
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
        let line = match now {
            Some((now, more)) => cut_line(now, (pad + inner).saturating_sub(x), more),
            None => line,
        };
        for (run, color, bold) in line {
            x = canvas.put(x, y, &run, ink(color, bold));
        }
    }
    Some(canvas)
}
