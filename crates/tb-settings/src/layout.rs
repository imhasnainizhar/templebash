//! Layout: the pieces of the start screen, where they are and what they hold (BH-set-03, 04).

use egui::{DragValue, Ui};
use tb_core::change::{Change, TemplateEdit};
use tb_core::id::PieceId;
use tb_core::settings::Settings;
use tb_core::template::{
    ArtColor, ArtSource, BoxLine, Charset, LayoutMode, LineStyle, LineValue, MAX_LAYOUT_WIDTH_PX,
    MAX_PIECE_HEIGHT, MAX_PIECE_WIDTH, MAX_PIECE_X, MAX_PIECE_Y, MAX_PIECES, MIN_LAYOUT_WIDTH_PX,
    Piece, PieceKind, STACK_COLUMNS, StackAlign, Template, TextBox,
};

use crate::layout_canvas::{self, name};
use crate::{Request, SettingsUi, kit, layout_art, layout_box, layout_screen as screen, window};

/// The window widths the layout can be previewed at.
const PREVIEWS: [(u16, &str); 3] = [(112, "Wide"), (76, "Medium"), (44, "Small")];

/// What the section keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    selected: Option<PieceId>,
    /// Which of [`PREVIEWS`].
    preview: usize,
    drag: Option<layout_canvas::Drag>,
}

/// Said when a built-in template is edited (BR-set-05).
pub const COPIED: &str = "Built-in templates never change: your change was made to a copy.";

/// Asks for one edit of `template`. Only one in a frame: a second edit of a built-in would make a
/// second copy.
fn edit(page: &mut SettingsUi, template: &Template, edit: TemplateEdit, out: &mut Vec<Request>) {
    let asked = |r: &Request| matches!(r, Request::Apply(Change::EditTemplate(..)));
    if out.iter().any(asked) {
        return;
    }
    if screen::is_builtin(template) {
        page.say(COPIED, false);
    }
    let change = Change::EditTemplate(template.id.clone(), edit);
    out.push(Request::Apply(change));
}

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let template = screen::current(settings);
    let there = |id: &PieceId| template.pieces.iter().any(|p| &p.id == id);
    if !page.layout.selected.as_ref().is_some_and(there) {
        page.layout.selected = template.pieces.first().map(|p| p.id.clone());
    }
    top(ui, page, settings, template, out);
    let columns = PREVIEWS[page.layout.preview].0;
    kit::group(ui, "Layout", |ui| {
        let state = &mut page.layout;
        let change = layout_canvas::show(
            ui,
            &mut state.selected,
            &mut state.drag,
            settings,
            template,
            columns,
        );
        if let Some(change) = change {
            edit(page, template, change, out);
        }
        let stacked = screen::area(template, settings, columns).stacked;
        kit::hint(
            ui,
            if stacked {
                "On a window this small the pieces stack in the order of the list below, so \
                 dragging is off. Preview as Wide or Medium to drag."
            } else {
                "Drag a piece to move it, drag its right or bottom edge to resize it. With the \
                 keyboard: Tab to a piece, arrows move it, Shift and arrows resize it, Delete \
                 removes it. The number fields below do the same."
            },
        );
    });
    let selected = page.layout.selected.clone();
    let piece = template
        .pieces
        .iter()
        .find(|p| Some(&p.id) == selected.as_ref());
    page.pair(
        ui,
        out,
        |ui, page, out| {
            kit::group(ui, "Pieces", |ui| pieces(ui, page, settings, template, out));
        },
        |ui, page, out| {
            if let Some(piece) = piece {
                selected_piece(ui, page, settings, template, piece, out);
            }
        },
    );
    if let Some(piece) = piece
        && let PieceKind::Text(text) = &piece.kind
    {
        let mut next = text.clone();
        layout_box::show(ui, page, &mut next);
        if &next != text {
            let piece = Piece {
                kind: PieceKind::Text(next),
                ..piece.clone()
            };
            edit(page, template, TemplateEdit::UpdatePiece(piece), out);
        }
    }
    small_windows(ui, page, template, out);
    // Last: the list of art scrolls by itself.
    layout_canvas::follow_down(ui, page.layout.drag.as_ref());
}

fn top(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    template: &Template,
    out: &mut Vec<Request>,
) {
    kit::group(ui, "Start screen", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Template");
            ui.strong(&template.name);
            let whose = if screen::is_builtin(template) {
                "built in: your first change makes a copy"
            } else {
                "yours"
            };
            ui.label(egui::RichText::new(whose).color(kit::DIM));
        });
        let mut on = settings.start_screen;
        if kit::switch(ui, &mut on, "Show the start screen in the first view") {
            out.push(Request::Apply(Change::SetStartScreen(on)));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Preview as");
            for (i, (columns, size)) in PREVIEWS.iter().enumerate() {
                let label = format!("{size} ({columns})");
                if kit::choice(ui, page.layout.preview == i, &label).clicked() {
                    page.layout.preview = i;
                    page.layout.drag = None;
                }
            }
        });
    });
}

