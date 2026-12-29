//! From winit's keys to templebash's, and which of them are templebash's own shortcuts.

use tb_core::action::{Action, Direction, KeyChord, Shortcut};
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_panes::SplitDirection;
use tb_settings::PluginTool;
use winit::event::KeyEvent as WinitKey;
use winit::keyboard::{Key as Logical, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

/// The modifier of zoom: Cmd on macOS.
pub const COMMAND: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::SUPER
} else {
    Modifiers::CTRL
};

/// Something the window does itself, instead of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    NewTab,
    NewWindow,
    CloseView,
    Split(SplitDirection),
    Focus(Direction),
    /// Swap the focused view with its neighbour.
    Swap(Direction),
    /// Move the focused view's divider.
    Resize(Direction),
    /// From 0.
    SelectTab(usize),
    NextTab,
    PreviousTab,
    Copy,
    Paste,
    Quit,
    Zoom(Zoom),
    Scroll(Scroll),
    /// Open the right-click menu.
    Menu,
    /// Open the `/` menu.
    Commands,
    Settings,
    /// Open the Plugins screen, for one tool or both.
    Plugins(Option<PluginTool>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    In,
    Out,
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    PageUp,
    PageDown,
    Top,
    Bottom,
}

pub fn modifiers(state: ModifiersState) -> Modifiers {
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::SHIFT, state.shift_key());
    mods.set(Modifiers::CTRL, state.control_key());
    mods.set(Modifiers::ALT, state.alt_key());
    mods.set(Modifiers::SUPER, state.super_key());
    mods
}

fn named(key: NamedKey) -> Option<Key> {
    Some(match key {
        NamedKey::Enter => Key::Enter,
        NamedKey::Tab => Key::Tab,
        NamedKey::Space => Key::Char(' '),
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Escape => Key::Escape,
        NamedKey::Insert => Key::Insert,
        NamedKey::Delete => Key::Delete,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ContextMenu => Key::Menu,
        NamedKey::F1 => Key::F(1),
        NamedKey::F2 => Key::F(2),
        NamedKey::F3 => Key::F(3),
        NamedKey::F4 => Key::F(4),
        NamedKey::F5 => Key::F(5),
        NamedKey::F6 => Key::F(6),
        NamedKey::F7 => Key::F(7),
        NamedKey::F8 => Key::F(8),
        NamedKey::F9 => Key::F(9),
        NamedKey::F10 => Key::F(10),
        NamedKey::F11 => Key::F(11),
        NamedKey::F12 => Key::F(12),
        _ => return None,
    })
}

/// The Latin letter printed on a key, so that Ctrl+C works on a Cyrillic or Greek layout.
fn latin(key: PhysicalKey) -> Option<char> {
    const LETTERS: [KeyCode; 26] = {
        use KeyCode::*;
        [
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN,
            KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
        ]
    };
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    ('a'..='z')
        .zip(LETTERS)
        .find(|&(_, k)| k == code)
        .map(|(c, _)| c)
}

/// The digit 1 to 9 of a key on the number row.
fn number(key: PhysicalKey) -> Option<char> {
    use KeyCode::*;
    const DIGITS: [KeyCode; 9] = [
        Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    ('1'..='9')
        .zip(DIGITS)
        .find(|&(_, k)| k == code)
        .map(|(c, _)| c)
}

/// The key press as templebash sees it. `None` for keys on their own, such as Shift or a dead key.
pub fn key_event(event: &WinitKey, mods: Modifiers) -> Option<KeyEvent> {
    // Shift changes what the number row types, and some layouts need it for the digits, so the
    // chords that pick a tab are matched on the key itself.
    let chord =
        mods.contains(Modifiers::CTRL | Modifiers::SHIFT) || mods.contains(Modifiers::SUPER);
    let key = match &event.logical_key {
        _ if let Some(digit) = number(event.physical_key).filter(|_| chord) => Key::Char(digit),
        Logical::Named(key) => named(*key)?,
        Logical::Character(typed) => {
            let base = match event.key_without_modifiers() {
                Logical::Character(base) => base,
                _ => typed.clone(),
            };
            let mut c = base.chars().next()?.to_lowercase().next()?;
            if !c.is_ascii() && mods.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::SUPER)
            {
                c = latin(event.physical_key).unwrap_or(c);
            }
            Key::Char(c)
        }
        _ => return None,
    };
    Some(KeyEvent {
        key,
        mods,
        text: event.text.as_deref().map(Into::into),
        repeat: event.repeat,
    })
}

