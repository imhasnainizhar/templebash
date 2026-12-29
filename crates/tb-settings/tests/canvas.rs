//! The edges of the Layout canvas.

use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{BoxLine, Layout, LineValue, Piece, PieceKind, Template, TextBox};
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

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    time: f64,
}

impl Window {
    /// Settings at Layout, with two boxes at the left of the canvas.
    fn new() -> Self {
        let template = Template {
            id: TemplateId::new("mine"),
            name: "Mine".into(),
            layout: Layout::default(),
            pieces: vec![words("top", 0), words("low", 6)],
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

    /// One frame of a 1000 by 500 window: what was drawn, and where the two boxes are.
    fn frame(&mut self, events: Vec<Event>) -> (Vec<ClippedShape>, [Rect; 2]) {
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
        let boxes = ["top on the canvas", "low on the canvas"].map(|label| {
            let node = tree.nodes.iter().find(|(_, n)| n.label() == Some(label));
            let b = node.and_then(|(_, n)| n.bounds()).expect(label);
            Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            )
        });
        (output.shapes, boxes)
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
    let (shapes, [top, _]) = window.frame(Vec::new());
    let ring = shapes.iter().find_map(|c| match &c.shape {
        Shape::Rect(r) if r.stroke.width == 2.0 && r.rect.contains_rect(top) => {
            Some((r.rect.expand(r.stroke.width), c.clip_rect))
        }
        _ => None,
    });
    let (ring, clip) = ring.expect("a ring round the focused box");
    assert!(clip.contains_rect(ring), "{ring:?} is cut to {clip:?}");
}
