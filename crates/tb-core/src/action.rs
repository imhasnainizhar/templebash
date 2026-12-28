//! What shortcuts and menus can ask for.

use serde::{Deserialize, Serialize};

use crate::input::{Key, Modifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    NewTab,
    NewWindow,
    CloseView,
    SplitRight,
    SplitDown,
    Focus(Direction),
    Swap(Direction),
    ResizeView(Direction),
    /// 1 to 9.
    SelectTab(u8),
    Copy,
    Paste,
    ClearScreen,
    OpenSettings,
    OpenThemes,
    OpenPlugins,
    OpenCommands,
    OpenContextMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyChord {
    pub key: Key,
    pub mods: Modifiers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub action: Action,
    pub chord: KeyChord,
}

/// The shortcuts of the approved preview, plus paste on Ctrl+Shift+V.
pub fn default_shortcuts() -> Vec<Shortcut> {
    use Action::*;
    use Direction::*;

    const ALT: Modifiers = Modifiers::ALT;
    let alt_shift = Modifiers::ALT | Modifiers::SHIFT;
    let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
    let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
    let on = |action, key, mods| Shortcut {
        action,
        chord: KeyChord { key, mods },
    };

    let mut all = vec![
        on(NewTab, Key::Char('t'), ALT),
        on(NewWindow, Key::Char('n'), ALT),
        on(CloseView, Key::Char('x'), ALT),
        on(SplitRight, Key::Char('r'), ALT),
        on(SplitDown, Key::Char('d'), ALT),
        on(OpenSettings, Key::Char('s'), ALT),
        on(OpenPlugins, Key::Char('p'), ALT),
        on(Copy, Key::Char('c'), ctrl_shift),
        on(Paste, Key::Char('v'), ctrl_shift),
        on(ClearScreen, Key::Char('l'), Modifiers::CTRL),
        on(OpenContextMenu, Key::F(10), Modifiers::SHIFT),
        on(OpenContextMenu, Key::Menu, Modifiers::empty()),
    ];
    for (key, dir) in [
        (Key::Left, Left),
        (Key::Right, Right),
        (Key::Up, Up),
        (Key::Down, Down),
    ] {
        all.push(on(Focus(dir), key, ALT));
        all.push(on(Swap(dir), key, alt_shift));
        all.push(on(ResizeView(dir), key, ctrl_alt));
    }
    for (n, digit) in (1..).zip('1'..='9') {
        all.push(on(SelectTab(n), Key::Char(digit), ALT));
    }
    all
}
