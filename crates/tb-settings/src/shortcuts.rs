//! Shortcuts: see, change and reset them. A chord that is taken is refused and its owner named
//! (BH-set-10).

use egui::{Sense, Ui, vec2};
use tb_core::action::{Action, Direction, KeyChord, default_shortcuts};
use tb_core::change::Change;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_core::settings::Settings;

use crate::kit;
use crate::{Request, SettingsUi};

/// The actions that do something. Menus and plugins join when they exist.
fn listed() -> Vec<Action> {
    use Action::*;
    use Direction::{Down, Left, Right, Up};
    let mut all = vec![NewTab, NewWindow, CloseView, SplitRight, SplitDown];
    for make in [Focus as fn(Direction) -> Action, Swap, ResizeView] {
        all.extend([Left, Right, Up, Down].map(make));
    }
    all.extend((1..=9).map(SelectTab));
    all.extend([Copy, Paste, OpenSettings]);
    all
}

pub fn action_name(action: Action) -> String {
    let side = |d: Direction| match d {
        Direction::Left => "left",
        Direction::Right => "right",
        Direction::Up => "up",
        Direction::Down => "down",
    };
    match action {
        Action::NewTab => "New tab".into(),
        Action::NewWindow => "New window".into(),
        Action::CloseView => "Close pane or tab".into(),
        Action::SplitRight => "Split right".into(),
        Action::SplitDown => "Split down".into(),
        Action::Focus(d) => format!("Go to the pane {}", side(d)),
        Action::Swap(d) => format!("Swap with the pane {}", side(d)),
        Action::ResizeView(d) => format!("Resize the pane {}", side(d)),
        Action::SelectTab(n) => format!("Go to tab {n}"),
        Action::Copy => "Copy".into(),
        Action::Paste => "Paste".into(),
        Action::ClearScreen => "Clear screen".into(),
        Action::OpenSettings => "Settings".into(),
        Action::OpenThemes => "Themes".into(),
        Action::OpenPlugins => "Plugins".into(),
        Action::OpenCommands => "Commands".into(),
        Action::OpenContextMenu => "Menu".into(),
    }
}

pub fn chord_name(chord: KeyChord) -> String {
    let mut name = String::new();
    let command = if cfg!(target_os = "macos") {
        "Cmd+"
    } else {
        "Super+"
    };
    for (held, word) in [
        (Modifiers::CTRL, "Ctrl+"),
        (Modifiers::ALT, "Alt+"),
        (Modifiers::SHIFT, "Shift+"),
        (Modifiers::SUPER, command),
    ] {
        if chord.mods.contains(held) {
            name.push_str(word);
        }
    }
    match chord.key {
        Key::Char(' ') => name.push_str("Space"),
        Key::Char(c) => name.extend(c.to_uppercase()),
        Key::F(n) => name.push_str(&format!("F{n}")),
        Key::PageUp => name.push_str("Page Up"),
        Key::PageDown => name.push_str("Page Down"),
        other => name.push_str(&format!("{other:?}")),
    }
    name
}

/// Why `chord` cannot become a shortcut of `action`.
fn refusal(
    page: &SettingsUi,
    settings: &Settings,
    action: Action,
    chord: KeyChord,
) -> Option<String> {
    let name = chord_name(chord);
    let owner = settings
        .shortcuts
        .iter()
        .find(|s| s.chord == chord && s.action != action)
        .map(|s| action_name(s.action));
    // A chord the program keeps may be given to the action of the same name: Cmd+, on macOS.
    let fixed = || {
        let reserved = &page.environment.reserved;
        let found = reserved.iter().find(|(taken, _)| *taken == chord);
        found
            .map(|(_, what)| (*what).to_owned())
            .filter(|what| *what != action_name(action))
    };
    if let Some(owner) = owner.or_else(fixed) {
        return Some(format!(
            "{name} is already used by {owner}. Nothing changed."
        ));
    }
    let held = Modifiers::CTRL | Modifiers::ALT | Modifiers::SUPER;
    let alone = matches!(chord.key, Key::F(_) | Key::Menu);
    (!alone && !chord.mods.intersects(held)).then(|| {
        format!("{name} would be taken from the shell. Add Ctrl or Alt, or use a function key.")
    })
}

