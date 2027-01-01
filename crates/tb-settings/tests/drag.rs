//! A drag on the Layout canvas that the pointer or another window interrupts.

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    BoxLine, Layout, LineValue, Piece, PieceKind, SizeClass, Template, TextBox,
};
use tb_settings::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    time: f64,
}

impl Window {
    /// Settings at Layout, with one box on the canvas.
    fn new() -> Self {
        let piece = Piece {
            id: PieceId::new("top"),
            visible: true,
            x: 0,
            y: 0,
            width: 20,
            height: 0,
            kind: PieceKind::Text(TextBox {
                title: "top".into(),
                lines: vec![BoxLine {
                    label: String::new(),
                    value: LineValue::Text("words".into()),
                }],
                ..TextBox::default()
            }),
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

    /// One frame: the pieces it saved, and the middle of the box.
    fn frame(&mut self, events: Vec<Event>) -> (Vec<Piece>, Pos2) {
        self.time += 1.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests = self.ui.show(root, &self.settings, History::default());
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let node = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("top on the canvas"));
        let b = node.and_then(|(_, n)| n.bounds()).expect("the box");
        let middle = Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0);
        let saved = requests
            .into_iter()
            .filter_map(|request| match request {
                Request::Apply(Change::EditTemplate(
                    _,
                    TemplateEdit::At(SizeClass::Wide, SizeEdit::UpdatePiece(piece)),
                )) => Some(piece),
                _ => None,
            })
            .collect();
        (saved, middle)
    }

    /// Takes hold of the box and drags it down and right. Returns where the pointer is.
    fn drag(&mut self) -> Pos2 {
        let from = self.frame(Vec::new()).1;
        let to = from + vec2(80.0, 80.0);
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(Vec::new());
        to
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

// Bug: a release outside the window never arrives, and the box then follows the free pointer.
#[test]
fn a_drag_ends_when_the_pointer_leaves_the_window() {
    let mut window = Window::new();
    let at = window.drag();
    let saved = window.frame(vec![Event::PointerGone]).0;
    assert_eq!(saved.len(), 1, "{saved:?}");
    assert!(saved[0].y > 0);
    let later = window
        .frame(vec![Event::PointerMoved(at + vec2(80.0, 0.0))])
        .0;
    let released = window.frame(vec![button(at, false)]).0;
    assert!(later.is_empty() && released.is_empty());
}

// Bug: ending a drag puts back the values the piece had when the drag started.
#[test]
fn a_drag_keeps_what_changed_in_the_piece_meanwhile() {
    let mut window = Window::new();
    let at = window.drag();
    window.settings.own_templates[0].pieces[0].width = 30;
    window.frame(Vec::new());
    let saved = window.frame(vec![button(at, false)]).0;
    assert_eq!(saved.len(), 1, "{saved:?}");
    assert_eq!(saved[0].width, 30);
    assert!(saved[0].y > 0);
}
