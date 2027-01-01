//! Text: ready-made text boxes to search, filter and add to the start screen (BH-set-12).

mod ready;

use egui::{Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use tb_core::change::{SizeEdit, TemplateEdit};
use tb_core::settings::Settings;
use tb_core::template::{DESIGN_COLUMNS, MAX_PIECES, Piece, PieceKind, SizeClass, Template};

use crate::kit::{self, color};
use crate::{Request, SettingsUi, art_filter, layout, layout_screen as screen, themes};
use ready::{Ready, all};

/// The columns a ready-made box is drawn and added at.
const BOX_COLUMNS: u16 = 40;
/// The most rows a box takes, which sets the height of every picture so that the grid stays one.
const PICTURE_ROWS: f32 = 10.0;
/// The narrowest a card is before the grid has one column fewer.
const CARD_MIN: f32 = 290.0;
const CARD_GAP: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    System,
    Time,
    Commands,
    Personal,
    Decorative,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Time => "Time",
            Self::Commands => "Commands",
            Self::Personal => "Personal",
            Self::Decorative => "Decorative",
        }
    }
}

const KINDS: [(Option<Kind>, &str); 6] = [
    (None, "All"),
    (Some(Kind::System), "System"),
    (Some(Kind::Time), "Time"),
    (Some(Kind::Commands), "Commands"),
    (Some(Kind::Personal), "Personal"),
    (Some(Kind::Decorative), "Decorative"),
];

/// What the section keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    find: String,
    kind: Option<Kind>,
    /// The size a box is added to, if one was chosen. Until then, the one of the window.
    size: Option<SizeClass>,
}

impl State {
    fn narrows(&self) -> bool {
        !self.find.is_empty() || self.kind.is_some()
    }

    fn clear(&mut self) {
        self.find.clear();
        self.kind = None;
    }

    fn takes(&self, ui: &Ui, settings: &Settings, ready: &Ready) -> bool {
        let of_kind = self.kind.is_none_or(|kind| ready.kinds.contains(&kind));
        of_kind
            && (self.find.is_empty()
                || art_filter::has_words(&said(ui, settings, ready), &self.find))
    }
}

/// What the card of a box says, for the search: its name, note, kinds and the drawn box.
fn said(ui: &Ui, settings: &Settings, ready: &Ready) -> String {
    let canvas = screen::compose_now(ui, &ready.drawn, settings, DESIGN_COLUMNS);
    let rows = canvas.rows().iter();
    let rows = rows.map(|row| row.iter().map(|cell| cell.ch).collect::<String>());
    let kinds = ready.kinds.iter().map(|kind| kind.label().to_owned());
    let words = [ready.name, ready.note].map(String::from);
    let said = words.into_iter().chain(kinds).chain(rows);
    said.collect::<Vec<_>>().join("\n")
}

/// Said when a box is added to a template that holds the most pieces there are.
const FULL: &str =
    "This size of the template is full: it holds 14 pieces. Remove one on Layout to add a box.";

/// The size a box is added to: the chosen one, else the one the window shows.
fn edited(page: &SettingsUi, settings: &Settings) -> SizeClass {
    let chosen = page.text_boxes.size;
    chosen.unwrap_or_else(|| page.opening_size(settings))
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let found: Vec<&Ready> = all()
        .iter()
        .filter(|ready| page.text_boxes.takes(ui, settings, ready))
        .collect();
    kit::group(ui, "Find a text box", |ui| {
        let state = &mut page.text_boxes;
        kit::row(ui, "Find", |ui| {
            let width = (ui.available_width() - 96.0).clamp(80.0, 300.0);
            if let Some(find) = page.typing.field(ui, "Find a text box", &state.find, width) {
                state.find = find;
            }
            if state.narrows() && kit::button(ui, "Clear filters").clicked() {
                state.clear();
            }
        });
        kit::row(ui, "Kind", |ui| {
            for (kind, label) in KINDS {
                if kit::choice(ui, state.kind == kind, label).clicked() {
                    state.kind = kind;
                }
            }
        });
        let count = if found.len() == all().len() {
            format!("{} text boxes", all().len())
        } else {
            format!("{} of {} text boxes", found.len(), all().len())
        };
        kit::hint(ui, &count);
    });

    let whole = screen::current(settings);
    let size = edited(page, settings);
    let shown = screen::sized(whole, size, settings);
    kit::group(ui, "Add to the start screen", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Template");
            ui.strong(&whole.name);
            let whose = if screen::is_builtin(whole) {
                "built in: your first change makes a copy"
            } else {
                "yours"
            };
            ui.label(egui::RichText::new(whose).color(kit::DIM));
        });
        kit::row(ui, "Add to", |ui| {
            for (each, label) in layout::SIZES {
                let label = format!("{label} ({})", each.design_columns());
                if kit::choice(ui, edited(page, settings) == each, &label).clicked() {
                    page.text_boxes.size = Some(each);
                }
            }
        });
        if shown.pieces.len() >= MAX_PIECES {
            kit::warning(ui, FULL);
        }
    });

    kit::group(ui, "Text boxes", |ui| {
        if found.is_empty() {
            empty(ui, &mut page.text_boxes);
        }
        let columns = grid_columns(ui.available_width());
        for row in found.chunks(columns) {
            ui.columns(columns, |cells| {
                for (cell, ready) in cells.iter_mut().zip(row) {
                    card(cell, page, settings, ready, &shown, out);
                }
            });
        }
        kit::hint(
            ui,
            "A box you add can be moved, resized and rewritten on Layout.",
        );
    });
}