fn new_id(template: &Template) -> PieceId {
    (1..)
        .map(|n| PieceId::new(format!("piece-{n}")))
        .find(|id| !template.pieces.iter().any(|p| &p.id == id))
        .unwrap_or_else(|| PieceId::new("piece"))
}

/// The first free row under every piece of the wide window.
fn below(settings: &Settings, template: &Template) -> u16 {
    screen::placements(template, settings, PREVIEWS[0].0)
        .iter()
        .map(|p| p.rect.origin.row + p.rect.size.rows)
        .max()
        .map_or(0, |bottom| (bottom + 1).min(MAX_PIECE_Y))
}

fn new_box() -> PieceKind {
    PieceKind::Text(TextBox {
        title: "New box".into(),
        border: LineStyle::Thin,
        lines: vec![BoxLine {
            label: String::new(),
            value: LineValue::Text("Your text here".into()),
        }],
        ..TextBox::default()
    })
}

fn pieces(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    template: &Template,
    out: &mut Vec<Request>,
) {
    let count = template.pieces.len();
    let room = count < MAX_PIECES;
    let mut change = None;
    for (i, piece) in template.pieces.iter().enumerate() {
        let called = name(template, piece);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().button_padding.x = 6.0;
            let picked = page.layout.selected.as_ref() == Some(&piece.id);
            let hidden = if piece.visible { "" } else { " (hidden)" };
            // What is left of the row after the four buttons beside the name.
            let wide = (ui.available_width() - 3.0 * 28.0 - 56.0).max(60.0);
            let mut button = egui::Button::new(format!("{called}{hidden}"))
                .selected(picked)
                .truncate()
                .min_size(egui::vec2(wide, 24.0));
            if picked {
                button = button.stroke(egui::Stroke::new(1.0, kit::TEXT));
            }
            let response = ui.add_sized([wide, 24.0], button);
            kit::ring(ui, &response);
            if response.clicked() {
                page.layout.selected = Some(piece.id.clone());
            }
            let small = |ui: &mut Ui, on: bool, sign: &str, what: &str| {
                let response = kit::button_if(ui, on, sign);
                let label = format!("{what} {called}");
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &label));
                response.on_hover_text(label.clone()).clicked()
            };
            let order = |to| Some(TemplateEdit::ReorderPiece(piece.id.clone(), to));
            if small(ui, i > 0, "↑", "Move up") {
                change = order(i - 1);
            }
            if small(ui, i + 1 < count, "↓", "Move down") {
                change = order(i + 1);
            }
            if small(ui, room, "Copy", "Copy") {
                let copy = Piece {
                    id: new_id(template),
                    x: (piece.x + 2).min(MAX_PIECE_X),
                    y: below(settings, template),
                    ..piece.clone()
                };
                page.layout.selected = Some(copy.id.clone());
                change = Some(TemplateEdit::AddPiece(copy));
            }
            if small(ui, true, "×", "Remove") {
                change = Some(TemplateEdit::RemovePiece(piece.id.clone()));
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        let art = PieceKind::Art {
            source: ArtSource::Theme,
            charset: Charset::Ascii,
            color: ArtColor::Theme,
        };
        for (label, kind, width) in [("Add a text box", new_box(), 46), ("Add art", art, 36)] {
            if kit::button_if(ui, room, label).clicked() {
                let piece = Piece {
                    id: new_id(template),
                    visible: true,
                    x: 2,
                    y: below(settings, template),
                    width,
                    height: 0,
                    kind,
                };
                page.layout.selected = Some(piece.id.clone());
                change = Some(TemplateEdit::AddPiece(piece));
            }
        }
    });
    kit::hint(ui, "The order is also the stacking order on small windows.");
    if let Some(change) = change {
        edit(page, template, change, out);
    }
}

fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
    on: bool,
) {
    let name = ui.label(label);
    let field = DragValue::new(value).range(range).speed(0.2);
    let response = ui.add_enabled(on, field).labelled_by(name.id);
    kit::ring(ui, &response);
}

