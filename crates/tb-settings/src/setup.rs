//! First-run setup (BH-shell-08): theme, start screen and Claude Code. Every step can be skipped,
//! and Esc leaves setup. It looks like Settings and draws its previews the same way.

use egui::{
    Align, Layout, Order, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use tb_core::change::Change;
use tb_core::id::{TemplateId, ThemeId};
use tb_core::input::{Key, KeyEvent};
use tb_core::settings::Settings;
use tb_core::template::{DESIGN_COLUMNS, Template};
use tb_core::{builtin, theme::Theme};

use crate::kit::{self, color};
use crate::{Request, SettingsUi, layout_screen as screen, themes};

/// What setup found on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub claude: Claude,
    /// What to do about Git, when it is missing (BR-shell-05).
    pub git: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claude {
    Installed,
    /// Setup may run Anthropic's installer, with this command.
    Offer(&'static str),
    /// Setup points to Anthropic's install page at this address.
    Page(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Theme,
    Start,
    Claude,
}

/// What was picked and not yet applied.
#[derive(Debug)]
pub(crate) struct State {
    found: Found,
    step: Step,
    theme: Option<ThemeId>,
    /// `Some(None)` is no start screen.
    start: Option<Option<TemplateId>>,
    install: bool,
    /// The step is new: its main button takes the keyboard.
    fresh: bool,
}

impl State {
    fn go(&mut self, step: Step) {
        self.step = step;
        self.fresh = true;
    }

    /// Leaves the step, keeping its choice (`apply`) or not. False after the last one.
    fn leave(&mut self, settings: &Settings, apply: bool, out: &mut Vec<Request>) -> bool {
        match self.step {
            Step::Theme => {
                if apply && let Some(id) = self.theme.take().filter(|id| *id != settings.theme) {
                    out.push(Request::Apply(Change::SelectTheme(id)));
                }
                self.go(Step::Start);
            }
            Step::Start => {
                match self.start.take().filter(|_| apply) {
                    Some(None) if settings.start_screen => {
                        out.push(Request::Apply(Change::SetStartScreen(false)));
                    }
                    Some(Some(id)) => {
                        if !settings.start_screen {
                            out.push(Request::Apply(Change::SetStartScreen(true)));
                        }
                        if id != settings.template {
                            out.push(Request::Apply(Change::SelectTemplate(id)));
                        }
                    }
                    _ => {}
                }
                self.go(Step::Claude);
            }
            Step::Claude => {
                if apply && self.install && matches!(self.found.claude, Claude::Offer(_)) {
                    out.push(Request::InstallClaude);
                }
                return false;
            }
        }
        true
    }
}

impl SettingsUi {
    /// Shows setup in place of Settings.
    pub fn open_setup(&mut self, found: Found) {
        self.close();
        self.message = None;
        self.in_popup = false;
        self.setup = Some(State {
            found,
            step: Step::Theme,
            theme: None,
            start: None,
            install: false,
            fresh: true,
        });
    }

    /// Esc leaves setup; every other key is for the control that has the focus.
    pub(crate) fn setup_key(&mut self, event: &KeyEvent) -> Option<Vec<Request>> {
        (event.key == Key::Escape && event.mods.is_empty()).then(|| {
            self.close();
            Vec::new()
        })
    }

    pub(crate) fn show_setup(&mut self, ui: &mut Ui, settings: &Settings) -> Vec<Request> {
        let mut out = Vec::new();
        let ctx = ui.ctx().clone();
        kit::apply_style(&ctx);
        let warning = self.message.as_ref().filter(|(_, warning)| *warning);
        let warning = warning.map(|(text, _)| text.clone());
        let Some(state) = &mut self.setup else {
            return out;
        };
        let screen = ctx.content_rect();
        let size = vec2(
            (screen.width() - 16.0).min(660.0),
            (screen.height() - 16.0).min(560.0),
        );
        let rect = Rect::from_center_size(screen.center(), size);
        let mut stays = true;
        egui::Area::new(egui::Id::unique("setup"))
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
                let edge = Stroke::new(1.0, kit::EDGE);
                ui.painter()
                    .rect(rect, 0.0, kit::BG, edge, StrokeKind::Inside);
                ui.allocate_rect(rect, Sense::click());
                let split = |top: f32, bottom: f32| {
                    Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), bottom))
                };
                let head = split(rect.top(), rect.top() + 40.0);
                let foot = split(rect.bottom() - 44.0, rect.bottom());
                let body = split(head.bottom(), foot.top());
                for y in [head.bottom(), foot.top()] {
                    ui.painter()
                        .hline(rect.x_range(), y, Stroke::new(1.0, kit::LINE));
                }
                stays &= !header(&mut bar(ui, head), state.step);
                let mut content = ui.new_child(UiBuilder::new().max_rect(body.shrink(1.0)));
                content.set_clip_rect(body.shrink(1.0));
                egui::ScrollArea::vertical()
                    .id_salt(("setup step", state.step as u8))
                    .auto_shrink(false)
                    .show(&mut content, |ui| {
                        egui::Frame::new().inner_margin(14).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            step(ui, state, settings, &mut out);
                            if let Some(how) = state.found.git {
                                kit::warning(ui, how);
                            }
                            if let Some(text) = &warning {
                                kit::warning(ui, text);
                            }
                        });
                    });
                stays &= footer(&mut bar(ui, foot), state, settings, &mut out);
            });
        if !stays {
            self.close();
        }
        out
    }
}

fn bar(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(12.0, 8.0)))
            .layout(Layout::left_to_right(Align::Center)),
    )
}

