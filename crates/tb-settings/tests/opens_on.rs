//! The size Layout opens on (BH-set-04).

use tb_core::geom::GridSize;
use tb_core::settings::Settings;
use tb_settings::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, accesskit, vec2};
use tb_settings::{History, Section, SettingsUi};

/// One frame of a 1000 by 700 window: the picked size, and where the Wide choice is.
fn frame(context: &egui::Context, ui: &mut SettingsUi, events: Vec<Event>) -> (String, Pos2) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
        events,
        ..Default::default()
    };
    let settings = Settings::default();
    let mut output = context.run_ui(input, |root| {
        ui.show(root, &settings, History::default());
    });
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update.expect("a tree");
    let (mut picked, mut wide) = (String::new(), Pos2::ZERO);
    for (_, node) in &tree.nodes {
        let Some(label) = node.label() else { continue };
        if node.toggled() == Some(accesskit::Toggled::True) && label.ends_with(')') {
            picked = label.to_owned();
        }
        if let (true, Some(b)) = (label == "Wide (112)", node.bounds()) {
            wide = Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0);
        }
    }
    (picked, wide)
}

fn opened(columns: u16) -> (egui::Context, SettingsUi) {
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.set_view(Some(GridSize::new(columns, 60)));
    ui.open(Section::Layout);
    for _ in 0..3 {
        frame(&context, &mut ui, Vec::new());
    }
    (context, ui)
}

/// Bug: in a large window Layout edits the wide size, which that window does not show, or it
/// goes back to Large after the user chose another size.
#[test]
fn layout_opens_on_large_in_a_large_window_and_keeps_a_later_choice() {
    let (context, mut ui) = opened(159);
    assert_eq!(frame(&context, &mut ui, Vec::new()).0, "Wide (112)");

    let (context, mut ui) = opened(160);
    let (picked, wide) = frame(&context, &mut ui, Vec::new());
    assert_eq!(picked, "Large (200)");

    let button = |pressed| Event::PointerButton {
        pos: wide,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for events in [
        vec![Event::PointerMoved(wide)],
        vec![button(true)],
        vec![button(false)],
        Vec::new(),
    ] {
        frame(&context, &mut ui, events);
    }
    assert_eq!(frame(&context, &mut ui, Vec::new()).0, "Wide (112)");
}
