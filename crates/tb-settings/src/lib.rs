//! The Settings window and the right-click menu, drawn with egui.

mod cursor;
mod kit;
mod layout;
mod layout_art;
mod layout_box;
mod layout_canvas;
mod layout_screen;
mod layout_view;
mod scrollbar;
mod setup;
mod shortcuts;
mod suggestions;
mod template_filter;
mod templates;
mod text_art;
mod text_boxes;
mod themes;
mod window;

mod art_filter;
mod color_picker;
mod commands;
pub mod context_menu;
pub use context_menu::ContextMenu;

use std::collections::HashMap;

use egui::{
    Align, Layout, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, vec2,
};
use tb_core::action::{Action, KeyChord};
use tb_core::change::Change;
use tb_core::geom::GridSize;
use tb_core::id::ThemeId;
use tb_core::input::{COMMAND, Key, KeyEvent, Modifiers};
use tb_core::settings::Settings;
use tb_core::start::{Canvas, CommandValues, Screen};
use tb_core::template::{Field, SizeClass};
use tb_core::theme::ThemeColors;

pub use egui;
pub use layout_screen::{large_canvas, sample_values};
pub use setup::{Claude, Found, Install, InstallRow, InstallState};
pub use text_art::{ArtJob, ArtOptions, ArtPaint, ArtStyle, PREVIEW_ID};
pub use window::ShellEntry;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Layout,
    Templates,
    TextArt,
    Text,
    Commands,
    Themes,
    Cursor,
    Window,
    Suggestions,
    Shortcuts,
}

type Show = fn(&mut Ui, &mut SettingsUi, &Settings, &mut Vec<Request>);

/// The sections there are, in the order of the list. A new one is a line here.
const SECTIONS: [(Section, &str, Show); 10] = [
    (Section::Layout, "Layout", layout::show),
    (Section::Templates, "Templates", templates::show),
    (Section::TextArt, "Text art", text_art::show),
    (Section::Text, "Text", text_boxes::show),
    (Section::Commands, "Commands", commands::show),
    (Section::Themes, "Themes", themes::show),
    (Section::Cursor, "Cursor", cursor::show),
    (Section::Window, "Window", window::show),
    (Section::Suggestions, "Suggestions", suggestions::show),
    (Section::Shortcuts, "Shortcuts", shortcuts::show),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct History {
    pub can_undo: bool,
    pub can_redo: bool,
}

/// What Settings wants done. It changes nothing itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Apply(Change),
    Undo,
    Redo,
    /// Ask for a theme file.
    ImportTheme,
    /// Ask where to save the theme.
    ExportTheme(ThemeId),
    /// Ask for an image to turn into text art.
    ImportImage,
    /// Open the system's file dialog for images.
    ChooseImages,
    /// Show first-run setup.
    RunSetup,
    /// Start an install that setup asked for.
    Install(Install),
    /// Open Anthropic's page on installing Claude Code.
    OpenInstallPage,
    /// Open Anthropic's page on the policies of Claude Code.
    OpenPolicies,
    /// Ask which commands are allowed, for [`SettingsUi::set_allowed_commands`].
    ReadAllowedCommands,
    /// Let a start screen run exactly this command (BR-start-40). Only the user's click on the
    /// Commands page asks for it.
    AllowCommand(String),
    TakeBackCommand(String),
}

