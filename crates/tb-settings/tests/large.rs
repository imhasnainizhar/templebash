//! The canvas of the large size and "As in this window" (BH-set-15).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::geom::GridSize;
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::start::{self, Canvas, CommandValues, Screen};
use tb_core::template::{
    Arrangement, ArtColor, ArtSize, ArtSource, BoxLine, Charset, Crop, Layout, LineValue, Piece,
    PieceKind, SizeClass, Template, TextBox,
};
use tb_settings::egui::accesskit::{Action, ActionRequest, NodeId, TreeId};
use tb_settings::egui::{self, Event, Key, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{Environment, History, Request, Section, SettingsUi};

fn words(id: &str, x: u16, y: u16) -> Piece {
    Piece {
        id: PieceId::new(id),
        visible: true,
        x,
        y,
        width: 40,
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

fn picture(id: &str, y: u16) -> Piece {
    Piece {
        id: PieceId::new(id),
        width: 60,
        height: 30,
        kind: PieceKind::Art {
            source: ArtSource::Piece(ArtId::new("midnight-moon")),
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
            size: Some(ArtSize::new(60, 30)),
            frame: None,
            widest: None,
        },
        ..words(id, 0, y)
    }
}

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    /// The identifiers of the nodes of the last frame, by their labels.
    ids: Vec<(String, TreeId, NodeId)>,
    /// What the last frame painted as rectangles.
    painted: Vec<Rect>,
}

impl Window {
    /// Settings at Layout, for a template whose large size holds `pieces`.
    fn new(pieces: Vec<Piece>) -> Self {
        let template = Template {
            id: TemplateId::new("mine"),
            name: "Mine".into(),
            note: String::new(),
            layout: Layout::default(),
            pieces: pieces.clone(),
            large: Some(Arrangement {
                layout: Layout::default(),
                pieces,
            }),
            medium: None,
            small: None,
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.set_environment(Environment {
            as_in_view: Some(as_in_view),
            ..Environment::default()
        });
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
            ids: Vec::new(),
            painted: Vec::new(),
        };
        for _ in 0..3 {
            window.frame(Vec::new());
        }
        window
    }

    /// One frame of a 1000 by 700 window: what was asked, and every node by its label with
    /// whether it is off.
    fn frame(&mut self, events: Vec<Event>) -> (Vec<Request>, Vec<(String, Rect, bool)>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &self.settings, History::default()));
        });
        output.textures_delta.clear();
        let shapes = output.shapes.iter();
        let rects = shapes.filter_map(|each| match &each.shape {
            egui::Shape::Rect(rect) => Some(rect.rect),
            _ => None,
        });
        self.painted = rects.collect();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let ids = tree.nodes.iter().filter_map(|(id, node)| {
            let label = node.label()?.to_owned();
            Some((label, tree.tree_id, *id))
        });
        self.ids = ids.collect();
        let nodes = tree.nodes.iter().filter_map(|(_, node)| {
            let b = node.bounds()?;
            let rect = Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            );
            Some((node.label()?.to_owned(), rect, node.is_disabled()))
        });
        (requests, nodes.collect())
    }

    /// Presses the first control labelled `label`, wherever the page has scrolled it, and gives
    /// what it asks for.
    fn press(&mut self, label: &str) -> Vec<Request> {
        let named = self.ids.iter().find(|(l, ..)| l == label).expect(label);
        let (target_tree, target_node) = (named.1, named.2);
        let mut asked = self
            .frame(vec![Event::AccessKitActionRequest(ActionRequest {
                action: Action::Click,
                target_tree,
                target_node,
                data: None,
            })])
            .0;
        asked.extend(self.frame(Vec::new()).0);
        asked
    }

    fn node(&mut self, label: &str) -> Option<(Rect, bool)> {
        let (_, nodes) = self.frame(Vec::new());
        let found = nodes.into_iter().find(|(l, ..)| l == label);
        found.map(|(_, rect, off)| (rect, off))
    }

    fn click(&mut self, label: &str) {
        let at = self.node(label).expect(label).0.center();
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(at, true)]);
        self.frame(vec![button(at, false)]);
        self.frame(Vec::new());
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

