//! Themes: pick, preview, edit, copy, rename, reset, import and export.

use egui::text::LayoutJob;
use egui::{
    Color32, FontId, Frame, Margin, Rect, Role, Sense, Stroke, StrokeKind, TextFormat, Ui,
    WidgetInfo, pos2, vec2,
};
use tb_core::builtin;
use tb_core::change::{Change, ColorSlot, ThemeEdit};
use tb_core::color::Rgb;
use tb_core::settings::Settings;
use tb_core::theme::{Backdrop, Theme, ThemeColors};

use crate::kit::{self, color};
use crate::{Request, SettingsUi};

const ANSI: [&str; 8] = [
    "Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White",
];

/// The theme in use. A file that names a missing one has been repaired by the store.
pub fn current(settings: &Settings) -> &Theme {
    settings
        .find_theme(&settings.theme)
        .unwrap_or(&builtin::themes()[1])
}

fn is_own(settings: &Settings, theme: &Theme) -> bool {
    settings.own_themes.iter().any(|t| t.id == theme.id)
}

fn slot_color(colors: &ThemeColors, slot: ColorSlot) -> Rgb {
    match slot {
        ColorSlot::Background => colors.background,
        ColorSlot::Text => colors.text,
        ColorSlot::Dim => colors.dim,
        ColorSlot::Faint => colors.faint,
        ColorSlot::Accent => colors.accent,
        ColorSlot::Cursor => colors.cursor,
        ColorSlot::Selection => colors.selection,
        ColorSlot::Ansi(i) => colors.ansi[usize::from(i % 16)],
    }
}

fn slot_name(slot: ColorSlot) -> String {
    match slot {
        ColorSlot::Background => "Background".into(),
        ColorSlot::Text => "Text".into(),
        ColorSlot::Dim => "Dim text".into(),
        ColorSlot::Faint => "Border".into(),
        ColorSlot::Accent => "Accent".into(),
        ColorSlot::Cursor => "Cursor".into(),
        ColorSlot::Selection => "Selection".into(),
        ColorSlot::Ansi(i) if i < 8 => ANSI[usize::from(i)].into(),
        ColorSlot::Ansi(i) => format!("Bright {}", ANSI[usize::from(i % 8)].to_lowercase()),
    }
}

/// The ratio shown beside a colour and the least it should reach. `None` where no text or cursor
/// is read in that colour.
fn ratio(colors: &ThemeColors, slot: ColorSlot) -> Option<(f64, f64)> {
    let on_background = |c: Rgb| c.contrast_ratio(colors.background);
    match slot {
        ColorSlot::Background | ColorSlot::Faint => None,
        ColorSlot::Ansi(0 | 7 | 8 | 15) => None,
        ColorSlot::Selection => Some((colors.text.contrast_ratio(colors.selection), 4.5)),
        ColorSlot::Cursor => Some((on_background(colors.cursor), 3.0)),
        other => Some((on_background(slot_color(colors, other)), 4.5)),
    }
}

