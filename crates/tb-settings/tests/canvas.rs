//! The edges of the Layout canvas: the ring of a piece at its side, and a drag past the view.

use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    ArtColor, ArtSource, BoxLine, Charset, Crop, Layout, LineValue, Piece, PieceKind, Template,
    TextBox,
};
use tb_settings::egui::{
    self, Event, PointerButton, Pos2, RawInput, Rect, Shape, epaint::ClippedShape, vec2,
};
use tb_settings::{History, Section, SettingsUi};

fn words(id: &str, y: u16) -> Piece {
    Piece {
        id: PieceId::new(id),
        visible: true,
        x: 0,
        y,
        width: 20,
        height: 0,
        kind: PieceKind::Text(TextBox {
            title: id.into(),
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Text("words".into()),
            }],
            ..TextBox::default()
        }),
    }
}

/// Art beside the boxes: picking it opens a list that scrolls by itself, below the canvas.
fn art() -> Piece {
    Piece {
        id: PieceId::new("art"),
        x: 60,
        width: 36,
        height: 14,
        kind: PieceKind::Art {
            source: ArtSource::Theme,
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
            size: None,
            frame: None,
            widest: None,
        },
        ..words("art", 0)
    }
}

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    time: f64,
}

impl Window {
    /// Settings at Layout, with two boxes at the left of the canvas and art beside them.
    fn new() -> Self {
        let template = Template {
            id: TemplateId::new("mine"),
            name: "Mine".into(),
            note: String::new(),
            layout: Layout::default(),
            pieces: vec![words("top", 0), words("low", 6), art()],
            large: None,
            medium: None,
            small: None,
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Layout);
        let settings = Settings {
            template: template.id.clone(),
            own_templates: vec![template],
            ..Settings::default()
        };
        let mut window = Self {
            context,
            ui,
            settings,
            time: 0.0,
        };
        for _ in 0..3 {
            window.frame(Vec::new());
        }
        window
    }

    /// One frame of a 1000 by 500 window: what was drawn, and where the three pieces are.
    fn frame(&mut self, events: Vec<Event>) -> (Vec<ClippedShape>, [Rect; 3]) {
        self.time += 1.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 500.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut output = self.context.run_ui(input, |root| {
            self.ui.show(root, &self.settings, History::default());
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let names = [
            "top on the canvas",
            "low on the canvas",
            "Art on the canvas",
        ];
        let pieces = names.map(|label| {
            let node = tree.nodes.iter().find(|(_, n)| n.label() == Some(label));
            let b = node.and_then(|(_, n)| n.bounds()).expect(label);
            Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            )
        });
        (output.shapes, pieces)
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Bug: the ring of a piece at column 0 is clipped on its left.
#[test]
fn the_ring_of_a_piece_at_the_side_is_whole() {
    let mut window = Window::new();
    let at = window.frame(Vec::new()).1[0].center();
    window.frame(vec![Event::PointerMoved(at)]);
    window.frame(vec![button(at, true), button(at, false)]);
    let (shapes, [top, ..]) = window.frame(Vec::new());
    let ring = shapes.iter().find_map(|c| match &c.shape {
        Shape::Rect(r) if r.stroke.width == 2.0 && r.rect.contains_rect(top) => {
            Some((r.rect.expand(r.stroke.width), c.clip_rect))
        }
        _ => None,
    });
    let (ring, clip) = ring.expect("a ring round the focused box");
    assert!(clip.contains_rect(ring), "{ring:?} is cut to {clip:?}");
}

/// Bug: a piece dragged below the view leaves it, and the page does not follow.
#[test]
fn a_drag_past_the_view_scrolls_the_page() {
    let mut window = Window::new();
    let (_, [_, low, art]) = window.frame(Vec::new());
    let from = art.center();
    window.frame(vec![Event::PointerMoved(from)]);
    window.frame(vec![button(from, true)]);
    window.frame(vec![Event::PointerMoved(from + vec2(0.0, 12.0))]);
    let past = Pos2::new(from.x, 560.0);
    window.frame(vec![Event::PointerMoved(past)]);
    for _ in 0..10 {
        window.frame(Vec::new());
    }
    let (_, [_, moved, _]) = window.frame(Vec::new());
    assert!(moved.top() < low.top(), "still at {moved:?}");
}