fn as_in_view(screen: &Screen<'_>, commands: &CommandValues, narrowest: u16) -> Canvas {
    start::compose_narrowest_with(screen, screen.values, commands, commands, narrowest)
}

/// Where the one edit of the large size in `asked` puts its piece.
fn put(asked: &[Request]) -> (u16, u16) {
    let [
        Request::Apply(Change::EditTemplate(
            _,
            TemplateEdit::At(SizeClass::Large, SizeEdit::UpdatePiece(piece)),
        )),
    ] = asked
    else {
        panic!("one edit of the large size, not {asked:?}");
    };
    (piece.x, piece.y)
}

/// Bug: at 200 columns a drag counts other cells than the canvas draws.
#[test]
fn a_drag_on_the_large_canvas_moves_by_its_cells() {
    let mut window = Window::new(vec![words("top", 10, 3), words("low", 10, 13)]);
    window.click("Large (200)");
    let top = window.node("top on the canvas").expect("the box").0;
    let low = window.node("low on the canvas").expect("the box").0;
    let cell = vec2(top.width() / 40.0, (low.top() - top.top()) / 10.0);
    assert!(cell.x * 200.0 < 860.0, "all 200 columns fit: {cell:?}");
    let from = top.min + cell * 0.5;
    let to = from + vec2(120.0 * cell.x, 20.0 * cell.y);
    window.frame(vec![Event::PointerMoved(from)]);
    window.frame(vec![button(from, true)]);
    let mut asked = window
        .frame(vec![Event::PointerMoved(from + vec2(0.0, 12.0))])
        .0;
    asked.extend(
        window
            .frame(vec![Event::PointerMoved(to), button(to, false)])
            .0,
    );
    assert_eq!(put(&asked), (130, 23));
}

/// Bug: a large size too tall for its window draws its pictures lower, and an edit counts from
/// where the piece is drawn, not where it is placed, so that it lands somewhere else.
#[test]
fn an_edit_of_a_large_size_that_is_too_tall_keeps_the_row() {
    let mut window = Window::new(vec![
        picture("first", 0),
        words("between", 0, 31),
        picture("second", 35),
    ]);
    window.click("Large (200)");
    window.click("between on the canvas");
    let key = Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let (asked, _) = window.frame(vec![key]);
    assert_eq!(put(&asked), (1, 31));
}

/// Bug: "As in this window" can be picked with no window to show, or its view can be edited.
#[test]
fn as_in_this_window_only_shows() {
    let mut window = Window::new(vec![words("top", 0, 0)]);
    let (_, off) = window.node("As in this window").expect("the toggle");
    assert!(off, "no view is known");

    window.ui.set_view(Some(GridSize::new(223, 65)));
    window.click("As in this window");
    let view = "The start screen as in this window, 223 by 65";
    assert!(window.node(view).is_some());
    assert!(window.node("top on the canvas").is_none());

    window.click("Large (200)");
    assert!(window.node("top on the canvas").is_some());
    assert!(window.node(view).is_none());
}

/// Bug: before Layout is opened, Text art and Text change the wide size, which a window of 200
/// columns does not show, and say that it will.
#[test]
fn a_page_opened_first_edits_the_size_the_window_shows() {
    for (section, button) in [
        (Section::TextArt, "Use on start screen"),
        (
            Section::Text,
            "Add Hardware to the start screen, Large size",
        ),
    ] {
        let mut window = Window::new(vec![words("top", 0, 0)]);
        window.ui.set_view(Some(GridSize::new(200, 60)));
        window.ui.open(section);
        for _ in 0..3 {
            window.frame(Vec::new());
        }
        let asked = window.press(button);
        let size = asked.into_iter().find_map(|r| match r {
            Request::Apply(Change::EditTemplate(_, TemplateEdit::At(size, _))) => Some(size),
            _ => None,
        });
        assert_eq!(size, Some(SizeClass::Large), "{button}");
    }
}