/// What is hard to read, in words (BH-set-06).
fn low_contrast_text(colors: &ThemeColors) -> Option<String> {
    let low = colors.low_contrast();
    if low.is_empty() {
        return None;
    }
    let pairs: Vec<String> = low
        .iter()
        .map(|pair| {
            let under = match pair.backdrop {
                Backdrop::Background => "",
                Backdrop::Panel => " on panels",
                Backdrop::Selection => " on selection",
            };
            format!("{}{under} ({:.1}:1)", slot_name(pair.slot), pair.ratio)
        })
        .collect();
    Some(format!(
        "Contrast under 4.5:1 for {}. Text in these colours may be hard to read.",
        pairs.join(", ")
    ))
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let theme = current(settings);
    page.pair(
        ui,
        out,
        |ui, page, out| {
            kit::group(ui, "Themes", |ui| list(ui, page, settings, theme, out));
        },
        |ui, _, _| {
            kit::group(ui, "Preview", |ui| {
                sample(ui, &theme.colors);
                match low_contrast_text(&theme.colors) {
                    Some(text) => kit::warning(ui, &text),
                    None => kit::hint(ui, "Every checked text colour reaches 4.5:1."),
                }
            });
        },
    );
    page.pair(
        ui,
        out,
        |ui, page, out| {
            kit::group(ui, "Colours", |ui| {
                use ColorSlot::{Accent, Background, Cursor, Dim, Faint, Selection, Text};
                for slot in [Background, Text, Dim, Accent, Faint, Cursor, Selection] {
                    color_row(ui, page, theme, slot, out);
                }
                kit::hint(
                    ui,
                    "Ratios are against the background (selection: text on selection). Text should \
                     reach 4.5:1, the cursor 3:1.",
                );
            });
        },
        |ui, page, out| {
            kit::group(ui, "ANSI colours", |ui| {
                for i in 0..16 {
                    color_row(ui, page, theme, ColorSlot::Ansi(i), out);
                }
            });
        },
    );
    page.pair(
        ui,
        out,
        |ui, _, out| {
            kit::group(ui, "Defaults of this theme", |ui| {
                if kit::button(ui, "Use the current cursor").clicked() {
                    out.push(Request::Apply(Change::EditTheme(
                        theme.id.clone(),
                        ThemeEdit::Cursor(settings.cursor.style),
                    )));
                }
                kit::hint(
                    ui,
                    "Picking a theme also sets its cursor. This remembers the cursor you use now \
                     as this theme's.",
                );
            });
        },
        |ui, page, out| {
            kit::group(ui, "Import and export", |ui| {
                kit::row(ui, "Theme file", |ui| {
                    let width = ui.available_width().max(120.0);
                    if let Some(path) = page.typing.field(ui, "Theme file", &page.path, width) {
                        page.path = path;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if kit::button(ui, "Import theme").clicked() {
                        out.push(Request::ImportTheme);
                    }
                    if kit::button(ui, "Export this theme").clicked() {
                        out.push(Request::ExportTheme(theme.id.clone()));
                    }
                });
                kit::hint(
                    ui,
                    "Type the path of a theme file. ~ is your home folder. Export without a path \
                     writes to your home folder.",
                );
            });
        },
    );
}

fn list(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    theme: &Theme,
    out: &mut Vec<Request>,
) {
    for each in builtin::themes().iter().chain(&settings.own_themes) {
        let picked = each.id == theme.id;
        let tag = if is_own(settings, each) {
            "yours"
        } else {
            "built in"
        };
        if row(ui, each, tag, picked) && !picked {
            out.push(Request::Apply(Change::SelectTheme(each.id.clone())));
        }
        ui.add_space(-5.0);
    }
    ui.add_space(5.0);
    let own = is_own(settings, theme);
    ui.horizontal_wrapped(|ui| {
        if kit::button(ui, "Duplicate").clicked() {
            let mut copy = theme.clone();
            copy.name = format!("{} copy", theme.name);
            out.push(Request::Apply(Change::AddTheme(copy)));
        }
        if kit::button_if(ui, own, "Delete")
            .on_disabled_hover_text("Built-in themes cannot be deleted")
            .clicked()
        {
            out.push(Request::Apply(Change::DeleteTheme(theme.id.clone())));
        }
        if kit::button_if(ui, own, "Reset")
            .on_hover_text("Back to the colours it had when you made it")
            .on_disabled_hover_text("Built-in themes never change")
            .clicked()
        {
            out.push(Request::Apply(Change::ResetTheme(theme.id.clone())));
        }
    });
    if own {
        kit::row(ui, "Name", |ui| {
            let width = ui.available_width().clamp(80.0, 180.0);
            if let Some(name) = page.typing.field(ui, "Theme name", &theme.name, width)
                && !name.trim().is_empty()
            {
                out.push(Request::Apply(Change::EditTheme(
                    theme.id.clone(),
                    ThemeEdit::Name(name),
                )));
            }
        });
    } else {
        kit::hint(
            ui,
            "Built-in themes never change. Editing one makes a copy that is yours.",
        );
    }
}

/// One theme in the list: its colours, name and whose it is.
fn row(ui: &mut Ui, theme: &Theme, tag: &str, picked: bool) -> bool {
    let size = vec2(ui.available_width(), 28.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, picked, &theme.name));
    let painter = ui.painter();
    let fill = match (picked, response.hovered()) {
        (true, _) => Color32::from_gray(0x24),
        (false, true) => Color32::from_gray(0x20),
        _ => Color32::TRANSPARENT,
    };
    let edge = if picked {
        Color32::from_gray(0xd0)
    } else {
        kit::LINE
    };
    painter.rect(rect, 0.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    let c = &theme.colors;
    let dots = [
        c.background,
        c.text,
        c.accent,
        c.ansi[1],
        c.ansi[2],
        c.ansi[3],
        c.ansi[4],
    ];
    let mut x = rect.left() + 8.0;
    for dot in dots {
        let square = Rect::from_min_size(pos2(x, rect.center().y - 7.0), vec2(11.0, 14.0));
        painter.rect(
            square,
            0.0,
            color(dot),
            Stroke::new(1.0, kit::CONTROL_EDGE),
            StrokeKind::Inside,
        );
        x += 12.0;
    }
    let tag = painter.layout_no_wrap(tag.to_owned(), FontId::proportional(11.5), kit::DIM);
    let tag_at = pos2(
        rect.right() - 8.0 - tag.size().x,
        rect.center().y - tag.size().y / 2.0,
    );
    let room = (tag_at.x - x - 16.0).max(20.0);
    let mut job =
        LayoutJob::simple_singleline(theme.name.clone(), FontId::proportional(12.0), kit::TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let name = painter.layout_job(job);
    painter.galley(
        pos2(x + 8.0, rect.center().y - name.size().y / 2.0),
        name,
        kit::TEXT,
    );
    painter.galley(tag_at, tag, kit::DIM);
    kit::ring(ui, &response);
    response.clicked()
}

/// A few lines as the terminal would show them, in the colours of the theme.
fn sample(ui: &mut Ui, c: &ThemeColors) {
    let font = FontId::monospace(12.0);
    let mut job = LayoutJob::default();
    let mut put = |text: &str, ink: Rgb, under: Option<Rgb>| {
        job.append(
            text,
            0.0,
            TextFormat {
                font_id: font.clone(),
                color: color(ink),
                background: under.map_or(Color32::TRANSPARENT, color),
                ..Default::default()
            },
        );
    };
    put("~/templebash ", c.ansi[4], None);
    put("$ ", c.ansi[2], None);
    put("ls\n", c.text, None);
    put("docs  src  ", c.ansi[4], None);
    put("Cargo.toml  LICENSE\n", c.text, None);
    put("~/templebash ", c.ansi[4], None);
    put("$ ", c.ansi[2], None);
    put("git status\n", c.text, None);
    put("On branch main\n", c.text, None);
    put("modified: ", c.ansi[1], None);
    put("src/lib.rs ", c.text, None);
    put("new: ", c.ansi[2], None);
    put("a.md\n", c.text, None);
    put("warning ", c.ansi[3], None);
    put("info ", c.ansi[6], None);
    put("ok\n", c.ansi[5], None);
    put("dim text, ", c.dim, None);
    put("accent text, ", c.accent, None);
    put("selected text", c.text, Some(c.selection));
    put("\nborder ", c.faint, None);
    put("────────\n", c.faint, None);
    for (i, ansi) in c.ansi.iter().enumerate() {
        put("   ", c.text, Some(*ansi));
        put(if i == 7 { "\n" } else { " " }, c.text, None);
    }
    put("\n~ $ ", c.dim, None);
    put(" ", c.text, Some(c.cursor));
    Frame::new()
        .fill(color(c.background))
        .stroke(Stroke::new(1.0, kit::LINE))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(job).extend());
        });
}

