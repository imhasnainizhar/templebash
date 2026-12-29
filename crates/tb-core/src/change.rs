//! Every way the settings can change. `tb-store::Store::apply` carries them out.

use crate::action::{Action, KeyChord};
use crate::art::TextArt;
use crate::color::Rgb;
use crate::id::{ArtId, PieceId, TemplateId, ThemeId};
use crate::settings::{CursorSettings, PaneStyle, ShellChoice, WindowSettings};
use crate::template::{Layout, Piece};
use crate::theme::{CursorStyle, Theme};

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
    Template(TemplateId),
    Art(ArtId),
    Cursor(CursorStyle),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TemplateEdit {
    Name(String),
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
    SetWindow(WindowSettings),
    SetPaneStyle(PaneStyle),
    SetShell(ShellChoice),
    /// Replaces the action's chords. `None` removes them.
    SetShortcut(Action, Option<KeyChord>),
    SetSetupDone(bool),
}
