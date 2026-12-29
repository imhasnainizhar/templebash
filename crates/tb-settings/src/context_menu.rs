//! The right-click menu (BH-term-11): a small dark graphical menu at the pointer, in every theme.

use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontData, FontDefinitions, FontId, Frame, Id,
    Margin, Order, Pos2, Rect, ScrollArea, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use tb_core::action::{Action, KeyChord, Shortcut};
use tb_core::builtin;
use tb_core::id::ThemeId;
use tb_core::input::{Key, KeyEvent};
use tb_core::theme::Theme;

use crate::shortcuts;

const BG: Color32 = Color32::from_rgb(0x17, 0x17, 0x17);
const TEXT: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe4);
const KEYS: Color32 = Color32::from_rgb(0xa0, 0xa0, 0xa0);
const OFF: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);
const EDGE: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
const LINE: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const HOVER: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x2b);
const WIDTH: f32 = 236.0;
const THEMES_WIDTH: f32 = 150.0;
const ROW: f32 = 26.0;
/// A line between two groups, with its space.
const RULE: f32 = 7.0;
/// The border and the space inside it.
const EDGES: f32 = 8.0;
/// The menu keeps this far from the window's edges.
const MARGIN: f32 = 4.0;
const FONT: &[u8] = include_bytes!("../../tb-render/assets/JetBrainsMono-Regular.ttf");

/// Gives a context the font the menu is drawn in. Call it once, before the first frame.
pub fn prepare(context: &Context) {
    let mut fonts = FontDefinitions::empty();
    let data = FontData::from_static(FONT);
    fonts.font_data.insert("mono".into(), data.into());
    for family in fonts.families.values_mut() {
        family.push("mono".into());
    }
    context.set_fonts(fonts);
}

/// The chord bound to `action`, as it is written on the keys; empty when there is none.
pub fn chord_label(shortcuts: &[Shortcut], action: Action) -> String {
    let Some(shortcut) = shortcuts.iter().find(|s| s.action == action) else {
        return String::new();
    };
    shortcuts::chord_name(shortcut.chord)
}

/// What the program around the menu can do now.
#[derive(Debug, Clone, Default)]
pub struct Offer {
    pub split_right: bool,
    pub split_down: bool,
    /// The `/` menu can open: the shell shows an empty prompt.
    pub commands: bool,
    pub plugins: bool,
    /// The theme in use.
    pub theme: Option<ThemeId>,
    pub shortcuts: Vec<Shortcut>,
    /// The menu is a tab's: its own lines come first.
    pub tab: bool,
}

/// What was chosen for the tab the menu is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabChoice {
    Rename,
    Close,
}

struct Item {
    label: &'static str,
    keys: String,
    /// `OpenThemes` opens the list of themes.
    action: Action,
    enabled: bool,
    tab: Option<TabChoice>,
}

/// The menu. It changes nothing itself: it says what was chosen.
#[derive(Debug, Default)]
pub struct ContextMenu {
    at: Option<Pos2>,
    has_selection: bool,
    offer: Offer,
    /// The line the keyboard or the pointer is on.
    selected: Option<usize>,
    /// The list of themes, and its line.
    themes: Option<usize>,
    /// The user's themes, listed after the built-in ones.
    own_themes: Vec<(ThemeId, String)>,
    chosen_theme: Option<ThemeId>,
    chosen_tab: Option<TabChoice>,
    /// Where the menu and the list of themes were last drawn.
    drawn: [Option<Rect>; 2],
}

impl ContextMenu {
    /// Opens at `at`; call [`ContextMenu::offer`] to say what else it may list.
    pub fn open_at(&mut self, at: Pos2, has_selection: bool) {
        *self = Self {
            at: Some(at),
            has_selection,
            offer: std::mem::take(&mut self.offer),
            own_themes: std::mem::take(&mut self.own_themes),
            ..Self::default()
        };
    }

    pub fn offer(&mut self, offer: Offer) {
        self.offer = offer;
        self.selected = self.items().into_iter().flatten().position(|i| i.enabled);
    }

    /// The themes the user made or imported, for the list under "Theme".
    pub fn set_own_themes(&mut self, themes: &[Theme]) {
        let named = |t: &Theme| (t.id.clone(), t.name.clone());
        self.own_themes = themes.iter().map(named).collect();
    }

    /// The list under "Theme", top to bottom.
    fn theme_list(&self) -> impl Iterator<Item = (&ThemeId, &str)> {
        let built_in = builtin::themes().iter().map(|t| (&t.id, t.name.as_str()));
        built_in.chain(self.own_themes.iter().map(|(id, name)| (id, name.as_str())))
    }

    pub fn close(&mut self) {
        self.at = None;
        self.themes = None;
        self.drawn = [None; 2];
    }

    pub fn is_open(&self) -> bool {
        self.at.is_some()
    }

    /// True when `point` is on the menu. A click anywhere else closes it.
    pub fn contains(&self, point: Pos2) -> bool {
        self.drawn.iter().flatten().any(|r| r.contains(point))
    }