/// A colour with its picker, its hex value and how well it reads.
pub fn color_row(
    ui: &mut Ui,
    page: &mut SettingsUi,
    theme: &Theme,
    slot: ColorSlot,
    out: &mut Vec<Request>,
) {
    let now = slot_color(&theme.colors, slot);
    let name = slot_name(slot);
    let mut change = |rgb: Rgb| {
        out.push(Request::Apply(Change::EditTheme(
            theme.id.clone(),
            ThemeEdit::Color(slot, rgb),
        )));
    };
    ui.horizontal(|ui| {
        let narrow = ui.available_width() < 250.0;
        let width = if narrow { 62.0 } else { 100.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
        ui.painter()
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .text(
                rect.left_center(),
                egui::Align2::LEFT_CENTER,
                &name,
                FontId::proportional(12.0),
                kit::TEXT,
            );
        if let Some(rgb) = picker(ui, &name, now) {
            change(rgb);
        }
        let field = format!("{name} hex value");
        if let Some(text) = page.typing.field(ui, &field, &now.to_string(), 68.0)
            && let Ok(rgb) = text.parse::<Rgb>()
        {
            change(rgb);
        }
        if let Some((ratio, least)) = ratio(&theme.colors, slot) {
            let ink = if ratio < least { kit::WARN } else { kit::DIM };
            ui.label(
                egui::RichText::new(format!("{ratio:.1}:1"))
                    .small()
                    .color(ink),
            );
        }
    });
}

/// A swatch that opens red, green and blue sliders, all of which work from the keyboard.
fn picker(ui: &mut Ui, name: &str, now: Rgb) -> Option<Rgb> {
    let (rect, swatch) = ui.allocate_exact_size(vec2(32.0, 24.0), Sense::click());
    swatch.widget_info(|| {
        WidgetInfo::labeled(Role::ColorWell, true, format!("{name} colour picker"))
    });
    ui.painter().rect(
        rect,
        0.0,
        color(now),
        Stroke::new(1.0, kit::CONTROL_EDGE),
        StrokeKind::Inside,
    );
    kit::ring(ui, &swatch);
    let mut next = now;
    egui::Popup::from_toggle_button_response(&swatch)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let channels = [
                ("Red", &mut next.r),
                ("Green", &mut next.g),
                ("Blue", &mut next.b),
            ];
            for (channel, value) in channels {
                let slider = egui::Slider::new(value, 0..=255).text(channel);
                let response = ui.add(slider);
                kit::ring(ui, &response);
            }
        });
    (next != now).then_some(next)
}
