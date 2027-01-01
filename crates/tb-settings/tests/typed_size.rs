//! A size typed into the number fields of a picture (BH-start-24, 25).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{ArtColor, ArtSource, Charset, Crop, Layout, Piece, PieceKind, Template};
use tb_settings::egui::accesskit::{Action, ActionRequest, TreeUpdate};
use tb_settings::egui::{self, Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

/// One frame of a tall window. What is asked is applied to the only template, as the program does.
fn frame(
    context: &egui::Context,
    ui: &mut SettingsUi,
    settings: &mut Settings,
    events: Vec<Event>,
) -> TreeUpdate {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 3000.0))),
        events,
        ..Default::default()
    };
    let mut requests = Vec::new();
    let mut output = context.run_ui(input, |root| {
        requests.extend(ui.show(root, settings, History::default()));
    });
    output.textures_delta.clear();
    for request in requests {
        if let Request::Apply(Change::EditTemplate(
            _,
            TemplateEdit::At(_, SizeEdit::UpdatePiece(piece)),
        )) = request
        {
            settings.own_templates[0].pieces[0] = piece;
        }
    }
    output.platform_output.accesskit_update.expect("a tree")
}

// Bug: every keystroke resizes. The "3" of "30" is raised to the least width, the rounding of the
// crop leaves 7 of it, the field takes "7" back and the "0" makes it 70.
#[test]
fn a_typed_width_is_the_width_of_the_cropped_picture() {
    // The theme's 34 by 12 picture, with 10 columns cut off each side: 14 show.
    let art = Piece {
        id: PieceId::new("picture"),
        visible: true,
        x: 0,
        y: 0,
        width: 14,
        height: 12,
        kind: PieceKind::Art {
            source: ArtSource::Theme,
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop {
                left: 10,
                right: 10,
                ..Crop::default()
            },
            size: None,
            frame: None,
            widest: None,
        },
    };
    let template = Template::new(
        TemplateId::new("mine"),
        "Mine",
        Layout::default(),
        vec![art],
    );
    let mut settings = Settings {
        template: template.id.clone(),
        own_templates: vec![template],
        ..Settings::default()
    };
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Layout);
    let mut run = |events| frame(&context, &mut ui, &mut settings, events);

    for _ in 0..3 {
        run(Vec::new());
    }
    // The number field that the "Width" label names, focused as a screen reader does it, which
    // starts to edit it as text.
    let tree = run(Vec::new());
    let width = tree
        .nodes
        .iter()
        .find(|(_, n)| n.value() == Some("Width"))
        .expect("the label")
        .0;
    let field = tree
        .nodes
        .iter()
        .find(|(_, n)| n.labelled_by().contains(&width))
        .expect("the field")
        .0;
    run(vec![Event::AccessKitActionRequest(ActionRequest {
        action: Action::Focus,
        target_tree: tree.tree_id,
        target_node: field,
        data: None,
    })]);
    run(Vec::new());
    run(vec![Event::Text("3".into())]);
    run(vec![Event::Text("0".into())]);
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    run(vec![enter]);
    run(Vec::new());

    let piece = &settings.own_templates[0].pieces[0];
    let PieceKind::Art { crop, size, .. } = &piece.kind else {
        panic!("not a picture");
    };
    let shown = crop.of(size.expect("a size of its own").cells());
    assert_eq!((shown.cols, piece.width), (30, 30));
}
