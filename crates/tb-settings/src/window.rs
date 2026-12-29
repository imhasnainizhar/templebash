//! Window: font size, see-through, blur, and the lines between panes.

use egui::{FontId, Frame, Margin, Stroke, Ui, text::LayoutJob};
use tb_core::change::Change;
use tb_core::color::ColorRole;
use tb_core::settings::{MAX_BLUR, MAX_FONT_SIZE, MIN_FONT_SIZE, PaneStyle, Settings};
use tb_core::template::LineStyle;

use crate::kit::{self, color};
use crate::{Request, SettingsUi, themes};

pub const LINES: [(LineStyle, &str); 6] = [
    (LineStyle::None, "None"),
    (LineStyle::Thin, "Thin"),
    (LineStyle::Rounded, "Rounded"),
    (LineStyle::Heavy, "Heavy"),
    (LineStyle::Dashed, "Dashed"),
    (LineStyle::Double, "Double"),
];

pub const ROLES: [(ColorRole, &str); 10] = [
    (ColorRole::Faint, "Border"),
    (ColorRole::Dim, "Dim"),
    (ColorRole::Text, "Text"),
    (ColorRole::Accent, "Accent"),
    (ColorRole::Red, "Red"),
    (ColorRole::Green, "Green"),
    (ColorRole::Yellow, "Yellow"),
    (ColorRole::Blue, "Blue"),
    (ColorRole::Magenta, "Magenta"),
    (ColorRole::Cyan, "Cyan"),
];

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let mut font = settings.font_size;
    let mut see = settings.window;
    let mut panes = settings.panes;
    page.pair(
        ui,
        out,
        |ui, page, _| {
            kit::group(ui, "Font", |ui| {
                kit::row(ui, "Font size", |ui| {
                    let slider =
                        egui::Slider::new(&mut font, MIN_FONT_SIZE..=MAX_FONT_SIZE).suffix(" px");
                    let response = ui.add(slider);
                    kit::ring(ui, &response);
                });
                kit::hint(
                    ui,
                    "One size for every character, so everything stays on the grid.",
                );
            });
            kit::group(ui, "See-through", |ui| {
                kit::switch(ui, &mut see.keep_text_readable, "Keep text readable");
                kit::row(ui, "Transparency", |ui| {
                    let slider = egui::Slider::new(&mut see.transparency, 0..=100).suffix("%");
                    let response = ui.add(slider);
                    kit::ring(ui, &response);
                });
                if see.keep_text_readable {
                    let colors = &themes::current(settings).colors;
                    let limit = page.environment.transparency_limit.map(|of| of(colors));
                    match limit {
                        Some(limit) if see.transparency > limit => kit::warning(
                            ui,
                            &format!(
                                "Held at {limit}%: with this theme, text would be hard to read \
                                 above that."
                            ),
                        ),
                        _ => kit::hint(
                            ui,
                            "Limits how see-through the window gets, so that text keeps its \
                             contrast over any desktop.",
                        ),
                    }
                } else {
                    kit::warning(
                        ui,
                        "No limit. Text may be hard to read over a busy desktop.",
                    );
                }
                if page.environment.blur {
                    kit::row(ui, "Blur", |ui| {
                        let slider = egui::Slider::new(&mut see.blur, 0..=MAX_BLUR).suffix(" px");
                        let response = ui.add(slider);
                        kit::ring(ui, &response);
                    });
                    kit::hint(
                        ui,
                        "Blur softens the desktop behind the window. It shows once transparency is \
                         above 0%.",
                    );
                }
            });
        },
        |ui, _, _| {
            kit::group(ui, "Borders and dividers", |ui| {
                kit::row(ui, "Line style", |ui| {
                    kit::select(ui, "Line style", &mut panes.line, &LINES);
                });
                kit::row(ui, "Line colour", |ui| {
                    kit::select(ui, "Line colour", &mut panes.color, &ROLES);
                });
                preview(ui, settings, settings.panes);
                kit::hint(
                    ui,
                    "Lines go between split views. The view in use is drawn in the accent.",
                );
            });
        },
    );
    kit::group(ui, "Setup", |ui| {
        if kit::button(ui, "Run setup again").clicked() {
            out.push(Request::RunSetup);
        }
        kit::hint(
            ui,
            "Theme, start screen and Claude Code, one step at a time.",
        );
    });
    if font != settings.font_size {
        out.push(Request::Apply(Change::SetFontSize(font)));
    }
    if see != settings.window {
        out.push(Request::Apply(Change::SetWindow(see)));
    }
    if panes != settings.panes {
        out.push(Request::Apply(Change::SetPaneStyle(panes)));
    }
}

/// The corners, the flat and the upright line of a style.
fn box_chars(line: LineStyle) -> [char; 6] {
    match line {
        LineStyle::None => [' '; 6],
        LineStyle::Thin => ['┌', '┐', '└', '┘', '─', '│'],
        LineStyle::Rounded => ['╭', '╮', '╰', '╯', '─', '│'],
        LineStyle::Heavy => ['┏', '┓', '┗', '┛', '━', '┃'],
        LineStyle::Dashed => ['┌', '┐', '└', '┘', '┄', '┆'],
        LineStyle::Double => ['╔', '╗', '╚', '╝', '═', '║'],
    }
}

/// Two panes side by side in the chosen lines, the first one in use.
fn preview(ui: &mut Ui, settings: &Settings, panes: PaneStyle) {
    let c = themes::current(settings).colors;
    let [tl, tr, bl, br, flat, up] = box_chars(panes.line);
    let mut job = LayoutJob::default();
    let font = FontId::monospace(12.0);
    let mut put = |text: String, ink| {
        let format = egui::TextFormat {
            font_id: font.clone(),
            color: color(ink),
            line_height: Some(14.0),
            ..Default::default()
        };
        job.append(&text, 0.0, format);
    };
    let edge = |left, right| format!("{left}{}{right}", flat.to_string().repeat(13));
    let (used, other) = (c.accent, c.role(panes.color));
    put(edge(tl, tr), used);
    put(edge(tl, tr) + "\n", other);
    for (first, second) in [
        ("$ ls         ", "$ git status "),
        ("docs  src    ", "clean        "),
    ] {
        put(up.to_string(), used);
        put(first.to_owned(), c.text);
        put(up.to_string(), used);
        put(up.to_string(), other);
        put(second.to_owned(), c.text);
        put(format!("{up}\n"), other);
    }
    put(edge(bl, br), used);
    put(edge(bl, br), other);
    Frame::new()
        .fill(color(c.background))
        .stroke(Stroke::new(1.0, kit::LINE))
        .inner_margin(Margin::symmetric(8, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(job).extend());
        });
}
