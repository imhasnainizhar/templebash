//! The one colour picker of Settings (BH-set-16), driven by pointer and keys, with the real
//! store behind it.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use tb_core::builtin;
use tb_core::change::{Change, ColorSlot, ThemeEdit};
use tb_core::clock::ManualClock;
use tb_core::color::Rgb;
use tb_core::id::ThemeId;
use tb_core::input::{COMMAND, Key as Pressed, KeyEvent, Modifiers as Held};
use tb_core::settings::Settings;
use tb_core::theme::{Theme, ThemeColors};
use tb_settings::egui::accesskit::{Action, ActionRequest, TreeUpdate};
use tb_settings::egui::{
    self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2,
};
use tb_settings::{History, Request, Section, SettingsUi};
use tb_store::Store;

const START: Rgb = Rgb::hex(0x0033_cc99);

fn built_in(id: &str) -> Theme {
    let id = ThemeId::new(id);
    let theme = builtin::themes().iter().find(|t| t.id == id);
    theme.expect("a built-in theme").clone()
}

struct Window {
    context: egui::Context,
    ui: SettingsUi,
    store: Store,
    settings: Arc<Settings>,
}

impl Window {
    /// Settings on the Themes page, on a store that `first` has set up. The clock stands still,
    /// so that every change is close in time to the one before.
    fn open(first: impl FnOnce(&mut Store)) -> Self {
        let store = Store::unsaved(Arc::new(ManualClock::default()));
        Self::on(store, first)
    }

