//! Tab through Settings and setup: every stop shows where the keyboard is.

use tb_core::color::Rgb;
use tb_core::id::ThemeId;
use tb_core::settings::Settings;
use tb_settings::egui::{
    self, Color32, Event, Id, Key, Modifiers, Pos2, RawInput, Rect, Shape, epaint::ClippedShape,
    style::ScrollAnimation, vec2,
};
use tb_settings::{
    Claude, Found, History, PluginOffer, PluginPart, PluginRow, PluginSource, PluginTool,
    PluginUpdate, Section, SettingsUi,
};

/// The width of the ring round the control that has the keyboard.
const RING: f32 = 2.0;
/// The background of Settings. The Layout canvas has the theme's.
const BACKGROUND: Rgb = Rgb {
    r: 0x16,
    g: 0x16,
    b: 0x16,
};

/// A ring is seen when it stands out from what is behind it.
fn seen_on(ink: Color32, behind: Rgb) -> bool {
    let ink = Rgb {
        r: ink.r(),
        g: ink.g(),
        b: ink.b(),
    };
    ink.contrast_ratio(behind) >= 3.0
}

struct Screen {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
    size: egui::Vec2,
    time: f64,
}

impl Screen {
    fn new(size: egui::Vec2) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        context.all_styles_mut(|s| s.scroll_animation = ScrollAnimation::none());
        Self {
            context,
            ui: SettingsUi::default(),
            settings: Settings::default(),
            size,
            time: 0.0,
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> (Vec<ClippedShape>, String) {
        // Long enough apart that nothing is still fading in.
        self.time += 1.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let history = History {
            can_undo: true,
            can_redo: true,
        };
        let mut output = self.context.run_ui(input, |root| {
            self.ui.show(root, &self.settings, history);
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let label = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .and_then(|(_, node)| node.label().or_else(|| node.value()))
            .unwrap_or("no name")
            .to_owned();
        (output.shapes, label)
    }

    fn settle(&mut self) -> (Vec<ClippedShape>, String) {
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

    /// Presses Tab until the focus comes round again. The stops, and those of them with no ring.
    fn walk(&mut self) -> (usize, Vec<String>) {
        self.settle();
        let mut seen: Vec<Id> = Vec::new();
        let mut unmarked = Vec::new();
        for _ in 0..600 {
            self.key(Key::Tab);
            let (shapes, label) = self.settle();
            let Some(id) = self.context.memory(|m| m.focused()) else {
                continue;
            };
            if seen.contains(&id) {
                return (seen.len(), unmarked);
            }
            seen.push(id);
            let rect = self.context.read_response(id).expect("the focused").rect;
            let theme = self.settings.find_theme(&self.settings.theme);
            let behind = if label.ends_with(" on the canvas") {
                theme.expect("the theme in use").colors.background
            } else {
                BACKGROUND
            };
            // A slider's ring goes round its rail and its number together.
            let ring = shapes.iter().any(|c| match &c.shape {
                Shape::Rect(r) => {
                    r.stroke.width == RING
                        && seen_on(r.stroke.color, behind)
                        && r.rect.contains_rect(rect)
                        && c.clip_rect.contains(rect.center())
                }
                _ => false,
            });
            if !ring {
                unmarked.push(format!("{label} at {rect:?}"));
            }
        }
        panic!("the focus never came round: {unmarked:?}");
    }
}

/// Something of every kind in Plugins, so that all its controls are there.
fn plugins(ui: &mut SettingsUi) {
    let tool = PluginTool::Claude;
    let row = PluginRow {
        id: "a@market".into(),
        name: "a".into(),
        version: Some("1.0".into()),
        enabled: true,
        account: false,
    };
    let offer = PluginOffer {
        id: "b@market".into(),
        name: "b".into(),
        about: None,
        marketplace: "market".into(),
    };
    let source = PluginSource {
        name: "market".into(),
        from: Some("sample/market".into()),
    };
    for update in [
        PluginUpdate::Tools(vec![tool]),
        PluginUpdate::Installed(tool, PluginPart::Listed(vec![row])),
        PluginUpdate::Offers(tool, PluginPart::Listed(vec![offer])),
        PluginUpdate::Sources(tool, PluginPart::Listed(vec![source])),
        PluginUpdate::Idle,
    ] {
        ui.plugins_update(update);
    }
}

#[test]
fn every_tab_stop_in_settings_has_a_ring() {
    let mut lost = Vec::new();
    // Wide with the list at the side, and narrow and low with the list in a row.
    for size in [vec2(1000.0, 700.0), vec2(504.0, 300.0)] {
        for section in [
            Section::Layout,
            Section::Templates,
            Section::TextArt,
            Section::Themes,
            Section::Cursor,
            Section::Window,
            Section::Shortcuts,
            Section::Plugins,
        ] {
            let mut screen = Screen::new(size);
            screen.ui.open(section);
            if section == Section::Plugins {
                screen.settle();
                plugins(&mut screen.ui);
            }
            let (stops, unmarked) = screen.walk();
            // Close, undo, redo and the eight sections are there in each.
            assert!(stops > 11, "{section:?} has only {stops} stops");
            let found = unmarked.into_iter();
            lost.extend(found.map(|at| format!("{section:?} at {size:?}: {at}")));
        }
    }
    assert!(lost.is_empty(), "stops with no ring:\n{}", lost.join("\n"));
}

#[test]
fn every_tab_stop_in_setup_has_a_ring() {
    let mut lost = Vec::new();
    for claude in [
        Claude::Offer("run the installer"),
        Claude::Page("https://example.invalid/install"),
    ] {
        let mut screen = Screen::new(vec2(1000.0, 700.0));
        screen.ui.open_setup(Found { claude, git: None });
        for step in 1..=3 {
            let (_, unmarked) = screen.walk();
            lost.extend(unmarked.into_iter().map(|at| format!("step {step}: {at}")));
            if step < 3 {
                // Round to the step's main button and press it.
                for _ in 0..40 {
                    if screen.settle().1 == "Next" {
                        break;
                    }
                    screen.key(Key::Tab);
                }
                screen.key(Key::Enter);
            }
        }
    }
    assert!(lost.is_empty(), "stops with no ring:\n{}", lost.join("\n"));
}

#[test]
fn the_ring_on_the_canvas_of_a_light_theme_is_seen() {
    for theme in ["daylight", "organic"] {
        let mut screen = Screen::new(vec2(1000.0, 700.0));
        screen.settings.theme = ThemeId::new(theme);
        screen.ui.open(Section::Layout);
        let (_, unmarked) = screen.walk();
        assert!(unmarked.is_empty(), "{theme}: {unmarked:?}");
    }
}
