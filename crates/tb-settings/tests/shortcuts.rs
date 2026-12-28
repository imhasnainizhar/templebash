//! Settings driven as a user drives it: a real egui frame, pointer clicks and key presses.

use tb_core::action::{Action, KeyChord};
use tb_core::change::Change;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_core::settings::Settings;
use tb_settings::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

/// One frame of a 1000 by 700 window. Returns each node's text and middle.
fn frame(
    context: &egui::Context,
    ui: &mut SettingsUi,
    events: Vec<Event>,
) -> Vec<(String, Option<Pos2>)> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
        events,
        ..Default::default()
    };
    let settings = Settings::default();
    let mut output = context.run_ui(input, |root| {
        ui.show(root, &settings, History::default());
    });
    // Nothing paints here.
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update.expect("a tree");
    tree.nodes
        .iter()
        .filter_map(|(_, node)| {
            let text = node.label().or_else(|| node.value())?.to_owned();
            let middle = node
                .bounds()
                .map(|b| Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0));
            Some((text, middle))
        })
        .collect()
}

fn press(chord: KeyChord) -> KeyEvent {
    KeyEvent {
        key: chord.key,
        mods: chord.mods,
        text: None,
        repeat: false,
    }
}

#[test]
fn a_chord_in_use_is_refused_and_its_owner_named() {
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Shortcuts);
    frame(&context, &mut ui, Vec::new());
    let shown = frame(&context, &mut ui, Vec::new());
    let at = shown
        .iter()
        .find(|(text, _)| text == "Change New window")
        .and_then(|(_, middle)| *middle)
        .expect("a button to change the shortcut of New window");
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&context, &mut ui, vec![Event::PointerMoved(at)]);
    frame(&context, &mut ui, vec![button(true)]);
    frame(&context, &mut ui, vec![button(false)]);

    let settings = Settings::default();
    let new_tab = settings
        .shortcuts
        .iter()
        .find(|s| s.action == Action::NewTab)
        .expect("a default shortcut for New tab")
        .chord;
    assert_eq!(ui.key(&press(new_tab), &settings), Some(Vec::new()));
    let shown = frame(&context, &mut ui, Vec::new());
    assert!(
        shown
            .iter()
            .any(|(text, _)| text.ends_with(" is already used by New tab. Nothing changed.")),
        "no refusal in {shown:?}"
    );

    // Still waiting for keys, and free ones are taken.
    let chord = KeyChord {
        key: Key::Char('j'),
        mods: Modifiers::ALT,
    };
    let change = Change::SetShortcut(Action::NewWindow, Some(chord));
    assert_eq!(
        ui.key(&press(chord), &settings),
        Some(vec![Request::Apply(change)])
    );
}
