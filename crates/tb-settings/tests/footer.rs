//! The line at the bottom while a plugin action runs.

use tb_core::settings::Settings;
use tb_settings::egui::{self, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Section, SettingsUi};

// Bug: an old "Undone." takes the place of what is running, beside its Cancel button.
#[test]
fn a_message_does_not_hide_the_running_plugin_action() {
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Plugins);
    ui.say("Undone.", false);
    let settings = Settings::default();
    let mut frame = || {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
            ..Default::default()
        };
        let mut output = context.run_ui(input, |root| {
            ui.show(root, &settings, History::default());
        });
        output.textures_delta.clear();
        output.platform_output.accesskit_update.expect("a tree")
    };
    frame();
    let tree = frame();
    // The footer is the lowest strip of the window.
    let footer: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| {
            n.bounds()
                .is_some_and(|b| b.y0 > 500.0 && b.y1 - b.y0 < 28.0)
        })
        .filter_map(|(_, n)| n.label().or_else(|| n.value()))
        .collect();
    assert!(footer.contains(&"Listing plugins…"), "{footer:?}");
    assert!(footer.contains(&"Cancel"), "{footer:?}");
}
