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

/// The shortcuts of the approved preview, plus paste on Ctrl+Shift+V. On macOS the window's chords
/// take Cmd, because Option types accented characters there.
pub fn default_shortcuts() -> Vec<Shortcut> {
    shortcuts_for(cfg!(target_os = "macos"))
}

fn shortcuts_for(macos: bool) -> Vec<Shortcut> {
    use Action::*;
    use Direction::*;

    const ALT: Modifiers = Modifiers::ALT;
    const CMD: Modifiers = Modifiers::SUPER;
    let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
    let main = if macos { CMD } else { ALT };
    let focus = if macos { CMD | ALT } else { ALT };
    let swap = focus | Modifiers::SHIFT;
    let resize = Modifiers::CTRL | if macos { CMD } else { ALT };
    let on = |action, key, mods| Shortcut {
        action,
        chord: KeyChord { key, mods },
    };
    let letter = |action, other, mac, mac_mods| {
        let (c, mods) = if macos { (mac, mac_mods) } else { (other, ALT) };
        on(action, Key::Char(c), mods)
    };

    let mut all = vec![
        letter(NewTab, 't', 't', CMD),
        letter(NewWindow, 'n', 'n', CMD),
        letter(CloseView, 'x', 'w', CMD),
        letter(SplitRight, 'r', 'd', CMD),
        letter(SplitDown, 'd', 'd', CMD | Modifiers::SHIFT),
        letter(OpenSettings, 's', ',', CMD),
        letter(OpenPlugins, 'p', 'p', CMD | Modifiers::SHIFT),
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
        all.push(on(Focus(dir), key, focus));
        all.push(on(Swap(dir), key, swap));
        all.push(on(ResizeView(dir), key, resize));
    }
    for (n, digit) in (1..).zip('1'..='9') {
        all.push(on(SelectTab(n), Key::Char(digit), main));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bugs: a macOS default on Option types an accent instead (Option+N is a dead key), or two
    // actions share a chord and one of them cannot be reached.
    #[test]
    fn macos_defaults_hold_command_with_option_and_use_no_chord_twice() {
        let all = shortcuts_for(true);
        for (i, shortcut) in all.iter().enumerate() {
            let mods = shortcut.chord.mods;
            assert!(
                !mods.contains(Modifiers::ALT) || mods.contains(Modifiers::SUPER),
                "Option without Command: {shortcut:?}"
            );
            assert!(
                all[..i].iter().all(|other| other.chord != shortcut.chord),
                "chord used twice: {shortcut:?}"
            );
        }
    }
}
