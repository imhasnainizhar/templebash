//! The right-click menu: what it lists and how it writes a shortcut.

use tb_core::action::{Action, KeyChord, Shortcut};
use tb_core::builtin;
use tb_core::id::ThemeId;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_settings::ContextMenu;
use tb_settings::context_menu::{Offer, chord_label};
use tb_settings::egui::Pos2;

#[test]
fn a_theme_of_the_users_own_can_be_picked() {
    let mut own = builtin::themes()[0].clone();
    own.id = ThemeId::new("mine");
    own.name = "Mine".into();
    let mut menu = ContextMenu::default();
    menu.set_own_themes(&[own.clone()]);
    menu.open_at(Pos2::ZERO, false);
    menu.offer(Offer::default());
    let mut press = |key| {
        menu.key(&KeyEvent {
            key,
            mods: Modifiers::empty(),
            text: None,
            repeat: false,
        })
    };
    // "Theme" is the second line from the end; the own theme is the last in its list.
    press(Key::End);
    press(Key::Up);
    press(Key::Right);
    press(Key::End);
    assert_eq!(press(Key::Enter), Some(Action::OpenThemes));
    assert_eq!(menu.take_theme(), Some(own.id));
}

#[test]
fn a_shortcut_is_written_as_settings_writes_it() {
    let shortcuts = [Shortcut {
        action: Action::NewTab,
        chord: KeyChord {
            key: Key::PageUp,
            mods: Modifiers::CTRL,
        },
    }];
    assert_eq!(chord_label(&shortcuts, Action::NewTab), "Ctrl+Page Up");
}