fn selected_piece(
    ui: &mut Ui,
    page: &mut SettingsUi,
    settings: &Settings,
    template: &Template,
    piece: &Piece,
    out: &mut Vec<Request>,
) {
    let mut next = piece.clone();
    kit::group(ui, &format!("\"{}\"", name(template, piece)), |ui| {
        kit::switch(ui, &mut next.visible, "Show");
        let art = matches!(piece.kind, PieceKind::Art { .. });
        ui.horizontal_wrapped(|ui| {
            number(ui, "Column", &mut next.x, 0..=MAX_PIECE_X, true);
            number(ui, "Row", &mut next.y, 0..=MAX_PIECE_Y, true);
        });
        ui.horizontal_wrapped(|ui| {
            number(
                ui,
                "Width",
                &mut next.width,
                if art { 1 } else { 10 }..=MAX_PIECE_WIDTH,
                !art,
            );
            let height = if art { "Height" } else { "Min height" };
            number(ui, height, &mut next.height, 0..=MAX_PIECE_HEIGHT, !art);
        });
        match &mut next.kind {
            PieceKind::Art { source, color, .. } => {
                if let Some(art) = screen::art_of(settings, source) {
                    let sizes = layout_art::sizes(settings, art);
                    if sizes.len() > 1 {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Size");
                            for each in sizes {
                                let label = format!("{}×{}", each.columns, each.rows);
                                if kit::choice(ui, each.id == art.id, &label).clicked()
                                    && each.id != art.id
                                {
                                    *source = ArtSource::Piece(each.id.clone());
                                }
                            }
                        });
                    }
                }
                kit::hint(
                    ui,
                    "Art is shown at the size it was drawn in, or a smaller one where the window \
                     is too narrow. Pick another piece or size to resize it.",
                );
                kit::row(ui, "Colour", |ui| art_color(ui, color));
                if let Some(picked) = layout_art::art_picker(ui, settings, source) {
                    *source = picked;
                }
            }
            PieceKind::Text(_) => kit::hint(
                ui,
                "Columns and rows are character cells. A box grows to fit its lines; min height \
                 is the least it takes.",
            ),
        }
    });
    // A piece of another size says so, for the boxes that touch it.
    if let PieceKind::Art { source, .. } = &next.kind
        && next.kind != piece.kind
        && let Some(art) = screen::art_of(settings, source)
    {
        (next.width, next.height) = (art.columns, art.rows);
    }
    if &next != piece {
        edit(page, template, TemplateEdit::UpdatePiece(next), out);
    }
}

fn art_color(ui: &mut Ui, color: &mut ArtColor) {
    let mut role = match color {
        ArtColor::Theme => None,
        ArtColor::Role(role) => Some(*role),
    };
    let all: Vec<_> = std::iter::once((None, "Its own"))
        .chain(window::ROLES.iter().map(|&(role, name)| (Some(role), name)))
        .collect();
    kit::select(ui, "Art colour", &mut role, &all);
    *color = role.map_or(ArtColor::Theme, ArtColor::Role);
}

fn small_windows(ui: &mut Ui, page: &mut SettingsUi, template: &Template, out: &mut Vec<Request>) {
    let mut next = template.layout;
    page.pair(
        ui,
        out,
        |ui, _, _| {
            kit::group(ui, "Window width", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [
                        (LayoutMode::Responsive, "Fill the window"),
                        (LayoutMode::MaxWidth, "Maximum width"),
                    ] {
                        if kit::choice(ui, next.mode == mode, label).clicked() {
                            next.mode = mode;
                        }
                    }
                });
                kit::row(ui, "Maximum", |ui| {
                    let slider = egui::Slider::new(
                        &mut next.max_width_px,
                        MIN_LAYOUT_WIDTH_PX..=MAX_LAYOUT_WIDTH_PX,
                    )
                    .step_by(20.0)
                    .suffix(" px");
                    let response = ui.add_enabled(next.mode == LayoutMode::MaxWidth, slider);
                    kit::ring(ui, &response);
                });
                kit::hint(
                    ui,
                    "With a maximum, the start screen is centred and never wider than it.",
                );
            });
        },
        |ui, _, _| {
            kit::group(ui, "Small windows", |ui| {
                kit::switch(
                    ui,
                    &mut next.stack_when_small,
                    "Stack art and text in one column",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("Align");
                    for (align, label) in
                        [(StackAlign::Center, "Centred"), (StackAlign::Left, "Left")]
                    {
                        if kit::choice(ui, next.stack_align == align, label).clicked() {
                            next.stack_align = align;
                        }
                    }
                });
                kit::hint(
                    ui,
                    &format!(
                        "A small window is narrower than {STACK_COLUMNS} columns. Pieces then \
                         follow the order of the list, one under the other."
                    ),
                );
            });
        },
    );
    if next != template.layout {
        edit(page, template, TemplateEdit::Layout(next), out);
    }
}
