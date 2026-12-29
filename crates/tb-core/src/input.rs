//! Keys and mouse, independent of the windowing library.

use bitflags::bitflags;
use serde::{Deserialize, Serialize};

use crate::geom::CellPos;

bitflags! {
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(transparent)]
    pub struct Modifiers: u8 {
        const SHIFT = 1;
        const CTRL = 1 << 1;
        const ALT = 1 << 2;
        const SUPER = 1 << 3;
    }
}

/// The modifier of the application's own keys, such as zoom and undo: Cmd on macOS.
pub const COMMAND: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::SUPER
} else {
    Modifiers::CTRL
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    /// The unshifted character of the key, lower case for letters.
    Char(char),
    Enter,
    Tab,
    Backspace,
    Escape,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    /// The key that opens a context menu.
    Menu,
    F(u8),
}

/// A key press or repeat. Releases are not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub mods: Modifiers,
    /// The text the system made from the press, after layout, shift and input methods.
    pub text: Option<Box<str>>,
    pub repeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseKind {
    Press(MouseButton),
    Release(MouseButton),
    Move {
        held: Option<MouseButton>,
    },
    /// Positive scrolls up, into history.
    Scroll {
        lines: i32,
    },
}

/// The half of a cell under the pointer. Selections need it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CellSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseEvent {
    pub kind: MouseKind,
    /// Relative to the view's grid.
    pub pos: CellPos,
    pub side: CellSide,
    pub mods: Modifiers,
    /// 1 single, 2 double, 3 triple. 1 for moves and scrolls.
    pub clicks: u8,
}
