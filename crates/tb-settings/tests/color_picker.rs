//! The one colour picker of Settings (BH-set-16), driven by pointer and keys.

use tb_core::builtin;
use tb_core::change::{Change, ThemeEdit};
use tb_core::color::Rgb;
use tb_core::id::ThemeId;
use tb_core::input::{Key as Pressed, KeyEvent, Modifiers as Held};
use tb_core::settings::Settings;
use tb_settings::egui::accesskit::{Action, ActionRequest, TreeUpdate};
use tb_settings::egui::{
    self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2,
};
use tb_settings::{History, Request, Section, SettingsUi};

const START: Rgb = Rgb::hex(0x0033_cc99);

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    /// Each colour that was asked for.
    asked: Vec<ThemeEdit>,
}

impl Window {
    /// Settings with the picker of the accent of a theme of the user's own open.
    fn with_picker() -> Self {
        let mut theme = builtin::default_theme().clone();
        theme.id = ThemeId::new("mine");
        theme.colors.accent = START;
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Themes);
        let mut window = Self {
            context,
            ui,
            settings: Settings {
                theme: theme.id.clone(),
                own_themes: vec![theme],
                ..Settings::default()
            },
            asked: Vec::new(),
        };
        for _ in 0..3 {
            window.frame(Vec::new());
        }
        window.act(Action::Click, "Accent colour picker");
        for _ in 0..3 {
            window.frame(Vec::new());
        }
        window
    }

    fn accent(&self) -> Rgb {
        self.settings.own_themes[0].colors.accent
    }

    /// One frame of a tall window. What is asked of the accent is applied.
    fn frame(&mut self, events: Vec<Event>) -> TreeUpdate {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 3000.0))),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &self.settings, History::default()));
        });
        output.textures_delta.clear();
        for request in requests {
            if let Request::Apply(Change::EditTheme(_, edit)) = request {
                if let ThemeEdit::Color(_, rgb) | ThemeEdit::DragColor(_, rgb) = edit {
                    self.settings.own_themes[0].colors.accent = rgb;
                }
                self.asked.push(edit);
            }
        }
        output.platform_output.accesskit_update.expect("a tree")
    }

    fn act(&mut self, action: Action, label: &str) {
        let tree = self.frame(Vec::new());
        let node = tree.nodes.iter().find(|(_, n)| n.label() == Some(label));
        let (id, _) = node.unwrap_or_else(|| panic!("no {label}"));
        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: tree.tree_id,
            target_node: *id,
            data: None,
        })]);
        self.frame(Vec::new());
    }

    fn bounds(&mut self, label: &str) -> Rect {
        let tree = self.frame(Vec::new());
        let node = tree.nodes.iter().find(|(_, n)| n.label() == Some(label));
        let b = node.and_then(|(_, n)| n.bounds()).expect(label);
        Rect::from_min_max(
            pos2(b.x0 as f32, b.y0 as f32),
            pos2(b.x1 as f32, b.y1 as f32),
        )
    }

    /// Presses at the first point, moves through the others and lets go at the last.
    fn drag(&mut self, points: &[Pos2]) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let first = points[0];
        self.frame(vec![Event::PointerMoved(first)]);
        self.frame(vec![button(first, true)]);
        for &at in &points[1..] {
            self.frame(vec![Event::PointerMoved(at)]);
        }
        let last = points[points.len() - 1];
        self.frame(vec![button(last, false)]);
        self.frame(Vec::new());
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        self.frame(Vec::new());
    }

    fn picker_is_open(&mut self) -> bool {
        let tree = self.frame(Vec::new());
        let label = "Accent: saturation and brightness";
        tree.nodes.iter().any(|(_, n)| n.label() == Some(label))
    }
}

// Bug: the hue is worked out from the colour again, so it turns to red once the drag passes
// through gray or black.
#[test]
fn the_hue_stays_through_gray_and_black() {
    let mut window = Window::with_picker();
    let square = window.bounds("Accent: saturation and brightness");
    // Past a corner or an edge, the drag holds the value at its end.
    let full = square.right_top() + vec2(4.0, -4.0);
    window.drag(&[square.center(), full]);
    let strong = window.accent();
    assert_eq!(strong, Rgb::hex(0x0000_ffaa), "the full colour of the hue");

    let gray = square.left_center();
    let black = square.left_bottom() + vec2(0.0, 40.0);
    window.drag(&[square.center(), gray, black]);
    assert_eq!(window.accent(), Rgb::hex(0));
    window.drag(&[square.center(), full]);
    assert_eq!(window.accent(), strong);
}

// Bug: Esc closes Settings with the picker, or leaves the colour that was tried.
#[test]
fn esc_goes_back_to_the_old_colour_and_closes_only_the_picker() {
    let mut window = Window::with_picker();
    let square = window.bounds("Accent: saturation and brightness");
    window.drag(&[square.center(), square.left_top() + vec2(5.0, 5.0)]);
    assert_ne!(window.accent(), START);

    let escape = KeyEvent {
        key: Pressed::Escape,
        mods: Held::empty(),
        text: None,
        repeat: false,
    };
    assert_eq!(window.ui.key(&escape, &window.settings), None);
    window.key(Key::Escape, Modifiers::NONE);
    assert_eq!(window.accent(), START);
    assert!(window.ui.is_open());
    assert!(!window.picker_is_open());
}

// Bug: each move of a drag is a change of its own kind, so that a long drag is several undo
// steps; or a new drag joins the one before it.
#[test]
fn only_the_moves_after_the_first_of_a_drag_join_it() {
    let mut window = Window::with_picker();
    let square = window.bounds("Accent: saturation and brightness");
    for _ in 0..2 {
        window.asked.clear();
        let from = square.center();
        window.drag(&[from, from + vec2(20.0, 5.0), from + vec2(40.0, 10.0)]);
        let joins: Vec<bool> = window
            .asked
            .iter()
            .map(|e| matches!(e, ThemeEdit::DragColor(..)))
            .collect();
        assert!(joins.len() > 1, "{joins:?}");
        assert!(!joins[0] && joins[1..].iter().all(|&j| j), "{joins:?}");
    }
}

// Bug: the first letters of a wrong value are a short colour, and stay.
#[test]
fn a_wrong_hex_value_changes_nothing() {
    let mut window = Window::with_picker();
    window.act(Action::Focus, "Accent colour as hex");
    window.key(Key::A, Modifiers::COMMAND);
    for letter in ["#", "1", "2", "3", "4", "5"] {
        window.frame(vec![Event::Text(letter.into())]);
    }
    assert_eq!(window.accent(), START);
    window.key(Key::Enter, Modifiers::NONE);
    assert_eq!(window.accent(), START);

    window.act(Action::Focus, "Accent colour as hex");
    window.key(Key::A, Modifiers::COMMAND);
    window.frame(vec![Event::Text("f80".into())]);
    assert_eq!(window.accent(), Rgb::hex(0x00ff_8800));
}
