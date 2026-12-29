//! What is seen in a row is in one row, and Tab goes along it from left to right.

use tb_core::settings::Settings;
use tb_settings::egui::{self, Event, Key, Modifiers, Pos2, RawInput, Rect, accesskit::Role, vec2};
use tb_settings::{Claude, Found, History, Section, SettingsUi};

struct Screen {
    context: egui::Context,
    ui: SettingsUi,
    size: egui::Vec2,
    time: f64,
}

/// A button on screen: its name and where it is.
type Button = (String, f32, f32);

impl Screen {
    fn new(size: egui::Vec2) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        Self {
            context,
            ui: SettingsUi::default(),
            size,
            time: 0.0,
        }
    }

    /// The buttons on screen, and the name of the one with the keyboard.
    fn frame(&mut self, events: Vec<Event>) -> (Vec<Button>, String) {
        self.time += 1.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let settings = Settings::default();
        let history = History {
            can_undo: true,
            can_redo: true,
        };
        let mut output = self.context.run_ui(input, |root| {
            self.ui.show(root, &settings, history);
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let mut focused = String::new();
        let mut buttons = Vec::new();
        for (id, node) in &tree.nodes {
            let Some(label) = node.label() else {
                continue;
            };
            if *id == tree.focus {
                label.clone_into(&mut focused);
            }
            if let Some(b) = node.bounds().filter(|_| node.role() == Role::Button) {
                buttons.push((label.to_owned(), b.x0 as f32, b.y0 as f32));
            }
        }
        (buttons, focused)
    }

    fn settle(&mut self) -> (Vec<Button>, String) {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
        self.frame(Vec::new())
    }

    fn key(&mut self, key: Key) {
        let press = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![press(true), press(false)]);
    }

    /// The stops in the order Tab reaches them, once round.
    fn tab_order(&mut self) -> Vec<String> {
        let mut order = Vec::new();
        for _ in 0..200 {
            self.key(Key::Tab);
            let (_, focused) = self.settle();
            if order.first() == Some(&focused) {
                break;
            }
            order.push(focused);
        }
        order
    }
}

/// Where `names` come in the order of `stops`, counted from the first of them.
fn places(stops: &[String], names: &[&str]) -> Vec<usize> {
    let at = |name: &&str| {
        let found = stops.iter().position(|s| s == name);
        found.unwrap_or_else(|| panic!("no stop {name} in {stops:?}"))
    };
    let first = at(&names[0]);
    names
        .iter()
        .map(|name| (at(name) + stops.len() - first) % stops.len())
        .collect()
}

#[test]
fn a_narrow_window_keeps_the_sections_in_one_row() {
    const SECTIONS: [&str; 8] = [
        "Layout",
        "Templates",
        "Text art",
        "Themes",
        "Cursor",
        "Window",
        "Shortcuts",
        "Plugins",
    ];
    // Narrow, and narrow and low.
    for height in [500.0, 300.0] {
        let mut screen = Screen::new(vec2(504.0, height));
        screen.ui.open(Section::Layout);
        let (buttons, _) = screen.settle();
        let rows: Vec<(&str, f32)> = SECTIONS
            .iter()
            .map(|name| {
                let found = buttons.iter().find(|b| b.0 == *name);
                (*name, found.expect("a section").2)
            })
            .collect();
        assert!(rows.iter().all(|r| r.1 == rows[0].1), "{height}: {rows:?}");
    }
}

#[test]
fn tab_goes_along_the_setup_footer_from_left_to_right() {
    let mut screen = Screen::new(vec2(1000.0, 700.0));
    screen.ui.open_setup(Found {
        claude: Claude::Installed,
        git: None,
    });
    screen.settle();
    // The first step's Next has the keyboard; the second step has all three.
    screen.key(Key::Enter);
    let stops = screen.tab_order();
    assert_eq!(
        places(&stops, &["Back", "Skip this step", "Next"]),
        [0, 1, 2]
    );
}

#[test]
fn tab_goes_along_the_title_bar_from_left_to_right() {
    let mut screen = Screen::new(vec2(1000.0, 700.0));
    screen.ui.open(Section::Cursor);
    screen.settle();
    let stops = screen.tab_order();
    assert_eq!(
        places(&stops, &["Undo", "Redo", "Close settings"]),
        [0, 1, 2]
    );
}
