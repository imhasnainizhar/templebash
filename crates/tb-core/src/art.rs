//! Text art: the format of `docs/design-system/art`.

mod focus;
mod resize;

use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

use serde::{Deserialize, Serialize};

use crate::geom::GridSize;
use crate::id::ArtId;
use crate::template::{ArtSize as Cells, Crop};

pub use focus::Focus;
pub use resize::resized;

/// The narrowest and the widest picture that is made from an image, in cells. The widest is that of
/// the library's full pieces.
pub const MIN_PICTURE_WIDTH: u16 = 8;
pub const MAX_PICTURE_WIDTH: u16 = 104;
/// The most characters in the name of a picture of the user's.
pub const MAX_PICTURE_NAME: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtTheme {
    Daylight,
    Midnight,
    Organic,
    Mars,
    Forest,
    /// Works in any theme.
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtSize {
    Small,
    Large,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Technique {
    AsciiShading,
    Braille,
    BlockShading,
    LineDrawing,
}

/// The background a piece was tuned for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtBackground {
    Dark,
    Light,
    Any,
}

/// One piece. `lines` and `roles` each hold `rows` strings of `columns` characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextArt {
    pub id: ArtId,
    pub name: String,
    pub theme: ArtTheme,
    pub size: ArtSize,
    pub technique: Technique,
    pub techniques: Vec<Technique>,
    pub bg: ArtBackground,
    pub columns: u16,
    pub rows: u16,
    /// A smaller piece for when this one does not fit.
    pub fallback: Option<ArtId>,
    pub note: String,
    pub lines: Vec<String>,
    /// One role code per cell, see [`crate::color::ColorRole::from_art_code`].
    pub roles: Vec<String>,
    /// How long each frame of a moving piece shows, in milliseconds. 0 for one that stands still.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub frame_ms: u16,
    /// The frames after the first, which `lines` and `roles` hold. They repeat without end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<ArtFrame>,
    /// What stays in view when the picture is cropped to fit. Written only where it is not the
    /// middle, so that older files stay as they were.
    #[serde(default, skip_serializing_if = "Focus::is_middle")]
    pub focus: Focus,
}

/// One more picture of a moving piece, of the piece's own size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtFrame {
    pub lines: Vec<String>,
    pub roles: Vec<String>,
}

fn is_zero(value: &u16) -> bool {
    *value == 0
}

impl TextArt {
    pub fn cells(&self) -> GridSize {
        GridSize::new(self.columns, self.rows)
    }

    /// `crop` of this piece, for `other`, which may be a smaller version. Another picture that
    /// stands in for this one is shown whole: the same part of it would mean nothing.
    pub fn crop_in(&self, crop: Crop, other: &Self) -> Crop {
        if self.name == other.name {
            crop.scaled(self.cells(), other.cells())
        } else {
            Crop::default()
        }
    }

    pub fn moves(&self) -> bool {
        self.frame_ms > 0 && !self.frames.is_empty()
    }

    /// Which frame shows `ms` milliseconds after the start, 0 for the first.
    fn frame_index(&self, ms: u64) -> usize {
        let count = self.frames.len() as u64 + 1;
        if self.moves() {
            (ms / u64::from(self.frame_ms) % count) as usize
        } else {
            0
        }
    }

    /// The lines and roles that show `ms` milliseconds after the start.
    pub fn at(&self, ms: u64) -> (&[String], &[String]) {
        match self.frame_index(ms).checked_sub(1).map(|i| &self.frames[i]) {
            Some(frame) => (&frame.lines, &frame.roles),
            None => (&self.lines, &self.roles),
        }
    }
}

/// The id suffix of a master: the large drawing that other sizes of a picture are made from.
const MASTER: &str = "-master";

/// A frame of a built-in piece's file: whole, or only the rows that changed from the frame before
/// it, which keeps a long animation small.
#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Whole(ArtFrame),
    Packed(Packed),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Packed {
    /// Row, its line and its roles.
    changed: Vec<(usize, String, String)>,
}

/// A built-in piece from its file, the only place where packed frames are read. `None` when the
/// file is not a piece, a frame changes a row that is not there, or a picture is not of the piece's
/// size.
fn read_built_in(file: &str) -> Option<TextArt> {
    let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(file).ok()?;
    let stored: Vec<Stored> = match fields.remove("frames") {
        Some(frames) => serde_json::from_value(frames).ok()?,
        None => Vec::new(),
    };
    let mut art: TextArt = serde_json::from_value(fields.into()).ok()?;
    for frame in stored {
        let next = match frame {
            Stored::Whole(whole) => whole,
            Stored::Packed(Packed { changed }) => {
                let mut next = art.frames.last().cloned().unwrap_or_else(|| ArtFrame {
                    lines: art.lines.clone(),
                    roles: art.roles.clone(),
                });
                for (row, line, role) in changed {
                    *next.lines.get_mut(row)? = line;
                    *next.roles.get_mut(row)? = role;
                }
                next
            }
        };
        art.frames.push(next);
    }
    let fits = |picture: &Vec<String>| {
        picture.len() == usize::from(art.rows)
            && picture
                .iter()
                .all(|row| row.chars().count() == usize::from(art.columns))
    };
    let later = art.frames.iter().flat_map(|f| [&f.lines, &f.roles]);
    let whole = [&art.lines, &art.roles].into_iter().chain(later).all(fits);
    whole.then_some(art)
}

