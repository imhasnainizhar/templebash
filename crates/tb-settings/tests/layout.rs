//! A piece dragged on the Layout canvas is drawn where it was dropped.

use std::collections::HashMap;

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::start::{self, Screen};
use tb_core::template::{
    Anchor, ArtColor, ArtSource, BoxLine, Charset, Crop, Layout, LineValue, Piece, PieceKind,
    SizeClass, Template, TextBox,
};
use tb_settings::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

fn art(id: &str, x: u16, y: u16, width: u16, height: u16) -> Piece {
    Piece {
        id: PieceId::new("art"),
        visible: true,
        x,
        y,
        width,
        height,
        kind: PieceKind::Art {
            source: ArtSource::Piece(ArtId::new(id)),
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
            size: None,
            frame: None,
            widest: None,
        },
    }
}

fn words(x: u16, y: u16) -> Piece {
    Piece {
        id: PieceId::new("words"),
        visible: true,
        x,
        y,
        width: 20,
        height: 0,
        kind: PieceKind::Text(TextBox {
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Text("DROPPED".into()),
            }],
            ..TextBox::default()
        }),
    }
}

fn with(pieces: Vec<Piece>) -> Settings {
    let template = Template {
        id: TemplateId::new("mine"),
        name: "Mine".into(),
        note: String::new(),
        // The one that centres art that stands near the middle.
        layout: Layout {
            anchor: Anchor::Spread,
            ..Layout::default()
        },
        pieces,
        large: None,
        medium: None,
        small: None,
    };
    Settings {
        template: template.id.clone(),
        own_templates: vec![template],
        ..Settings::default()
    }
}

/// One frame of a 1000 by 700 window. Returns where the node called `label` is.
fn frame(
    context: &egui::Context,
    ui: &mut SettingsUi,
    settings: &Settings,
    events: Vec<Event>,
    label: &str,
) -> (Vec<Request>, Option<Rect>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
        events,
        ..Default::default()
    };
    let mut requests = Vec::new();
    let mut output = context.run_ui(input, |root| {
        requests.extend(ui.show(root, settings, History::default()));
    });
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update.expect("a tree");
    let bounds = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .and_then(|(_, node)| node.bounds());
    let rect = bounds.map(|b| {
        Rect::from_min_max(
            Pos2::new(b.x0 as f32, b.y0 as f32),
            Pos2::new(b.x1 as f32, b.y1 as f32),
        )
    });
    (requests, rect)
}

/// Drags the piece called `label`, which is `cols` by `rows` cells, and saves what Settings asks.
fn drag(settings: &mut Settings, label: &str, (cols, rows): (u16, u16), (dcol, drow): (i16, i16)) {
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Layout);
    for _ in 0..3 {
        frame(&context, &mut ui, settings, Vec::new(), label);
    }
    let (_, rect) = frame(&context, &mut ui, settings, Vec::new(), label);
    let rect = rect.expect("the piece on the canvas");
    let cell = vec2(
        rect.width() / f32::from(cols),
        rect.height() / f32::from(rows),
    );
    let from = rect.min + cell * 0.5;
    let to = from + vec2(f32::from(dcol) * cell.x, f32::from(drow) * cell.y);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let start = from + vec2(0.0, 12.0);
    let steps = [
        vec![Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![Event::PointerMoved(start)],
        // Moved and released at once, so that the page has no frame to scroll in between.
        vec![Event::PointerMoved(to), button(to, false)],
    ];
    let mut asked = Vec::new();
    for events in steps {
        asked.extend(frame(&context, &mut ui, settings, events, label).0);
    }
    let [
        Request::Apply(Change::EditTemplate(
            _,
            TemplateEdit::At(SizeClass::Wide, SizeEdit::UpdatePiece(piece)),
        )),
    ] = &asked[..]
    else {
        panic!("one edit for one drag, not {asked:?}");
    };
    let saved = &mut settings.own_templates[0].pieces;
    *saved
        .iter_mut()
        .find(|p| p.id == piece.id)
        .expect("the piece") = piece.clone();
}

/// The first column and row where the start screen shows any of `chars`, within `rows`.
fn drawn(settings: &Settings, first_row: usize, chars: impl Fn(char) -> bool) -> (usize, usize) {
    let canvas = start::compose(&Screen {
        template: &settings.own_templates[0],
        columns: 112,
        rows: u16::MAX,
        time_ms: 0,
        cell_width: 8.4,
        theme_art: &ArtId::new("midnight-moon"),
        own_art: &[],
        values: &HashMap::new(),
    });
    let found = canvas
        .rows()
        .iter()
        .enumerate()
        .skip(first_row)
        .find_map(|(row, cells)| cells.iter().position(|c| chars(c.ch)).map(|col| (col, row)));
    found.expect("something drawn")
}

#[test]
fn a_box_dropped_below_tall_art_stays_there() {
    let mut settings = with(vec![art("temple-full", 4, 3, 104, 30), words(10, 0)]);
    drag(&mut settings, "Text box 1 on the canvas", (20, 1), (7, 36));
    assert_eq!(drawn(&settings, 33, |c| c == 'D'), (17, 36));
}

#[test]
fn art_dropped_near_the_middle_is_not_pulled_to_the_centre() {
    // Its box is wider than the piece, as in the built-ins, and centred art is centred by its box.
    let mut settings = with(vec![art("midnight-moon", 0, 0, 36, 14)]);
    let start = drawn(&settings, 0, |c| c != ' ');
    drag(&mut settings, "Art on the canvas", (34, 12), (40, 0));
    assert_eq!(drawn(&settings, 0, |c| c != ' '), (start.0 + 40, start.1));
}