/// How the terminal composes a start screen in a view of [`Screen::rows`] rows, with what the
/// allowed commands say and the narrowest text box.
pub type Composer = fn(&Screen<'_>, &CommandValues, u16) -> Canvas;

/// What the system and the program around Settings allow.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    /// The system has a file dialog.
    pub file_picker: bool,
    /// The window can blur what is behind it (BH-term-15).
    pub blur: bool,
    /// The system asks for less motion (BH-term-08).
    pub reduced_motion: bool,
    /// Keys the program keeps for itself, with what each one does.
    pub reserved: Vec<(KeyChord, &'static str)>,
    /// The most transparency, in percent, that the renderer draws with "keep text readable" on.
    pub transparency_limit: Option<fn(&ThemeColors) -> u8>,
    /// This is Windows and WSL is not installed (BH-shell-08).
    pub offer_wsl: bool,
    /// The other shells that were found.
    pub shells: Vec<ShellEntry>,
    /// The terminal's composer, for "As in this window" on Layout.
    pub as_in_view: Option<Composer>,
}

/// The Settings window. Owns which section is open and unfinished input.
#[derive(Debug, Default)]
pub struct SettingsUi {
    open: bool,
    /// Opened and not yet shown.
    fresh: bool,
    section: Section,
    environment: Environment,
    /// The cells of the terminal view that shows the start screen.
    view: Option<GridSize>,
    /// What its boxes say there.
    readings: Option<(HashMap<Field, String>, CommandValues)>,
    typing: kit::Typing,
    layout: layout::State,
    templates: templates::State,
    art: text_art::State,
    text_boxes: text_boxes::State,
    commands: commands::State,
    picker: color_picker::State,
    /// The shortcut that waits for its new keys.
    capture: Option<Action>,
    /// What happened last, and whether it is a warning.
    message: Option<(String, bool)>,
    /// The theme file to read or write.
    path: String,
    /// How far the window was dragged from the middle.
    moved: Vec2,
    /// A text field or a pop-up had the keyboard in the last frame.
    in_text: bool,
    in_popup: bool,
    /// First-run setup, shown in place of the window.
    setup: Option<setup::State>,
}

impl SettingsUi {
    pub fn open(&mut self, section: Section) {
        let there = SECTIONS.iter().any(|(s, ..)| *s == section);
        self.section = if there { section } else { Section::Themes };
        self.open = true;
        self.fresh = true;
        self.typing = kit::Typing::default();
        self.layout = layout::State::default();
        self.templates = templates::State::default();
        self.text_boxes = text_boxes::State::default();
        self.commands.asked = false;
        self.picker.finish();
        self.capture = None;
        self.message = None;
        self.moved = Vec2::ZERO;
        self.in_text = false;
        self.in_popup = false;
        self.setup = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.picker.finish();
        self.capture = None;
        self.setup = None;
    }

    /// First-run setup is on screen.
    pub fn in_setup(&self) -> bool {
        self.setup.is_some()
    }

    /// Settings or setup is on screen.
    pub fn is_open(&self) -> bool {
        self.open || self.setup.is_some()
    }

    pub fn set_environment(&mut self, environment: Environment) {
        self.environment = environment;
    }

    /// The cells of the terminal view that shows the start screen, as it is now. Without them
    /// Layout cannot show the start screen as in this window.
    pub fn set_view(&mut self, view: Option<GridSize>) {
        self.view = view;
    }

    /// What the boxes of the start screen say in that view. Without them, what Settings makes up
    /// stands in.
    pub fn set_readings(&mut self, readings: Option<(HashMap<Field, String>, CommandValues)>) {
        self.readings = readings;
    }

    /// The size that Layout opens on, and that a page edits before one is chosen there: the one
    /// that the terminal window shows, where that is the large or the wide one.
    pub fn opening_size(&self, settings: &Settings) -> SizeClass {
        let opening = layout::opening(self.view);
        let Some(view) = self.view.filter(|_| opening == SizeClass::Large) else {
            return opening;
        };
        let template = layout_screen::current(settings);
        let (values, commands) = self.readings.clone().unwrap_or_else(|| {
            let values = layout_screen::sample_values();
            (values, CommandValues::new())
        });
        let screen = Screen {
            template,
            columns: view.cols,
            rows: view.rows,
            cell_width: layout_screen::cell_width(settings),
            theme_art: &themes::current(settings).art,
            own_art: &settings.own_art,
            values: &values,
            time_ms: 0,
        };
        tb_core::start::size_in_view(&screen, &commands, settings.narrowest_box)
    }

    /// What "As in this window" composes, where it can be shown.
    fn as_in_view(&self) -> Option<(GridSize, Composer)> {
        self.view.zip(self.environment.as_in_view)
    }

    /// The path typed for import and export.
    pub fn theme_path(&self) -> &str {
        &self.path
    }

    /// One line at the bottom of the window.
    pub fn say(&mut self, message: impl Into<String>, warning: bool) {
        self.message = Some((message.into(), warning));
    }

    /// The keys Settings acts on itself: the new keys of a shortcut, Esc, undo and redo. `None`
    /// for every other key, which belongs to the control that has the focus.
    pub fn key(&mut self, event: &KeyEvent, settings: &Settings) -> Option<Vec<Request>> {
        if self.setup.is_some() {
            return self.setup_key(event);
        }
        if !self.open {
            return None;
        }
        if let Some(action) = self.capture {
            let request = shortcuts::capture(self, settings, action, event);
            return Some(request.into_iter().collect());
        }
        // A pop-up closes on Esc by itself.
        if event.key == Key::Escape && event.mods.is_empty() && !self.in_popup {
            self.close();
            return Some(Vec::new());
        }
        if self.in_text {
            return None;
        }
        let shift = COMMAND | Modifiers::SHIFT;
        match (event.key, event.mods) {
            (Key::Char('z'), mods) if mods == COMMAND => Some(vec![Request::Undo]),
            (Key::Char('z'), mods) if mods == shift => Some(vec![Request::Redo]),
            (Key::Char('y'), mods) if mods == COMMAND => Some(vec![Request::Redo]),
            _ => None,
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        history: History,
    ) -> Vec<Request> {
        let mut out = Vec::new();
        self.allow_motion(ui.ctx(), settings);
        scrollbar::set_theme(ui.ctx(), themes::current(settings).colors);
        if self.setup.is_some() {
            return self.show_setup(ui, settings);
        }
        if !self.open {
            return out;
        }
        let ctx = ui.ctx().clone();
        kit::apply_style(&ctx);
        // Not before they matter: to the page that lists them, or to a preview of a start screen.
        if !self.commands.asked && (self.section == Section::Commands || commands::any(settings)) {
            self.commands.asked = true;
            out.push(Request::ReadAllowedCommands);
        }
        layout_screen::preview_commands(&ctx, &self.commands.allowed);
        let screen = ctx.content_rect();
        let margin = if screen.width() < 620.0 { 8.0 } else { 20.0 };
        let size = vec2(
            (screen.width() - margin).min(860.0),
            (screen.height() - margin).min(640.0),
        );
        let room = ((screen.size() - size) / 2.0).max(Vec2::ZERO);
        self.moved = self.moved.clamp(-room, room);
        let rect = Rect::from_center_size(screen.center() + self.moved, size);
        self.picker.window = Some(rect);
        egui::Area::new(egui::Id::unique("settings"))
            .order(Order::Middle)
            .fixed_pos(rect.min)
            .constrain(false)
            .show(&ctx, |ui| {
                ui.painter().add(
                    egui::Shadow {
                        offset: [0, 10],
                        blur: 34,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(140),
                    }
                    .as_shape(rect, 0.0),
                );
                ui.painter().rect(
                    rect,
                    0.0,
                    kit::BG,
                    Stroke::new(1.0, kit::EDGE),
                    StrokeKind::Inside,
                );
                // Clicks on the window's own background stay in it. It is not a Tab stop.
                ui.allocate_rect(rect, Sense::CLICK);
                let mut inside = ui.new_child(
                    UiBuilder::new()
                        .max_rect(rect.shrink(1.0))
                        .layout(Layout::top_down(Align::Min)),
                );
                inside.set_clip_rect(rect.shrink(1.0));
                self.window(&mut inside, settings, history, &mut out);
            });
        self.picker.end_frame();
        self.in_text = ctx.text_edit_focused();
        self.in_popup = egui::Popup::is_any_open(&ctx);
        self.fresh = false;
        out
    }

    fn window(
        &mut self,
        ui: &mut Ui,
        settings: &Settings,
        history: History,
        out: &mut Vec<Request>,
    ) {
        let whole = ui.max_rect();
        let narrow = whole.width() < 620.0;
        let short = whole.height() < 320.0;
        ui.spacing_mut().item_spacing.y = 0.0;
        let title = self.title_bar(ui, history, out);
        let line = |ui: &mut Ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(whole.width(), 1.0), Sense::hover());
            ui.painter().rect_filled(rect, 0.0, kit::LINE);
        };
        line(ui);
        // A very low window keeps the room for the section, unless there is something to say.
        let footer = if short && self.message.is_none() {
            0.0
        } else {
            28.0
        };
        // Where there is no room for the list at the side, it is a row under the title. In a very
        // low window that row scrolls with the section.
        let mut top = title + 1.0;
        if narrow && !short {
            let strip = Rect::from_min_max(Pos2::new(whole.left(), top), whole.max);
            let mut row = ui.new_child(UiBuilder::new().max_rect(strip));
            self.section_row(&mut row);
            line(&mut row);
            top = row.min_rect().bottom();
        }
        let body = Rect::from_min_max(
            Pos2::new(whole.left(), top),
            Pos2::new(whole.right(), whole.bottom() - footer),
        );
        let (nav, main) = if narrow {
            (None, body)
        } else {
            let split = body.left() + 148.0;
            let nav = Rect::from_min_max(body.min, Pos2::new(split, body.bottom()));
            let main = Rect::from_min_max(Pos2::new(split + 1.0, body.top()), body.max);
            (Some(nav), main)
        };
        if let Some(nav) = nav {
            let mut ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(nav.shrink(8.0))
                    .layout(Layout::top_down_justified(Align::Min)),
            );
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.spacing_mut().button_padding.y = 7.0;
            self.sections(&mut ui);
            let x = nav.right() + 0.5;
            ui.painter()
                .with_clip_rect(body)
                .vline(x, body.y_range(), Stroke::new(1.0, kit::LINE));
        }

        let mut content = ui.new_child(UiBuilder::new().max_rect(main));
        content.set_clip_rect(main.intersect(ui.clip_rect()));
        let area = egui::ScrollArea::vertical()
            .id_salt(("settings section", self.section as u8))
            .auto_shrink(false);
        scrollbar::show(&mut content, area, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if narrow && short {
                self.section_row(ui);
            }
            let side = if narrow { 8 } else { 16 };
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: side,
                    right: side + 6,
                    top: 8,
                    bottom: 24,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let section = SECTIONS.iter().find(|(s, ..)| *s == self.section);
                    if let Some((_, _, show)) = section {
                        show(ui, self, settings, out);
                    }
                });
        });

        if footer > 0.0 {
            let foot = Rect::from_min_max(Pos2::new(whole.left(), body.bottom()), whole.max);
            ui.painter()
                .hline(foot.x_range(), foot.top(), Stroke::new(1.0, kit::LINE));
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(foot.shrink2(vec2(12.0, 2.0)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let (text, warning) = self.message.clone().unwrap_or_else(|| {
                let usual = "Changes apply at once and are saved. Esc closes.";
                (usual.into(), false)
            });
            let ink = if warning { kit::WARN } else { kit::DIM };
            let text = egui::RichText::new(text).size(12.0).color(ink);
            child.add(egui::Label::new(text).truncate());
        }
    }

    /// The title, undo, redo and close. Dragging it moves the window. Returns its lower edge.
    fn title_bar(&mut self, ui: &mut Ui, history: History, out: &mut Vec<Request>) -> f32 {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        let drag = ui.interact(rect, egui::Id::unique("settings title"), Sense::DRAG);
        self.moved += drag.drag_delta();
        ui.painter().text(
            rect.left_center() + vec2(12.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Settings",
            egui::FontId::proportional(14.0),
            kit::TEXT,
        );
        let mut bar = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(6.0, 4.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        bar.spacing_mut().item_spacing.x = 6.0;
        kit::push_right(&mut bar, &["Undo", "Redo", "×"]);
        let z = |mods| {
            let key = Key::Char('z');
            shortcuts::chord_name(KeyChord { key, mods })
        };
        let undo = kit::button_if(&mut bar, history.can_undo, "Undo");
        if undo.on_hover_text(z(COMMAND)).clicked() {
            out.push(Request::Undo);
        }
        let redo = kit::button_if(&mut bar, history.can_redo, "Redo");
        if redo.on_hover_text(z(COMMAND | Modifiers::SHIFT)).clicked() {
            out.push(Request::Redo);
        }
        let close = kit::button(&mut bar, "×");
        close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close settings"));
        if close.on_hover_text("Close (Esc)").clicked() {
            self.close();
        }
        rect.bottom()
    }

    /// The sections in one row, which scrolls sideways where they do not all fit.
    fn section_row(&mut self, ui: &mut Ui) {
        ui.scope(|ui| {
            // The wheel scrolls the row too.
            ui.style_mut().always_scroll_the_only_direction = true;
            kit::sideways(ui, "settings sections", |ui| {
                // Inside the scroll area, so that the ring is not cut off.
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| ui.horizontal(|ui| self.sections(ui)));
            });
        });
    }

    /// The list of sections. The open one has the keyboard when Settings opens.
    fn sections(&mut self, ui: &mut Ui) {
        for (section, name, _) in SECTIONS {
            let current = section == self.section;
            let mut button = egui::Button::new(name)
                .selected(current)
                .frame_when_inactive(current);
            if current {
                button = button.stroke(Stroke::new(1.0, egui::Color32::from_gray(0x66)));
            }
            let response = ui.add(button);
            kit::ring(ui, &response);
            if current && self.fresh {
                response.request_focus();
            }
            if response.clicked() && !current {
                self.section = section;
                self.picker.finish();
                self.commands.asked = false;
                self.capture = None;
                self.message = None;
            }
        }
    }

    /// Lets the drawings of moving art move, or not.
    fn allow_motion(&self, ctx: &egui::Context, settings: &Settings) {
        let still = self.environment.reduced_motion && settings.cursor.respect_reduced_motion;
        layout_screen::allow_motion(ctx, settings.start_motion && !still);
    }

    /// Two columns of boxes, or one where they would be too narrow.
    fn pair(
        &mut self,
        ui: &mut Ui,
        out: &mut Vec<Request>,
        left: impl FnOnce(&mut Ui, &mut Self, &mut Vec<Request>),
        right: impl FnOnce(&mut Ui, &mut Self, &mut Vec<Request>),
    ) {
        if ui.available_width() >= 540.0 {
            ui.columns(2, |columns| {
                left(&mut columns[0], self, out);
                right(&mut columns[1], self, out);
            });
        } else {
            left(ui, self, out);
            right(ui, self, out);
        }
    }
}
