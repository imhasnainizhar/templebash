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

/// The default shortcuts, on chords that leave bash its editing keys (BR-term-16): Ctrl+Shift on
/// Linux and Windows, and Cmd on macOS, where Option types accented characters.
pub fn default_shortcuts() -> Vec<Shortcut> {
    shortcuts_for(cfg!(target_os = "macos"))
}

fn shortcuts_for(macos: bool) -> Vec<Shortcut> {
    use Action::*;
    use Direction::*;

    const ALT: Modifiers = Modifiers::ALT;
    const CMD: Modifiers = Modifiers::SUPER;
    let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
    let main = if macos { CMD } else { ctrl_shift };
    let focus = if macos { CMD | ALT } else { ctrl_shift };
    let swap = if macos {
        focus | Modifiers::SHIFT
    } else {
        ctrl_shift | ALT
    };
    let resize = Modifiers::CTRL | if macos { CMD } else { ALT };
    let on = |action, key, mods| Shortcut {
        action,
        chord: KeyChord { key, mods },
    };
    let letter = |action, other, mac, mac_mods| {
        let (c, mods) = if macos {
            (mac, mac_mods)
        } else {
            (other, ctrl_shift)
        };
        on(action, Key::Char(c), mods)
    };

    let mut all = vec![
        letter(NewTab, 't', 't', CMD),
        letter(NewWindow, 'n', 'n', CMD),
        letter(CloseView, 'w', 'w', CMD),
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

    // Bugs: a default takes a key bash edits with (Alt+D, Alt+T), or types an accent on macOS
    // (Option+N is a dead key), or two actions share a chord and one cannot be reached.
    #[test]
    fn defaults_leave_the_shell_its_keys_and_use_no_chord_twice() {
        for macos in [false, true] {
            let all = shortcuts_for(macos);
            for (i, shortcut) in all.iter().enumerate() {
                let KeyChord { key, mods } = shortcut.chord;
                let taken = mods.contains(Modifiers::ALT)
                    && if macos {
                        !mods.contains(Modifiers::SUPER)
                    } else {
                        matches!(key, Key::Char(_))
                    };
                assert!(!taken, "macos {macos}, Alt or Option taken: {shortcut:?}");
                assert!(
                    all[..i].iter().all(|other| other.chord != shortcut.chord),
                    "macos {macos}, chord used twice: {shortcut:?}"
                );
            }
        }
    }
}
