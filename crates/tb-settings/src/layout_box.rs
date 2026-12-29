//! The title, border, fill, colours and lines of a text box.

use egui::Ui;
use tb_core::color::ColorRole;
use tb_core::template::{
    BoxLine, Field, Fill, LineStyle, LineValue, MAX_BOX_LINES, TextAlign, TextBox,
};

use crate::{SettingsUi, kit, window};

const FILLS: [(Fill, &str); 3] = [
    (Fill::None, "None"),
    (Fill::Soft, "Soft"),
    (Fill::Solid, "Solid"),
];

const ALIGNS: [(TextAlign, &str); 3] = [
    (TextAlign::Left, "Left"),
    (TextAlign::Center, "Centred"),
    (TextAlign::Right, "Right"),
];

/// What a line says: a field, or `None` for text the user types.
const FIELDS: [(Option<Field>, &str); 20] = [
    (None, "Custom text"),
    (Some(Field::App), "App and version"),
    (Some(Field::Greeting), "Greeting"),
    (Some(Field::User), "User"),
    (Some(Field::Host), "Computer name"),
    (Some(Field::Os), "System"),
    (Some(Field::Kernel), "Kernel"),
    (Some(Field::Shell), "Shell"),
    (Some(Field::Cpu), "Processor"),
    (Some(Field::Gpu), "Graphics"),
    (Some(Field::Memory), "Memory"),
    (Some(Field::Disk), "Disk"),
    (Some(Field::Uptime), "Uptime"),
    (Some(Field::Load), "Load"),
    (Some(Field::Processes), "Processes"),
    (Some(Field::TerminalSize), "Terminal size"),
    (Some(Field::ThemeName), "Theme"),
    (Some(Field::Date), "Date"),
    (Some(Field::Tip), "Tip"),
    (Some(Field::ColorDots), "Colour dots"),
];

/// The groups that edit `text`, changing it in place.
pub fn show(ui: &mut Ui, page: &mut SettingsUi, text: &mut TextBox) {
    let field_width = |ui: &Ui| ui.available_width().clamp(80.0, 200.0) - 16.0;
    kit::group(ui, "Text box", |ui| {
        kit::row(ui, "Title", |ui| {
            let width = field_width(ui);
            if let Some(title) = page.typing.field(ui, "Box title", &text.title, width) {
                text.title = title;
            }
        });
        kit::row(ui, "Border", |ui| {
            kit::select::<LineStyle>(ui, "Box border", &mut text.border, &window::LINES);
        });
        kit::row(ui, "Fill", |ui| {
            kit::select(ui, "Box fill", &mut text.fill, &FILLS)
        });
        kit::row(ui, "Text align", |ui| {
            kit::select(ui, "Box text align", &mut text.align, &ALIGNS);
        });
    });
    kit::group(ui, "Box colours", |ui| {
        for (label, role) in [
            ("Border", &mut text.border_color),
            ("Title", &mut text.title_color),
            ("Labels", &mut text.label_color),
            ("Values", &mut text.value_color),
        ] {
            kit::row(ui, label, |ui| {
                kit::select::<ColorRole>(ui, &format!("{label} colour"), role, &window::ROLES);
            });
        }
    });
    kit::group(ui, "Lines", |ui| lines(ui, page, &mut text.lines));
}

fn lines(ui: &mut Ui, page: &mut SettingsUi, lines: &mut Vec<BoxLine>) {
    let count = lines.len();
    let (mut swap, mut remove) = (None, None);
    for (i, line) in lines.iter_mut().enumerate() {
        let n = i + 1;
        ui.horizontal_wrapped(|ui| {
            let name = format!("Label of line {n}");
            if let Some(label) = page.typing.field(ui, &name, &line.label, 80.0) {
                line.label = label;
            }
            let mut field = match &line.value {
                LineValue::Field(field) => Some(*field),
                LineValue::Text(_) => None,
            };
            let before = field;
            kit::select(ui, &format!("Value of line {n}"), &mut field, &FIELDS);
            if field != before {
                line.value = match field {
                    Some(field) => LineValue::Field(field),
                    None => LineValue::Text("Your text here".into()),
                };
            }
            if let LineValue::Text(value) = &mut line.value {
                let name = format!("Text of line {n}");
                if let Some(typed) = page.typing.field(ui, &name, value, 140.0) {
                    *value = typed;
                }
            }
            let small = |ui: &mut Ui, on: bool, sign: &str, what: &str| {
                let response = kit::button_if(ui, on, sign);
                let label = format!("{what} line {n}");
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &label));
                response.on_hover_text(label.clone()).clicked()
            };
            if small(ui, i > 0, "↑", "Move up") {
                swap = Some((i, i - 1));
            }
            if small(ui, n < count, "↓", "Move down") {
                swap = Some((i, i + 1));
            }
            if small(ui, true, "×", "Remove") {
                remove = Some(i);
            }
        });
    }
    if let Some((a, b)) = swap {
        lines.swap(a, b);
    }
    if let Some(i) = remove {
        lines.remove(i);
    }
    if kit::button_if(ui, lines.len() < MAX_BOX_LINES, "Add line").clicked() {
        lines.push(BoxLine {
            label: String::new(),
            value: LineValue::Field(Field::Os),
        });
    }
    kit::hint(
        ui,
        "Each line is a label and a value: a field of this computer, or your own text.",
    );
}