    fn on(mut store: Store, first: impl FnOnce(&mut Store)) -> Self {
        first(&mut store);
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Themes);
        let settings = store.snapshot();
        let mut window = Self {
            context,
            ui,
            store,
            settings,
        };
        window.wait();
        window
    }

    /// With a theme of the user's own in use, made from `theme`.
    fn with_own(theme: Theme) -> Self {
        Self::open(|store| {
            let added = store.apply(Change::AddTheme(theme)).expect("added");
            let id = added.new_theme.expect("its id");
            store.apply(Change::SelectTheme(id)).expect("selected");
        })
    }

    /// With the picker of the accent of a theme of the user's own open.
    fn with_picker() -> Self {
        let mut theme = built_in("midnight");
        theme.colors.accent = START;
        let mut window = Self::with_own(theme);
        window.pick_open("Accent");
        window
    }

    fn pick_open(&mut self, name: &str) {
        self.act(Action::Click, &format!("{name} colour picker"));
        self.wait();
    }

    fn colors(&self) -> ThemeColors {
        let theme = self.settings.find_theme(&self.settings.theme);
        theme.expect("the theme in use").colors
    }

    fn accent(&self) -> Rgb {
        self.colors().accent
    }

    fn carry_out(&mut self, requests: Vec<Request>) {
        for request in requests {
            match request {
                Request::Apply(change) => {
                    self.store.apply(change).expect("applied");
                }
                Request::Undo => {
                    self.store.undo().expect("undone");
                }
                _ => {}
            }
        }
        self.settings = self.store.snapshot();
    }

    /// A change that comes from elsewhere: another window, or a menu.
    fn outside(&mut self, change: Change) {
        self.carry_out(vec![Request::Apply(change)]);
        self.wait();
    }

    /// Ctrl+Z, as the program hands it to Settings.
    fn undo_key(&mut self) {
        let z = KeyEvent {
            key: Pressed::Char('z'),
            mods: COMMAND,
            text: None,
            repeat: false,
        };
        let requests = self.ui.key(&z, &self.settings).expect("taken by Settings");
        self.carry_out(requests);
        self.wait();
    }

    fn undo(&mut self) {
        self.carry_out(vec![Request::Undo]);
        self.wait();
    }

    fn wait(&mut self) {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    /// One frame of a tall window.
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
        self.carry_out(requests);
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

// Bug: Ctrl+Z takes back the choice of a theme while its picker is open, and Esc then writes
// that theme's colour into the theme that came back, which also loses the redo.
#[test]
fn esc_writes_nothing_into_another_theme() {
    let mut window = Window::open(|store| {
        let mars = Change::SelectTheme(ThemeId::new("mars"));
        store.apply(mars).expect("selected");
    });
    window.pick_open("Accent");
    window.undo_key();
    window.key(Key::Escape, Modifiers::NONE);
    assert_eq!(window.settings.theme, ThemeId::new("midnight"));
    assert!(window.settings.own_themes.is_empty());
    assert!(window.store.can_redo());
}

// Bug: Esc brings back a colour that was just undone, and loses the redo.
#[test]
fn esc_does_not_bring_back_what_was_undone() {
    let mut theme = built_in("midnight");
    theme.colors.accent = START;
    let mut window = Window::with_own(theme);
    let id = window.settings.theme.clone();
    let later = ThemeEdit::Color(ColorSlot::Accent, Rgb::hex(0x00ff_0000));
    window.outside(Change::EditTheme(id, later));
    window.pick_open("Accent");
    window.undo_key();
    assert!(window.picker_is_open());
    window.key(Key::Escape, Modifiers::NONE);
    assert_eq!(window.accent(), START);
    assert!(window.store.can_redo());
}

// Bug: a drag, a swatch or a typed value soon after a drag joins it, so that one undo goes back
// over both.
#[test]
fn each_new_pick_is_an_undo_step_of_its_own() {
    let mut window = Window::with_picker();
    let square = window.bounds("Accent: saturation and brightness");
    let strip = window.bounds("Accent: hue");
    let from = square.center();
    window.drag(&[from, from + vec2(20.0, 5.0), from + vec2(40.0, 10.0)]);
    let first = window.accent();
    window.drag(&[strip.center(), strip.center() + vec2(0.0, 20.0)]);
    let second = window.accent();
    let red = window.colors().ansi[1];
    window.act(Action::Click, &format!("Theme colour {red}"));
    window.act(Action::Focus, "Accent colour as hex");
    window.key(Key::A, Modifiers::COMMAND);
    window.frame(vec![Event::Text("f80".into())]);
    window.key(Key::Enter, Modifiers::NONE);
    window.drag(&[from, from + vec2(20.0, 5.0)]);

    for before in [Rgb::hex(0x00ff_8800), red, second, first, START] {
        window.undo();
        assert_eq!(window.accent(), before);
    }
}

// Bug: the panel colours are worked out anew from the Background that Esc, or the old colour,
// puts back, so that a theme with panels of its own is changed by a pick that was cancelled.
#[test]
fn going_back_brings_every_colour_of_the_theme_back() {
    let ocean = built_in("ocean");
    for own in [true, false] {
        for by_esc in [true, false] {
            let mut window = if own {
                Window::with_own(ocean.clone())
            } else {
                Window::open(|store| {
                    let id = Change::SelectTheme(ocean.id.clone());
                    store.apply(id).expect("selected");
                })
            };
            window.pick_open("Background");
            let square = window.bounds("Background: saturation and brightness");
            window.drag(&[square.center(), square.right_top() + vec2(-20.0, 20.0)]);
            let tried = window.colors();
            if by_esc {
                window.key(Key::Escape, Modifiers::NONE);
            } else {
                let old = ocean.colors.background;
                window.act(Action::Click, &format!("Back to the old colour {old}"));
            }
            assert_eq!(window.colors(), ocean.colors, "own {own}, Esc {by_esc}");
            // Going back is one step: one undo shows what was tried.
            window.undo();
            assert_eq!(window.colors(), tried, "own {own}, Esc {by_esc}");
        }
    }
}

// Bug: the first letters of a wrong value are a short colour, and stay, or leave the panel
// colours that were worked out from it.
#[test]
fn a_wrong_hex_value_changes_nothing() {
    let ocean = built_in("ocean");
    let mut window = Window::with_own(ocean.clone());
    window.pick_open("Background");
    window.act(Action::Focus, "Background colour as hex");
    window.key(Key::A, Modifiers::COMMAND);
    for letter in ["#", "1", "2", "3", "4", "5"] {
        window.frame(vec![Event::Text(letter.into())]);
    }
    assert_eq!(window.colors(), ocean.colors);
    window.key(Key::Enter, Modifiers::NONE);
    assert_eq!(window.colors(), ocean.colors);

    window.act(Action::Focus, "Background colour as hex");
    window.key(Key::A, Modifiers::COMMAND);
    window.frame(vec![Event::Text("f80".into())]);
    assert_eq!(window.colors().background, Rgb::hex(0x00ff_8800));
}

// Bug: wrong text stays in the field over a colour that came from elsewhere, and the next key
// in it puts the colour from before the typing back.
#[test]
fn a_change_from_outside_clears_wrong_text_in_the_field() {
    let mut window = Window::with_picker();
    window.act(Action::Focus, "Accent colour as hex");
    window.key(Key::A, Modifiers::COMMAND);
    window.frame(vec![Event::Text("#12zz".into())]);
    window.key(Key::Enter, Modifiers::NONE);

    let id = window.settings.theme.clone();
    let red = Rgb::hex(0x00ff_0000);
    let edit = ThemeEdit::Color(ColorSlot::Accent, red);
    window.outside(Change::EditTheme(id, edit));
    let tree = window.frame(Vec::new());
    let field = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Accent colour as hex"));
    assert_eq!(field.and_then(|(_, n)| n.value()), Some("#ff0000"));
}

// Bug: Esc puts every colour of the theme back, and drops one that another templebash saved in
// the meantime.
#[test]
fn esc_keeps_what_another_process_saved_meanwhile() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("picker-two-stores.json");
    let _ = fs::remove_file(&path);
    let clock = Arc::new(ManualClock::default());
    let (store, _) = Store::open(path.clone(), clock.clone());
    let mut theme = built_in("ocean");
    theme.colors.accent = START;
    let mut window = Window::on(store, |store| {
        let added = store.apply(Change::AddTheme(theme.clone())).expect("added");
        let id = added.new_theme.expect("its id");
        store.apply(Change::SelectTheme(id)).expect("selected");
    });
    let id = window.settings.theme.clone();
    let before = window.colors();
    window.pick_open("Accent");
    let square = window.bounds("Accent: saturation and brightness");
    window.drag(&[square.center(), square.left_top() + vec2(20.0, 20.0)]);
    assert_ne!(window.accent(), START);

    let (mut other, _) = Store::open(path.clone(), clock.clone());
    let text = Rgb::hex(0x00ff_ee00);
    let edit = ThemeEdit::Color(ColorSlot::Text, text);
    other
        .apply(Change::EditTheme(id, edit))
        .expect("saved by the other");
    window.key(Key::Escape, Modifiers::NONE);

    let saved = window.colors();
    assert_eq!(saved.text, text);
    assert_eq!(
        (saved.accent, saved.accent_text, saved.settings_accent),
        (START, before.accent_text, before.settings_accent)
    );
}

// Bug: a value typed in the row soon after a drag joins it, so that one undo goes back over
// both.
#[test]
fn a_value_typed_in_the_row_is_not_part_of_the_drag_before() {
    let mut window = Window::with_picker();
    let square = window.bounds("Accent: saturation and brightness");
    window.drag(&[square.center(), square.center() + vec2(30.0, 10.0)]);
    let dragged = window.accent();
    window.act(Action::Click, "Accent colour picker");
    window.act(Action::Focus, "Accent hex value");
    window.key(Key::A, Modifiers::COMMAND);
    for letter in ["#", "a", "b", "c", "d", "e", "f"] {
        window.frame(vec![Event::Text(letter.into())]);
    }
    assert_eq!(window.accent(), Rgb::hex(0x00ab_cdef));

    window.undo();
    assert_eq!(window.accent(), dragged);
}