/// A piece or a master built into the program, read when it is first asked for: a start screen shows
/// a few of them, and reading them all would hold up the start.
struct BuiltIn {
    /// The name of its file, which is its id.
    id: &'static str,
    file: &'static str,
    art: OnceLock<TextArt>,
}

include!(concat!(env!("OUT_DIR"), "/art.rs"));

impl BuiltIn {
    const fn new(id: &'static str, file: &'static str) -> Self {
        Self {
            id,
            file,
            art: OnceLock::new(),
        }
    }

    fn read(&self) -> TextArt {
        let mut art = read_built_in(self.file).expect("art that the tests load");
        art.focus = focus::of_built_in(self.id);
        art
    }

    fn named(id: &str) -> Option<&'static TextArt> {
        let built_in = BUILT_IN.iter().find(|b| b.id == id)?;
        Some(built_in.art.get_or_init(|| built_in.read()))
    }
}

static LIBRARY: LazyLock<Vec<TextArt>> = LazyLock::new(|| {
    let pieces = BUILT_IN.iter().filter(|b| !b.id.ends_with(MASTER));
    pieces.map(BuiltIn::read).collect()
});

/// The pieces built into the program that can be picked. This reads them all: use [`find`] for one.
pub fn library() -> &'static [TextArt] {
    &LIBRARY
}

/// The families of built-in pictures that are lettering. The library carries no mark for it. A
/// user's own picture has an `own-` identifier, so it is never one of them.
const LETTERING: [&str; 8] = [
    "decode",
    "headline-",
    "neon-sign",
    "new-year",
    "split-flap",
    "templebash-",
    "typewriter",
    "wave-word",
];

/// The picture is words, which cannot be read when cut (BH-start-55).
pub fn is_lettering(id: &ArtId) -> bool {
    LETTERING.iter().any(|name| id.as_str().starts_with(name))
}

/// The piece `id` of the [`library`].
pub fn find(id: &ArtId) -> Option<&'static TextArt> {
    if let Some(library) = LazyLock::get(&LIBRARY) {
        return library.iter().find(|a| a.id == *id);
    }
    let id = Some(id.as_str()).filter(|id| !id.ends_with(MASTER))?;
    BuiltIn::named(id)
}

/// What the ids of the sizes of a picture add to its name, in the order of the library.
const SIZES: [&str; 4] = ["-full", "-large", "-small", ""];

/// The picture that the piece `id` is a size of.
fn subject(id: &str) -> &str {
    let mut ends = SIZES.iter();
    ends.find_map(|end| id.strip_suffix(end)).unwrap_or(id)
}

/// The master drawing of the picture that the piece `id` is a size of.
pub fn master_of(id: &ArtId) -> Option<&'static TextArt> {
    let id = id.as_str();
    [id, subject(id)]
        .into_iter()
        .find_map(|name| BuiltIn::named(&format!("{name}{MASTER}")))
}

/// The drawing that other sizes of `art` are made from: its master, or the widest piece of the
/// same name that falls back to it, through `own` art and the library.
pub fn largest<'a>(art: &'a TextArt, own: &'a [TextArt]) -> &'a TextArt {
    if let Some(master) = master_of(&art.id) {
        return master;
    }
    let mut widest = art;
    // The count is for a settings file edited into a circle.
    for _ in 0..8 {
        let name = subject(widest.id.as_str());
        let sizes = SIZES.iter().map(|end| ArtId::new(format!("{name}{end}")));
        let wider = own
            .iter()
            .chain(sizes.filter_map(|id| find(&id)))
            .find(|a| {
                a.fallback.as_ref() == Some(&widest.id)
                    && a.name == widest.name
                    && a.columns > widest.columns
            });
        let Some(wider) = wider else {
            break;
        };
        widest = wider;
    }
    widest
}

/// The piece that a drawing was made from. A built-in one is known by where it stands, which costs
/// the same however many frames it has; another by what it holds, which is a still picture.
enum Source {
    Built(&'static TextArt),
    Own(Box<TextArt>),
}

impl Source {
    fn of(of: &TextArt) -> Self {
        let read = BUILT_IN.iter().filter_map(|b| b.art.get());
        let library = LazyLock::get(&LIBRARY).into_iter().flatten();
        match read.chain(library).find(|a| std::ptr::eq(*a, of)) {
            Some(built) => Self::Built(built),
            None => Self::Own(Box::new(of.clone())),
        }
    }