/// The title and the way out. True when setup was skipped.
fn header(ui: &mut Ui, step: Step) -> bool {
    ui.label(egui::RichText::new("Welcome to templebash").size(14.0));
    let at = format!("Step {} of 3", step as u8 + 1);
    ui.label(egui::RichText::new(at).small().color(kit::DIM));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        kit::button(ui, "Skip setup").on_hover_text("Esc").clicked()
    })
    .inner
}

/// Back, skip and go on. False when setup is finished.
fn footer(ui: &mut Ui, state: &mut State, settings: &Settings, out: &mut Vec<Request>) -> bool {
    let back = match state.step {
        Step::Theme => None,
        Step::Start => Some(Step::Theme),
        Step::Claude => Some(Step::Start),
    };
    if let Some(back) = back
        && kit::button(ui, "Back").clicked()
    {
        state.go(back);
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let next = if state.step == Step::Claude {
            "Finish"
        } else {
            "Next"
        };
        let response = kit::button(ui, next);
        if std::mem::take(&mut state.fresh) {
            response.request_focus();
        }
        if response.clicked() {
            state.leave(settings, true, out)
        } else if kit::button(ui, "Skip this step").clicked() {
            state.leave(settings, false, out)
        } else {
            true
        }
    })
    .inner
}

fn all_themes(settings: &Settings) -> impl Iterator<Item = &Theme> {
    builtin::themes().iter().chain(&settings.own_themes)
}

fn all_templates(settings: &Settings) -> impl Iterator<Item = &Template> {
    builtin::templates().iter().chain(&settings.own_templates)
}

fn step(ui: &mut Ui, state: &mut State, settings: &Settings, out: &mut Vec<Request>) {
    match state.step {
        Step::Theme => theme_step(ui, state, settings),
        Step::Start => start_step(ui, state, settings),
        Step::Claude => claude_step(ui, state, out),
    }
}

fn theme_step(ui: &mut Ui, state: &mut State, settings: &Settings) {
    let picked = state.theme.clone().unwrap_or(settings.theme.clone());
    kit::group(ui, "Theme", |ui| {
        ui.horizontal_wrapped(|ui| {
            for theme in all_themes(settings) {
                if kit::choice(ui, theme.id == picked, &theme.name).clicked() {
                    state.theme = Some(theme.id.clone());
                }
            }
        });
    });
    // As it will be: a theme brings its own start screen.
    let mut shown = settings.clone();
    if picked != settings.theme
        && let Some(theme) = settings.find_theme(&picked)
    {
        shown.theme = picked;
        shown.template = theme.template.clone();
    }
    let template = screen::current(&shown).clone();
    kit::group(ui, "Preview", |ui| preview(ui, &shown, &template));
}

fn start_step(ui: &mut Ui, state: &mut State, settings: &Settings) {
    let current = settings.start_screen.then(|| settings.template.clone());
    let picked = state.start.clone().unwrap_or(current);
    kit::group(ui, "Start screen", |ui| {
        ui.horizontal_wrapped(|ui| {
            for template in all_templates(settings) {
                let is = picked.as_ref() == Some(&template.id);
                if kit::choice(ui, is, &template.name).clicked() {
                    state.start = Some(Some(template.id.clone()));
                }
            }
            if kit::choice(ui, picked.is_none(), "No start screen").clicked() {
                state.start = Some(None);
            }
        });
        kit::hint(ui, "New windows open with it. It scrolls away as you work.");
    });
    let template = picked.and_then(|id| settings.find_template(&id));
    kit::group(ui, "Preview", |ui| match template {
        Some(template) => preview(ui, settings, template),
        None => kit::hint(ui, "A new window shows only the prompt."),
    });
}

fn claude_step(ui: &mut Ui, state: &mut State, out: &mut Vec<Request>) {
    kit::group(ui, "Claude Code", |ui| match state.found.claude {
        Claude::Installed => {
            ui.label("Claude Code is already installed on this computer.");
        }
        Claude::Offer(command) => {
            ui.scope(|ui| {
                // The kit fills a slider's rail grey, which in a box reads as ticked.
                let widgets = &mut ui.visuals_mut().widgets;
                for each in [
                    &mut widgets.inactive,
                    &mut widgets.hovered,
                    &mut widgets.active,
                ] {
                    each.bg_fill = egui::Color32::from_gray(0x0e);
                }
                let response = ui.checkbox(&mut state.install, "Install Claude Code");
                kit::ring(ui, &response);
            });
            kit::hint(
                ui,
                "Finish then runs Anthropic's own installer in a new tab, where you can watch it. \
                 It needs the internet. The command:",
            );
            ui.label(egui::RichText::new(command).monospace());
        }
        Claude::Page(address) => {
            ui.label("To use Claude Code, install it as Anthropic's own page describes.");
            if kit::button(ui, "Open Anthropic's install page").clicked() {
                out.push(Request::OpenInstallPage);
            }
            ui.add(egui::Label::new(egui::RichText::new(address).monospace()).selectable(true));
        }
    });
}

/// The start screen in the colours of the theme of `settings`, drawn as Settings draws it.
fn preview(ui: &mut Ui, settings: &Settings, template: &Template) {
    let theme = themes::current(settings);
    let width = (ui.available_width() - 16.0) / f32::from(DESIGN_COLUMNS);
    let (_, height) = screen::font(ui.painter(), width);
    let canvas = screen::compose(template, settings, DESIGN_COLUMNS);
    let rows = canvas.rows().len().max(4) as f32;
    let size = Vec2::new(ui.available_width(), rows * height + 16.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect(
        rect,
        0.0,
        color(theme.colors.background),
        Stroke::new(1.0, kit::LINE),
        StrokeKind::Inside,
    );
    let at = rect.min + vec2(8.0, 8.0);
    screen::paint(&painter, at, &canvas, vec2(width, height), theme);
}
