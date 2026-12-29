//! What `say` reports is on screen wherever Settings is.

use tb_core::settings::Settings;
use tb_settings::egui::{self, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Section, SettingsUi};

/// Whether a window of this height shows `message` in `section`.
fn shows(section: Section, height: f32) -> bool {
    let message = "Nothing changed.";
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(section);
    ui.say(message, true);
    let settings = Settings::default();
    let mut frame = || {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, height))),
            ..Default::default()
        };
        let mut output = context.run_ui(input, |root| {
            ui.show(root, &settings, History::default());
        });
        output.textures_delta.clear();
        output.platform_output.accesskit_update.expect("a tree")
    };
    frame();
    frame()
        .nodes
        .iter()
        .any(|(_, node)| node.label().or_else(|| node.value()) == Some(message))
}

#[test]
fn a_message_shows_in_plugins() {
    assert!(shows(Section::Plugins, 700.0));
}

#[test]
fn a_message_shows_in_a_low_window() {
    assert!(shows(Section::Shortcuts, 300.0));
}