/// The keys the window acts on before the user's shortcuts, so that none can be given them: each
/// with what it does and what Settings calls it.
pub fn fixed() -> Vec<(KeyChord, Command, &'static str)> {
    let shift = Modifiers::SHIFT;
    let on = |key, mods, does, name| (KeyChord { key, mods }, does, name);
    let zoom = Command::Zoom;
    let scroll = Command::Scroll;
    let mut all = vec![
        on(Key::Char('='), COMMAND, zoom(Zoom::In), "Zoom in"),
        on(Key::Char('='), COMMAND | shift, zoom(Zoom::In), "Zoom in"),
        on(Key::Char('-'), COMMAND, zoom(Zoom::Out), "Zoom out"),
        on(Key::Char('0'), COMMAND, zoom(Zoom::Reset), "Reset zoom"),
        on(Key::Tab, Modifiers::CTRL, Command::NextTab, "Next tab"),
        on(
            Key::Tab,
            Modifiers::CTRL | shift,
            Command::PreviousTab,
            "Previous tab",
        ),
        on(Key::PageUp, shift, scroll(Scroll::PageUp), "Scroll up"),
        on(
            Key::PageDown,
            shift,
            scroll(Scroll::PageDown),
            "Scroll down",
        ),
        on(Key::Home, shift, scroll(Scroll::Top), "Scroll to the top"),
        on(
            Key::End,
            shift,
            scroll(Scroll::Bottom),
            "Scroll to the bottom",
        ),
    ];
    if cfg!(target_os = "macos") {
        let cmd = Modifiers::SUPER;
        all.extend([
            on(Key::Char('c'), cmd, Command::Copy, "Copy"),
            on(Key::Char('v'), cmd, Command::Paste, "Paste"),
            on(Key::Char('q'), cmd, Command::Quit, "Quit"),
        ]);
    }
    all
}

/// The window's own meaning of a key press, or `None` when it belongs to the program.
///
/// Actions of later slices (plugins) are not taken, so their keys reach the program. Settings takes
/// its own chord before this.
pub fn command(event: &KeyEvent, shortcuts: &[Shortcut], alt_screen: bool) -> Option<Command> {
    let chord = KeyChord {
        key: event.key,
        mods: event.mods,
    };
    // A full screen program has no scrollback, so it gets the scroll keys.
    let own = fixed().into_iter().find(|&(keys, does, _)| {
        keys == chord && !(alt_screen && matches!(does, Command::Scroll(_)))
    });
    if let Some((_, does, _)) = own {
        return Some(does);
    }
    shortcuts
        .iter()
        .filter(|s| s.chord == chord)
        .find_map(|s| of_action(s.action))
}

/// What the window does for `action`, when it can yet.
pub fn of_action(action: Action) -> Option<Command> {
    match action {
        Action::NewTab => Some(Command::NewTab),
        Action::NewWindow => Some(Command::NewWindow),
        Action::CloseView => Some(Command::CloseView),
        Action::SplitRight => Some(Command::Split(SplitDirection::Right)),
        Action::SplitDown => Some(Command::Split(SplitDirection::Down)),
        Action::Focus(direction) => Some(Command::Focus(direction)),
        Action::Swap(direction) => Some(Command::Swap(direction)),
        Action::ResizeView(direction) => Some(Command::Resize(direction)),
        Action::SelectTab(n) => Some(Command::SelectTab(usize::from(n.saturating_sub(1)))),
        Action::Copy => Some(Command::Copy),
        Action::Paste => Some(Command::Paste),
        Action::OpenContextMenu => Some(Command::Menu),
        Action::OpenCommands => Some(Command::Commands),
        Action::OpenSettings => Some(Command::Settings),
        Action::OpenPlugins => Some(Command::Plugins(None)),
        _ => None,
    }
}
