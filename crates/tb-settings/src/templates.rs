//! Templates: a grid of small drawings to pick, copy, rename and delete (BR-set-05).

use egui::{Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use tb_core::builtin;
use tb_core::change::{Change, TemplateEdit};
use tb_core::id::TemplateId;
use tb_core::settings::Settings;
use tb_core::template::{DESIGN_COLUMNS, Template};

use crate::kit::{self, color};
use crate::{Request, Section, SettingsUi, layout_screen as screen, themes};

/// What the section keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    renaming: Option<TemplateId>,
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    kit::group(ui, "Start screen templates", |ui| {
        let all: Vec<&Template> = builtin::templates()
            .iter()
            .chain(&settings.own_templates)
            .collect();
        let columns = if ui.available_width() >= 500.0 { 2 } else { 1 };
        for row in all.chunks(columns) {
            ui.columns(columns, |cells| {
                for (cell, template) in cells.iter_mut().zip(row) {
                    card(cell, page, settings, template, out);
                }
            });
        }
        kit::hint(
            ui,
            "Built-in templates never change or go away: editing one makes a copy that is yours.",
        );
    });
}

fn card(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    template: &Template,
    out: &mut Vec<Request>,
) {
    let used = template.id == screen::current(settings).id;
    let own = !screen::is_builtin(template);
    let renaming = own && page.templates.renaming.as_ref() == Some(&template.id);
    let edge = if used {
        egui::Color32::from_gray(0xd0)
    } else {
        kit::LINE
    };
    egui::Frame::new()
        .stroke(Stroke::new(1.0, edge))
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
            ui.spacing_mut().button_padding.x = 7.0;
            ui.horizontal(|ui| {
                if renaming {
                    let field = format!("Name of {}", template.id.as_str());
                    if let Some(name) = page.typing.field(ui, &field, &template.name, 150.0)
                        && !name.trim().is_empty()
                    {
                        let edit = TemplateEdit::Name(name);
                        let change = Change::EditTemplate(template.id.clone(), edit);
                        out.push(Request::Apply(change));
                    }
                } else {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&template.name).strong()).truncate(),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let whose = match (used, own) {
                        (true, true) => "in use · yours",
                        (true, false) => "in use · built in",
                        (false, true) => "yours",
                        (false, false) => "built in",
                    };
                    ui.label(egui::RichText::new(whose).small().color(kit::DIM));
                });
            });
            thumbnail(ui, settings, template);
            ui.horizontal_wrapped(|ui| {
                let button = |ui: &mut Ui, on: bool, text: &str| {
                    let response = kit::button_if(ui, on, text);
                    let label = format!("{text} {}", template.name);
                    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, on, &label));
                    response.on_disabled_hover_text(if text == "Use" {
                        "In use"
                    } else {
                        "Built-in templates never change"
                    })
                };
                if button(ui, !used, "Use").clicked() {
                    let change = Change::SelectTemplate(template.id.clone());
                    out.push(Request::Apply(change));
                }
                if button(ui, true, "Duplicate").clicked() {
                    let change = Change::DuplicateTemplate(template.id.clone());
                    out.push(Request::Apply(change));
                }
                let rename = if renaming { "Done" } else { "Rename" };
                if button(ui, own, rename).clicked() {
                    page.templates.renaming = (!renaming).then(|| template.id.clone());
                }
                if button(ui, true, "Edit").clicked() {
                    if !used {
                        let change = Change::SelectTemplate(template.id.clone());
                        out.push(Request::Apply(change));
                    }
                    page.section = Section::Layout;
                    page.message = None;
                    if !own {
                        page.say(
                            "Built-in templates never change: your first change makes a copy.",
                            false,
                        );
                    }
                }
                if button(ui, own, "Delete").clicked() {
                    let change = Change::DeleteTemplate(template.id.clone());
                    out.push(Request::Apply(change));
                }
            });
        });
}

/// The template as a wide window shows it, small.
fn thumbnail(ui: &mut Ui, settings: &Settings, template: &Template) {
    let theme = themes::current(settings);
    let width = (ui.available_width() - 8.0) / f32::from(DESIGN_COLUMNS);
    let (_, height) = screen::font(ui.painter(), width);
    let canvas = screen::compose(template, settings, DESIGN_COLUMNS);
    // The same height for every card, so that the grid stays one.
    let size = vec2(ui.available_width(), 20.0 * height + 8.0);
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
    let at = rect.min + vec2(4.0, 4.0);
    screen::paint(&painter, at, &canvas, vec2(width, height), theme);
}