/// One column where a card would be too narrow to read its box, at most three.
fn grid_columns(width: f32) -> usize {
    (((width + CARD_GAP) / (CARD_MIN + CARD_GAP)) as usize).clamp(1, 3)
}

fn empty(ui: &mut Ui, state: &mut State) {
    let find = state.find.trim();
    let text = if find.is_empty() {
        "No text box matches these filters.".to_owned()
    } else {
        format!("No text box matches \"{find}\".")
    };
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(text).size(14.0));
        if kit::button(ui, "Clear filters").clicked() {
            state.clear();
        }
    });
}

fn card(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    ready: &Ready,
    shown: &Template,
    out: &mut Vec<Request>,
) {
    let size = name_of(edited(page, settings));
    let on = |p: &Piece| matches!(&p.kind, PieceKind::Text(text) if text == ready.text());
    let added = shown.pieces.iter().any(on);
    let edge = if added {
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
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(ready.name).strong()).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let kinds: Vec<_> = ready.kinds.iter().map(|k| k.label()).collect();
                    let kinds = egui::RichText::new(kinds.join(" · ")).small();
                    ui.label(kinds.color(kit::DIM));
                });
            });
            picture(ui, settings, ready);
            kit::hint(ui, ready.note);
            let label = if added {
                format!("Added to {size}")
            } else {
                "Add to start screen".to_owned()
            };
            let button = ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                kit::choice(ui, added, &label)
            });
            let button = button.inner;
            let said = if added {
                format!("{} added to {size}", ready.name)
            } else {
                format!("Add {} to the start screen, {size} size", ready.name)
            };
            button.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &said));
            if button.clicked() && !added {
                add(page, settings, ready, shown, out);
            }
        });
}

/// What `size` is called.
fn name_of(size: SizeClass) -> &'static str {
    let found = layout::SIZES.iter().find(|(each, _)| *each == size);
    found.map_or("", |(_, name)| name)
}

/// The box as the start screen draws it, with the values Settings shows everywhere.
fn picture(ui: &mut Ui, settings: &Settings, ready: &Ready) {
    let theme = themes::current(settings);
    let cell = ((ui.available_width() - 8.0) / f32::from(BOX_COLUMNS)).clamp(2.0, 8.0);
    let (_, height) = screen::font(ui.painter(), cell);
    let size = vec2(ui.available_width(), PICTURE_ROWS * height + 8.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, ready.name));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let canvas = screen::compose_now(ui, &ready.drawn, settings, DESIGN_COLUMNS);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect(
        rect,
        0.0,
        color(theme.colors.background),
        Stroke::new(1.0, kit::LINE),
        StrokeKind::Inside,
    );
    let drawn = vec2(
        f32::from(BOX_COLUMNS) * cell,
        canvas.rows().len() as f32 * height,
    );
    let at = rect.center() - drawn / 2.0;
    screen::paint(&painter, at, &canvas, vec2(cell, height), theme);
}

/// Puts the box in the start screen in use, in the size that is chosen, under every piece.
fn add(
    page: &mut SettingsUi,
    settings: &Settings,
    ready: &Ready,
    shown: &Template,
    out: &mut Vec<Request>,
) {
    let size = edited(page, settings);
    let label = name_of(size);
    if shown.pieces.len() >= MAX_PIECES {
        page.say(FULL, true);
        return;
    }
    let whole = screen::current(settings);
    let columns = size.design_columns();
    let piece = Piece {
        id: layout::new_id(whole),
        visible: true,
        x: 2,
        y: layout::below(settings, shown, columns),
        width: BOX_COLUMNS.min(columns - 4),
        height: 0,
        kind: PieceKind::Text(ready.text().clone()),
    };
    let edit = TemplateEdit::At(size, SizeEdit::AddPiece(piece));
    let queued = out.len();
    layout::apply(page, whole, edit, out);
    // Only one template edit is taken in a frame, so a second box is not on its way.
    if out.len() == queued {
        return;
    }
    let after = if screen::is_builtin(whole) {
        layout::COPIED
    } else {
        "Undo takes it off again."
    };
    page.say(format!("{} added to {label}. {after}", ready.name), false);
}