    /// The theme behind the last [`Action::OpenThemes`], once.
    pub fn take_theme(&mut self) -> Option<ThemeId> {
        self.chosen_theme.take()
    }

    /// The line for the tab behind the last choice, once. When there is one, the action that came
    /// with it says only that something was chosen.
    pub fn take_tab_choice(&mut self) -> Option<TabChoice> {
        self.chosen_tab.take()
    }

    /// The groups of the menu, top to bottom.
    fn items(&self) -> Vec<Vec<Item>> {
        let item = |label, action, enabled| Item {
            label,
            keys: chord_label(&self.offer.shortcuts, action),
            action,
            enabled,
            tab: None,
        };
        let of_tab = |label, choice| Item {
            label,
            keys: String::new(),
            action: Action::CloseView,
            enabled: true,
            tab: Some(choice),
        };
        let offer = &self.offer;
        let mut last = vec![
            Item {
                keys: "/".into(),
                ..item("Commands", Action::OpenCommands, offer.commands)
            },
            item("Theme", Action::OpenThemes, true),
        ];
        if offer.plugins {
            last.push(item("Plugins", Action::OpenPlugins, true));
        }
        last.push(item("Settings", Action::OpenSettings, true));
        let mut groups = vec![
            vec![
                item("Copy", Action::Copy, self.has_selection),
                item("Paste", Action::Paste, true),
            ],
            vec![
                item("New window", Action::NewWindow, true),
                item("New tab", Action::NewTab, true),
                item("Split right", Action::SplitRight, offer.split_right),
                item("Split down", Action::SplitDown, offer.split_down),
                item("Close", Action::CloseView, true),
            ],
            last,
        ];
        if offer.tab {
            let tab = vec![
                of_tab("Rename tab", TabChoice::Rename),
                of_tab("Close tab", TabChoice::Close),
            ];
            groups.insert(0, tab);
        }
        groups
    }

    /// Takes the line `index`: a choice, or the list of themes.
    fn choose(&mut self, index: usize) -> Option<Action> {
        let item = self.items().into_iter().flatten().nth(index)?;
        if !item.enabled {
            return None;
        }
        if item.action == Action::OpenThemes {
            let current = self
                .theme_list()
                .position(|(id, _)| Some(id) == self.offer.theme.as_ref());
            self.themes = Some(current.unwrap_or(0));
            return None;
        }
        self.chosen_tab = item.tab;
        self.close();
        Some(item.action)
    }

    fn choose_theme(&mut self, index: usize) -> Option<Action> {
        let (id, _) = self.theme_list().nth(index)?;
        self.chosen_theme = Some(id.clone());
        self.close();
        Some(Action::OpenThemes)
    }

    /// A key press while the menu is open: arrows, Home, End, Enter, Space, Esc and Tab.
    pub fn key(&mut self, event: &KeyEvent) -> Option<Action> {
        let chord = KeyChord {
            key: event.key,
            mods: event.mods,
        };
        let toggles = self
            .offer
            .shortcuts
            .iter()
            .any(|s| s.action == Action::OpenContextMenu && s.chord == chord);
        if toggles || event.key == Key::Tab {
            if !event.repeat {
                self.close();
            }
            return None;
        }
        let enabled: Vec<bool> = match self.themes {
            Some(_) => vec![true; self.theme_list().count()],
            None => self.items().iter().flatten().map(|i| i.enabled).collect(),
        };
        let at = self.themes.or(self.selected).unwrap_or(0);
        // The next line that can be picked, going `by` lines at a time.
        let step = |from: usize, by: usize| {
            (1..=enabled.len())
                .map(|n| (from + n * by) % enabled.len())
                .find(|&i| enabled[i])
        };
        let len = enabled.len();
        let to = match event.key {
            Key::Down => step(at, 1),
            Key::Up => step(at, len - 1),
            Key::Home => step(len - 1, 1),
            Key::End => step(0, len - 1),
            Key::Escape if self.themes.is_some() => {
                self.themes = None;
                return None;
            }
            Key::Escape => {
                self.close();
                return None;
            }
            Key::Left => {
                self.themes = None;
                return None;
            }
            Key::Right if self.themes.is_none() => {
                let theme = self.items().into_iter().flatten().nth(at);
                return match theme {
                    Some(i) if i.action == Action::OpenThemes => self.choose(at),
                    _ => None,
                };
            }
            Key::Enter | Key::Char(' ') if !event.repeat => {
                return match self.themes {
                    Some(theme) => self.choose_theme(theme),
                    None => self.choose(at),
                };
            }
            _ => return None,
        };
        match (&mut self.themes, to) {
            (Some(theme), Some(to)) => *theme = to,
            (None, Some(to)) => self.selected = Some(to),
            _ => {}
        }
        None
    }

