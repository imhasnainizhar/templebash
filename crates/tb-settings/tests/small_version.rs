//! A picture drawn as its smaller version, resized on the Layout canvas (BH-start-24).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    ArtColor, ArtSize, ArtSource, Charset, Crop, Layout, Piece, PieceKind, Template,
};
use tb_settings::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

/// One frame of a tall window. Returns what was asked and the middle of the node called `label`.
fn frame(
    context: &egui::Context,
    ui: &mut SettingsUi,
    settings: &Settings,
    events: Vec<Event>,
    label: &str,
) -> (Vec<Request>, Option<Pos2>) {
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
    let tree = output.platform_output.accesskit_update.expect("a tree");
    let node = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label));
    let middle = node
        .and_then(|(_, node)| node.bounds())
        .map(|b| Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0));
    (requests, middle)
}

// Bug: the ratio of the wanted and drawn cells is applied to the large picture while its 34 column
// version is drawn, so one column narrower saves a picture of 70 columns, which grows to the 44 of
// the window.
#[test]
fn narrower_starts_from_the_smaller_version_that_is_drawn() {
    let art = Piece {
        id: PieceId::new("fish"),
        visible: true,
        x: 0,
        y: 0,
        width: 72,
        height: 22,
        kind: PieceKind::Art {
            source: ArtSource::Piece(ArtId::new("aquarium")),
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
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
    let settings = Settings {
        template: template.id.clone(),
        own_templates: vec![template],
        ..Settings::default()
    };
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Layout);
    let mut run = |events, label: &str| frame(&context, &mut ui, &settings, events, label);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };

    for _ in 0..3 {
        run(Vec::new(), "");
    }
    for label in ["Small (44)", "Art on the canvas"] {
        let at = run(Vec::new(), label).1.expect(label);
        run(vec![Event::PointerMoved(at)], "");
        run(vec![button(at, true)], "");
        run(vec![button(at, false)], "");
        for _ in 0..2 {
            run(Vec::new(), "");
        }
    }
    let narrower = Event::Key {
        key: Key::ArrowLeft,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    };
    let asked = run(vec![narrower], "").0;

    let [
        Request::Apply(Change::EditTemplate(_, TemplateEdit::At(_, SizeEdit::UpdatePiece(piece)))),
    ] = &asked[..]
    else {
        panic!("one edit, not {asked:?}");
    };
    let PieceKind::Art { size, .. } = &piece.kind else {
        panic!("not a picture");
    };
    // One column less than the 34 by 12 that were drawn.
    let wanted = ArtSize {
        columns: 33,
        rows: 12,
    };
    assert_eq!((*size, piece.width), (Some(wanted), 33));
}