/// The key pressed while a shortcut waits for its new keys.
pub fn capture(
    page: &mut SettingsUi,
    settings: &Settings,
    action: Action,
    event: &KeyEvent,
) -> Option<Request> {
    if event.repeat {
        return None;
    }
    if event.key == Key::Escape && event.mods.is_empty() {
        page.capture = None;
        page.message = None;
        return None;
    }
    let chord = KeyChord {
        key: event.key,
        mods: event.mods,
    };
    change(page, settings, action, chord)
}

fn change(
    page: &mut SettingsUi,
    settings: &Settings,
    action: Action,
    chord: KeyChord,
) -> Option<Request> {
    if let Some(why) = refusal(page, settings, action, chord) {
        // Still waiting: the next keys may be free.
        page.say(why, true);
        return None;
    }
    page.capture = None;
    if settings
        .shortcuts
        .iter()
        .any(|s| s.action == action && s.chord == chord)
    {
        page.message = None;
        return None;
    }
    page.say(
        format!("{} is now {}.", action_name(action), chord_name(chord)),
        false,
    );
    Some(Request::Apply(Change::SetShortcut(action, Some(chord))))
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let defaults = default_shortcuts();
    kit::group(ui, "Shortcuts", |ui| {
        kit::hint(
            ui,
            "Choose Change, then press the new keys. Esc cancels. Keys that are taken are refused.",
        );
        for action in listed() {
            let chords: Vec<String> = settings
                .shortcuts
                .iter()
                .filter(|s| s.action == action)
                .map(|s| chord_name(s.chord))
                .collect();
            let waiting = page.capture == Some(action);
            let default = defaults
                .iter()
                .find(|s| s.action == action)
                .map(|s| s.chord);
            let now = settings.shortcuts.iter().find(|s| s.action == action);
            let changed = now.map(|s| s.chord) != default;
            let name = action_name(action);
            ui.horizontal_wrapped(|ui| {
                let narrow = ui.available_width() < 400.0;
                let width = if narrow { ui.available_width() } else { 190.0 };
                let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
                ui.painter().text(
                    rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    &name,
                    egui::FontId::proportional(12.0),
                    kit::TEXT,
                );
                let keys = match (waiting, chords.is_empty()) {
                    (true, _) => "press keys…".to_owned(),
                    (false, true) => "none".to_owned(),
                    (false, false) => chords.join(", "),
                };
                let ink = if waiting { kit::WARN } else { kit::TEXT };
                let (rect, _) = ui.allocate_exact_size(vec2(136.0, 24.0), Sense::hover());
                ui.painter().text(
                    rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    keys,
                    egui::FontId::monospace(12.0),
                    ink,
                );
                let label = if waiting { "Cancel" } else { "Change" };
                let change_button = kit::button(ui, label);
                change_button.widget_info(|| {
                    let spoken = format!("{label} {name}");
                    egui::WidgetInfo::labeled(egui::Role::Button, true, spoken)
                });
                if change_button.clicked() {
                    page.capture = (!waiting).then_some(action);
                    page.message = None;
                }
                let reset = kit::button_if(ui, changed, "Reset");
                reset.widget_info(|| {
                    let spoken = format!("Reset {name}");
                    egui::WidgetInfo::labeled(egui::Role::Button, changed, spoken)
                });
                if reset.clicked() {
                    match default {
                        Some(chord) => out.extend(change(page, settings, action, chord)),
                        None => out.push(Request::Apply(Change::SetShortcut(action, None))),
                    }
                }
            });
        }
    });
}
