//! Every way the settings can change. `tb-store::Store::apply` carries them out.

use crate::action::{Action, KeyChord};
use crate::art::{Focus, TextArt};
use crate::color::Rgb;
use crate::id::{ArtId, PieceId, TemplateId, ThemeId};
use crate::settings::{CursorSettings, PaneStyle, ShellChoice, Suggestions, WindowSettings};
use crate::template::{Layout, Piece, SizeClass};
use crate::theme::{CursorStyle, Theme, ThemeColors};

/// A colour of a theme that the user can edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorSlot {
    Background,
    Text,
    Dim,
    Faint,
    Accent,
    Cursor,
    Selection,
    /// 0 to 15.
    Ansi(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThemeEdit {
    Name(String),
    Color(ColorSlot, Rgb),
    /// A colour newly picked, as a drag starts or a value is typed: never part of the undo step
    /// before it.
    PickColor(ColorSlot, Rgb),
    /// A later colour of the drag or the typing that made the change before: one undo step with
    /// it, however long it lasts.
    DragColor(ColorSlot, Rgb),
    /// All the colours as they are to be, none worked out from another: a pick of `slot` that is
    /// taken back. `joins` while the typing that made it goes on, else a step of its own.
    Colors {
        slot: ColorSlot,
        colors: ThemeColors,
        joins: bool,
    },
    Template(TemplateId),
    Art(ArtId),
    Cursor(CursorStyle),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TemplateEdit {
    Name(String),
    /// An automatic size gets its own arrangement with its first edit.
    At(SizeClass, SizeEdit),
    /// Makes the medium or small size automatic again.
    ResetSize(SizeClass),
}

/// An edit of the layout or the pieces of one size.
#[derive(Debug, Clone, PartialEq)]
pub enum SizeEdit {
    Layout(Layout),
    /// Appended at the end.
    AddPiece(Piece),
    /// Replaces the piece with the same id.
    UpdatePiece(Piece),
    RemovePiece(PieceId),
    /// Moves a piece to this place in the order.
    ReorderPiece(PieceId, usize),
}

/// One change. Editing a built-in theme or template edits a new copy of it (BR-set-05).
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Also takes on the theme's template and cursor.
    SelectTheme(ThemeId),
    /// A theme from a file, or a copy. A clashing id or name is made unique.
    AddTheme(Theme),
    EditTheme(ThemeId, ThemeEdit),
    /// Back to how the theme was added.
    ResetTheme(ThemeId),
    DeleteTheme(ThemeId),
    SelectTemplate(TemplateId),
    DuplicateTemplate(TemplateId),
    EditTemplate(TemplateId, TemplateEdit),
    DeleteTemplate(TemplateId),
    AddArt(TextArt),
    RemoveArt(ArtId),
    /// The pieces of one picture, the smallest first: one undo step.
    AddPicture(Vec<TextArt>),
    /// A piece and its smaller versions: one undo step.
    RemovePicture(ArtId),
    /// Names a piece and its smaller versions.
    RenamePicture(ArtId, String),
    SetFontSize(u16),
    SetCursor(CursorSettings),
    SetStartScreen(bool),
    /// Moving art on the start screen.
    SetStartMotion(bool),
    SetWindow(WindowSettings),
    SetPaneStyle(PaneStyle),
    SetShell(ShellChoice),
    SetSuggestions(Suggestions),
    SetClearKeepsStartScreen(bool),
    SetHideStartupOutput(bool),
    /// Of the wheel and the touchpad.
    SetScrollSpeed(f32),
    /// The narrowest text box of the start screen, in columns.
    SetNarrowestBox(u16),
    /// The best point of a picture of the user's and of its smaller versions.
    SetPictureFocus(ArtId, Focus),
    /// Replaces the action's chords. `None` removes them.
    SetShortcut(Action, Option<KeyChord>),
    SetSetupDone(bool),
}