    fn is(&self, of: &TextArt) -> bool {
        match self {
            Self::Built(art) => std::ptr::eq(*art, of),
            Self::Own(art) => &**art == of,
        }
    }
}

/// The frames made so far of one drawing at one size.
struct Made {
    of: Source,
    size: Cells,
    frames: Vec<Option<Arc<TextArt>>>,
}

/// Sizes kept, the newest last: enough for the pictures of a template and the sizes a drag has just
/// passed.
const KEPT: usize = 24;

static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());
/// Drawings made from a picture's source, which are sharper than [`resized`] can make them.
static SHARP: Mutex<Vec<(TextArt, Arc<TextArt>)>> = Mutex::new(Vec::new());

fn held<T>(lock: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Shows `sharp` wherever `of` is wanted at the size of `sharp`, from now on.
pub fn offer(of: &TextArt, sharp: TextArt) {
    let mut all = held(&SHARP);
    all.retain(|(o, s)| s.cells() != sharp.cells() || o != of);
    if all.len() >= KEPT {
        all.remove(0);
    }
    all.push((of.clone(), Arc::new(sharp)));
}

/// Whether [`offer`] was given a drawing of `of` at `size`.
pub fn offered(of: &TextArt, size: Cells) -> bool {
    held(&SHARP)
        .iter()
        .any(|(o, s)| s.cells() == size.cells() && o == of)
}

/// The frame of `of` at `size` that shows `ms` milliseconds after the start, as a drawing of one
/// frame. Each is made once, so that playing moving art costs nothing after its first round.
pub fn drawn(of: &TextArt, size: Cells, ms: u64) -> Arc<TextArt> {
    let sharp = held(&SHARP)
        .iter()
        .find(|(o, s)| s.cells() == size.cells() && o == of)
        .map(|(_, s)| Arc::clone(s));
    if let Some(sharp) = sharp {
        return sharp;
    }
    let index = of.frame_index(ms);
    let mut all = held(&MADE);
    let at = match all.iter().position(|m| m.size == size && m.of.is(of)) {
        Some(at) => at,
        None => {
            if all.len() >= KEPT {
                all.remove(0);
            }
            all.push(Made {
                of: Source::of(of),
                size,
                frames: vec![None; of.frames.len() + 1],
            });
            all.len() - 1
        }
    };
    let frame = all[at].frames[index].get_or_insert_with(|| {
        let (lines, roles) = resize::resized_frame(of, size, index);
        Arc::new(TextArt {
            columns: size.columns,
            rows: size.rows,
            lines,
            roles,
            frame_ms: 0,
            frames: Vec::new(),
            id: of.id.clone(),
            name: of.name.clone(),
            fallback: None,
            note: String::new(),
            techniques: of.techniques.clone(),
            ..*of
        })
    });
    Arc::clone(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of a moving piece of 3 x 2 cells with these frames after the first.
    fn file(frames: &str) -> String {
        format!(
            r#"{{"id":"packed","name":"Packed","theme":"neutral","size":"small",
            "technique":"line-drawing","techniques":["line-drawing"],"bg":"any","columns":3,"rows":2,
            "fallback":null,"note":"","lines":["abc","def"],"roles":["ttt","ddd"],"frame_ms":100,
            "frames":[{frames}]}}"#
        )
    }

    /// Bug: a frame that lists only its changed rows is read with the wrong rows, or without the
    /// rows that it leaves as they were in the frame before it.
    #[test]
    fn a_frame_of_changed_rows_is_read_whole() {
        let art = read_built_in(&file(
            r#"{"changed":[[1,"xyz","aaa"]]},{"changed":[[0,"123","ggg"]]},
            {"lines":["---","==="],"roles":["fff","fff"]}"#,
        ))
        .unwrap();
        let lines: Vec<_> = art.frames.iter().map(|f| f.lines.join(" ")).collect();
        let roles: Vec<_> = art.frames.iter().map(|f| f.roles.join(" ")).collect();
        assert_eq!(lines, ["abc xyz", "123 xyz", "--- ==="]);
        assert_eq!(roles, ["ttt aaa", "ggg aaa", "fff fff"]);
    }

    /// Bug: a bad built-in frame loads, and shows a blank or ragged picture to the user.
    #[test]
    fn a_bad_frame_is_refused() {
        for frame in [
            "{}",
            r#"{"lines":["abc","def"]}"#,
            r#"{"lines":["abc","def"],"roles":["ttt","ddd"],"changed":[]}"#,
            r#"{"changed":[[2,"xyz","aaa"]]}"#,
            r#"{"changed":[[1,"xy","aaa"]]}"#,
            r#"{"lines":["abc"],"roles":["ttt","ddd"]}"#,
        ] {
            assert!(read_built_in(&file(frame)).is_none(), "{frame}");
        }
    }
}