    /// Draws the menu inside the window. Returns what was chosen with the pointer, once.
    pub fn show(&mut self, ui: &mut Ui) -> Option<Action> {
        let at = self.at?;
        let context = ui.ctx().clone();
        let room = context.content_rect().shrink(MARGIN);
        let groups = self.items();
        let count: usize = groups.iter().map(Vec::len).sum();
        let rules = groups.len().saturating_sub(1);
        let height = count as f32 * ROW + rules as f32 * RULE + EDGES;
        let size = vec2(WIDTH, height).min(room.size());
        let origin = at.min(room.max - size).max(room.min);

        let (mut clicked, mut theme_row) = (None, 0.0);
        let selected = self.selected.filter(|_| self.themes.is_none());
        let themes_open = self.themes.is_some();
        let mut hovered = None;
        self.drawn[0] = Some(panel(&context, "menu", origin, size, |ui| {
            let mut index = 0;
            for (group, items) in groups.iter().enumerate() {
                if group > 0 {
                    rule(ui);
                }
                for item in items {
                    let is_theme = item.action == Action::OpenThemes;
                    let marked = selected == Some(index) || (is_theme && themes_open);
                    let keys = if is_theme { "›" } else { &item.keys };
                    let row = row(ui, "", item.label, keys, item.enabled, marked);
                    if is_theme {
                        theme_row = row.rect.top();
                    }
                    if item.enabled && row.hovered() && pointer_moved(ui) {
                        hovered = Some((index, is_theme));
                    }
                    if row.clicked() {
                        clicked = Some(index);
                    }
                    index += 1;
                }
            }
        }));
        if let Some((index, is_theme)) = hovered {
            self.selected = Some(index);
            if is_theme {
                let _ = self.choose(index);
            } else {
                self.themes = None;
            }
        }
        if let Some(index) = clicked
            && let Some(action) = self.choose(index)
        {
            return Some(action);
        }
        self.show_themes(&context, room, theme_row)
    }

    fn show_themes(&mut self, context: &Context, room: Rect, row_top: f32) -> Option<Action> {
        let selected = self.themes?;
        let menu = self.drawn[0]?;
        let count = self.theme_list().count();
        let height = count as f32 * ROW + EDGES;
        let size = vec2(THEMES_WIDTH, height).min(room.size());
        // To the right of the menu, or to its left when there is no room.
        let right = menu.right() + 2.0;
        let x = if right + size.x <= room.right() {
            right
        } else {
            (menu.left() - 2.0 - size.x).max(room.left())
        };
        let y = (row_top - 4.0).min(room.bottom() - size.y).max(room.top());
        let (mut clicked, mut hovered) = (None, None);
        self.drawn[1] = Some(panel(context, "themes", pos2(x, y), size, |ui| {
            for (index, (id, name)) in self.theme_list().enumerate() {
                let current = Some(id) == self.offer.theme.as_ref();
                let mark = if current { "✓" } else { " " };
                let row = row(ui, mark, name, "", true, selected == index);
                if row.hovered() && pointer_moved(ui) {
                    hovered = Some(index);
                }
                if row.clicked() {
                    clicked = Some(index);
                }
            }
        }));
        if let Some(index) = hovered {
            self.themes = Some(index);
        }
        clicked.and_then(|index| self.choose_theme(index))
    }
}

/// A resting pointer must not take the line back from the keyboard.
fn pointer_moved(ui: &Ui) -> bool {
    ui.input(|i| i.pointer.delta() != Vec2::ZERO)
}

fn panel(
    context: &Context,
    name: &str,
    origin: Pos2,
    size: Vec2,
    rows: impl FnOnce(&mut Ui),
) -> Rect {
    let frame = Frame::new()
        .fill(BG)
        .stroke(Stroke::new(1.0, EDGE))
        .inner_margin(Margin::same(3))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(115),
        });
    let shown = Area::new(Id::unique(name))
        .order(Order::Foreground)
        .fixed_pos(origin)
        .show(context, |ui| {
            frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let inner = size - Vec2::splat(EDGES);
                ui.set_width(inner.x);
                // A small window scrolls the menu.
                ScrollArea::vertical()
                    .max_height(inner.y)
                    .min_scrolled_height(inner.y)
                    .show(ui, |ui| {
                        ui.set_width(inner.x);
                        rows(ui);
                    });
            });
        });
    shown.response.rect
}

fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), RULE), Sense::hover());
    ui.painter().hline(
        rect.left() + 2.0..=rect.right() - 2.0,
        rect.center().y,
        Stroke::new(1.0, LINE),
    );
}

fn row(
    ui: &mut Ui,
    mark: &str,
    label: &str,
    keys: &str,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    let size = vec2(ui.available_width(), ROW);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let painter = ui.painter();
    if selected && enabled {
        painter.rect_filled(rect, CornerRadius::ZERO, HOVER);
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, TEXT),
            StrokeKind::Inside,
        );
        ui.scroll_to_rect(rect, None);
    }
    let color = if enabled { TEXT } else { OFF };
    let mut x = rect.left() + 9.0;
    let font = FontId::monospace(12.5);
    if !mark.is_empty() {
        painter.text(
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            mark,
            font.clone(),
            color,
        );
        x += 16.0;
    }
    painter.text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
    painter.text(
        pos2(rect.right() - 9.0, rect.center().y),
        Align2::RIGHT_CENTER,
        keys,
        FontId::monospace(11.0),
        if enabled { KEYS } else { OFF },
    );
    response
}
