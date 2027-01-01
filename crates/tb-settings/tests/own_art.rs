//! The sizes Layout offers for the art of a piece: those of that picture and of no other.

use tb_core::art;
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{ArtColor, ArtSource, Charset, Crop, Layout, Piece, PieceKind, Template};
use tb_settings::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Section, SettingsUi};

/// One picture as the converter makes it: each size falls back to the next smaller one.
fn picture(base: &str, widths: &[u16]) -> Vec<art::TextArt> {
    let ids: Vec<ArtId> = ["", ".large", ".small"]
        .iter()
        .take(widths.len())
        .map(|end| ArtId::new(format!("{base}{end}")))
        .collect();
    let mut all = Vec::new();
    for (i, &columns) in widths.iter().enumerate() {
        let mut piece = art::library()[0].clone();
        piece.id = ids[i].clone();
        piece.name = base.into();
        piece.columns = columns;
        piece.rows = 2;
        piece.lines = vec!["#".repeat(columns.into()); 2];
        piece.roles = vec!["t".repeat(columns.into()); 2];
        piece.fallback = ids.get(i + 1).cloned();
        all.push(piece);
    }
    all
}

/// The labels on screen after the art piece showing `shown` is picked in Layout.
fn layout_of(own_art: Vec<art::TextArt>, shown: &str) -> Vec<String> {
    let piece = Piece {
        id: PieceId::new("art"),
        visible: true,
        x: 0,
        y: 0,
        width: 80,
        height: 2,
        kind: PieceKind::Art {
            source: ArtSource::Piece(ArtId::new(shown)),
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
            size: None,
            frame: None,
            widest: None,
        },
    };
    let template = Template {
        id: TemplateId::new("mine"),
        name: "Mine".into(),
        note: String::new(),
        layout: Layout::default(),
        pieces: vec![piece],
        large: None,
        medium: None,
        small: None,
    };
    let settings = Settings {
        template: template.id.clone(),
        own_templates: vec![template],
        own_art,
        ..Settings::default()
    };
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut ui = SettingsUi::default();
    ui.open(Section::Layout);
    let mut frame = |events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
            events,
            ..Default::default()
        };
        let mut output = context.run_ui(input, |root| {
            ui.show(root, &settings, History::default());
        });
        output.textures_delta.clear();
        output.platform_output.accesskit_update.expect("a tree")
    };
    for _ in 0..3 {
        frame(Vec::new());
    }
    let tree = frame(Vec::new());
    let bounds = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Art on the canvas"))
        .and_then(|(_, node)| node.bounds())
        .expect("the art on the canvas");
    let at = Pos2::new(bounds.x0 as f32 + 2.0, bounds.y0 as f32 + 2.0);
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(vec![Event::PointerMoved(at)]);
    frame(vec![button(true)]);
    frame(vec![button(false)]);
    frame(Vec::new())
        .nodes
        .iter()
        .filter_map(|(_, node)| Some(node.label().or_else(|| node.value())?.to_owned()))
        .collect()
}

/// The size choices among `labels`, such as `40×2`.
fn sizes(labels: &[String]) -> Vec<&str> {
    let size = |l: &&String| {
        l.split_once('×')
            .is_some_and(|(w, h)| w.parse::<u16>().is_ok() && h.parse::<u16>().is_ok())
    };
    let mut found: Vec<&str> = labels.iter().filter(size).map(String::as_str).collect();
    // The tree lists them in no order.
    found.sort_unstable();
    found
}

#[test]
fn a_picture_of_the_users_own_offers_each_of_its_sizes() {
    let own = picture("own-cat", &[80, 40, 20]);
    assert_eq!(sizes(&layout_of(own, "own-cat")), ["20×2", "40×2", "80×2"]);
}

#[test]
fn pictures_with_look_alike_names_are_not_sizes_of_each_other() {
    // Added as `cat.png` and `cat small.png`.
    let mut own = picture("own-cat", &[80, 40]);
    own.extend(picture("own-cat-small", &[30]));
    assert_eq!(sizes(&layout_of(own, "own-cat")), ["40×2", "80×2"]);
}