/// Bug: under "As in this window", which only shows, the piece list and its number fields still
/// edit.
#[test]
fn as_in_this_window_turns_off_the_piece_list() {
    let mut window = Window::new(vec![words("top", 0, 0)]);
    window.ui.set_view(Some(GridSize::new(223, 65)));
    assert_eq!(window.node("Remove top").map(|n| n.1), Some(false));
    window.click("As in this window");
    for label in ["Remove top", "Add a text box", "Add art", "Show"] {
        assert_eq!(window.node(label).map(|n| n.1), Some(true), "{label}");
    }
}

/// Bug: a corner of a cropped picture that is dragged outward makes it smaller: the limits of a
/// piece are held against the whole picture and not against the part that shows.
#[test]
fn a_corner_dragged_outward_never_shrinks_a_cropped_picture() {
    let mut wide = picture("view", 0);
    (wide.width, wide.height) = (180, 40);
    if let PieceKind::Art { crop, size, .. } = &mut wide.kind {
        (crop.left, crop.right) = (20, 20);
        *size = Some(ArtSize::new(220, 40));
    }
    let mut window = Window::new(vec![wide]);
    window.click("Large (200)");
    window.click("Art on the canvas");
    let canvas = window.node("Art on the canvas").expect("the picture").0;
    let cell = vec2(canvas.width() / 180.0, canvas.height() / 40.0);
    let from = window
        .node("Resize Art (bottom right)")
        .expect("the grip")
        .0
        .center();
    let to = from + vec2(6.0 * cell.x, 2.0 * cell.y);
    window.frame(vec![Event::PointerMoved(from)]);
    window.frame(vec![button(from, true)]);
    let mut asked = window
        .frame(vec![Event::PointerMoved(from + vec2(3.0, 3.0))])
        .0;
    asked.extend(
        window
            .frame(vec![Event::PointerMoved(to), button(to, false)])
            .0,
    );
    let [
        Request::Apply(Change::EditTemplate(
            _,
            TemplateEdit::At(SizeClass::Large, SizeEdit::UpdatePiece(piece)),
        )),
    ] = &asked[..]
    else {
        panic!("one edit of the large size, not {asked:?}");
    };
    assert!(piece.width > 180 && piece.width <= 200, "{}", piece.width);
    assert!(piece.height >= 40, "{}", piece.height);
}

/// Bug: on a large canvas too tall for its window, the faint whole of a picture being cropped is
/// placed by the saved crop, not by the crop it is drawn with, and does not line up with it.
#[test]
fn the_whole_of_a_cropped_picture_lines_up_when_it_is_drawn_lower() {
    let mut window = Window::new(vec![picture("first", 0), picture("second", 31)]);
    window.click("Large (200)");
    window.click("Art on the canvas");
    window.press("Crop the picture");
    window.frame(Vec::new());
    let piece = window.node("Art on the canvas").expect("the picture").0;
    let cell = vec2(piece.width() / 60.0, piece.width() / 60.0 * 2.0);
    let whole = window
        .painted
        .iter()
        .find(|r| (r.width() - 60.0 * cell.x).abs() < 1.0 && r.height() > piece.height() + 2.0);
    let whole = whole.expect("the whole picture");
    assert!(whole.top() < piece.top() - 1.0, "{whole:?} round {piece:?}");
}

/// BH-start-55. Bug: on a canvas too tall for its window, the outline of lettering is wider than
/// the lettering that is drawn in it, which got smaller in proportion.
#[test]
fn lettering_on_a_canvas_too_tall_is_outlined_as_drawn() {
    let mut lettering = picture("first", 0);
    if let PieceKind::Art { source, .. } = &mut lettering.kind {
        *source = ArtSource::Piece(ArtId::new("headline-night-shift"));
    }
    let mut window = Window::new(vec![lettering, picture("second", 31)]);
    window.click("Large (200)");
    let first = window.node("Art on the canvas").expect("the lettering").0;
    let second = window.node("Art 2 on the canvas").expect("the picture").0;
    assert!(
        first.width() < second.width() - 10.0,
        "{first:?} {second:?}"
    );
}
