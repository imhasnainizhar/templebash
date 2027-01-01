//! Layout: the pieces of the start screen, where they are and what they hold (BH-set-03, 04).

use egui::{DragValue, Ui};
use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::geom::GridSize;
use tb_core::id::PieceId;
use tb_core::settings::{MAX_NARROWEST_BOX, MIN_NARROWEST_BOX, Settings};
use tb_core::template::{
    Anchor, ArtColor, ArtSize, ArtSource, BoxLine, Charset, Crop, LayoutMode, LineStyle, LineValue,
    MAX_LAYOUT_WIDTH_PX, MAX_PIECE_HEIGHT, MAX_PIECE_WIDTH, MAX_PIECE_X, MAX_PIECE_Y, MAX_PIECES,
    MIN_LAYOUT_WIDTH_PX, Piece, PieceKind, STACK_COLUMNS, SizeClass, StackAlign, Template, TextBox,
    WideArt,
};

use crate::art_filter::Filter;
use crate::layout_canvas::{self, name};
use crate::{
    Request, SettingsUi, kit, layout_art, layout_box, layout_screen as screen, layout_view, window,
};

/// The sizes of a template, each edited by itself (BR-start-13).
pub(crate) const SIZES: [(SizeClass, &str); 4] = [
    (SizeClass::Large, "Large"),
    (SizeClass::Wide, "Wide"),
    (SizeClass::Medium, "Medium"),
    (SizeClass::Small, "Small"),
];

/// What the section keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    selected: Option<PieceId>,
    /// The size that was chosen. Until then, the one Layout opened on.
    size: Option<SizeClass>,
    pub(crate) drag: Option<layout_canvas::Drag>,
    /// The canvas crops the picked picture.
    cropping: bool,
    /// "As in this window" is shown in place of the canvas.
    as_window: bool,
    /// What the list of art is narrowed to.
    filter: Filter,
}

impl State {
    /// The size that is edited.
    pub(crate) fn size(&self) -> SizeClass {
        self.size.unwrap_or(SizeClass::Wide)
    }

    /// The size that is edited, also before Layout was shown: then the one it will open on.
    pub(crate) fn size_in(&self, view: Option<GridSize>) -> SizeClass {
        self.size.unwrap_or_else(|| opening(view))
    }
}

/// The size to start on: a large window shows the large size, so that one, else the wide one
/// (BH-set-04).
pub(crate) fn opening(view: Option<GridSize>) -> SizeClass {
    if view.is_some_and(|view| SizeClass::of(view.cols) == SizeClass::Large) {
        SizeClass::Large
    } else {
        SizeClass::Wide
    }
}

/// Said when a built-in template is edited (BR-set-05).
pub const COPIED: &str = "Built-in templates never change: your change was made to a copy.";

/// Asks for one edit of the size of `template` that is shown.
fn edit(page: &mut SettingsUi, template: &Template, edit: SizeEdit, out: &mut Vec<Request>) {
    let edit = TemplateEdit::At(page.layout.size(), edit);
    apply(page, template, edit, out);
}

/// Asks for one edit of `template`. Only one in a frame: a second edit of a built-in would make a
/// second copy.
pub(crate) fn apply(
    page: &mut SettingsUi,
    template: &Template,
    edit: TemplateEdit,
    out: &mut Vec<Request>,
) {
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
    page.layout.size.get_or_insert(opening(page.view));
    let whole = screen::current(settings);
    top(ui, page, settings, whole, out);
    let size = page.layout.size();
    let shown = screen::sized(whole, size, settings);
    let template = &shown;
    let there = |id: &PieceId| template.pieces.iter().any(|p| &p.id == id);
    if !page.layout.selected.as_ref().is_some_and(there) {
        page.layout.selected = template.pieces.first().map(|p| p.id.clone());
    }
    let columns = size.design_columns();
    let window = page.as_in_view().filter(|_| page.layout.as_window);
    kit::group(ui, "Layout", |ui| {
        if let Some((view, as_in)) = window {
            layout_view::show(ui, settings, whole, view, as_in);
            return;
        }
        let state = &mut page.layout;
        let change = layout_canvas::show(
            ui,
            &mut state.selected,
            &mut state.drag,
            settings,
            template,
            columns,
            state.cropping,
        );
        if let Some(change) = change {
            edit(page, template, change, out);
        }
        let stacked = screen::area(template, settings, columns).stacked;
        let selected = page.layout.selected.as_ref();
        let mut art = template.pieces.iter().filter(|p| Some(&p.id) == selected);
        let picture = art.any(|p| matches!(p.kind, PieceKind::Art { .. }));
        if picture {
            kit::switch(ui, &mut page.layout.cropping, "Crop the picture");
        }
        let crops = picture && page.layout.cropping;
        kit::hint(
            ui,
            if crops {
                "Cropping: drag an edge or corner of the picture to cut it, drag the picture to \
                 choose the part that shows. With the keyboard: arrows move the picture, Shift and \
                 arrows its right and bottom edge."
            } else if stacked {
                "The pieces are in one column, in the order of the list below, so moving is off. \
                 A picture can still be resized and cropped."
            } else {
                "Drag a piece to move it, drag an edge or corner to resize it; a picture keeps its \
                 proportions at a corner unless Shift is held. With the keyboard: Tab to a piece, \
                 arrows move it, Shift and arrows resize it, Delete removes it. The number fields \
                 below do the same."
            },
        );
    });
    // Under the view of the window, which only shows, nothing edits a piece.
    let edits = window.is_none();
    let selected = page.layout.selected.clone();
    let piece = template
        .pieces
        .iter()
        .find(|p| Some(&p.id) == selected.as_ref());
    ui.add_enabled_ui(edits, |ui| {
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
                edit(page, template, SizeEdit::UpdatePiece(piece), out);
            }
        }
    });
    small_windows(ui, page, template, out);
    // Under the rest: a control above the canvas would move it.
    narrow_windows(ui, settings, out);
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
        let mut keeps = settings.clear_keeps_start_screen;
        if kit::switch(
            ui,
            &mut keeps,
            "Keep the start screen when the screen is cleared",
        ) {
            out.push(Request::Apply(Change::SetClearKeepsStartScreen(keeps)));
        }
        let mut hides = settings.hide_startup_output;
        if kit::switch(ui, &mut hides, "Hide what shell files print at the start") {
            out.push(Request::Apply(Change::SetHideStartupOutput(hides)));
        }
        let mut moving = settings.start_motion;
        if kit::switch(ui, &mut moving, "Let moving text art move") {
            out.push(Request::Apply(Change::SetStartMotion(moving)));
        }
        let reduced = page.environment.reduced_motion && settings.cursor.respect_reduced_motion;
        if moving && reduced {
            kit::hint(ui, "Your system asks for less motion, so it stands still.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Size");
            for (size, label) in SIZES {
                let label = format!("{label} ({})", size.design_columns());
                if kit::choice(ui, page.layout.size() == size, &label).clicked() {
                    page.layout.size = Some(size);
                    page.layout.as_window = false;
                    page.layout.drag = None;
                }
            }
            let known = page.as_in_view().is_some();
            ui.add_enabled_ui(known, |ui| {
                let on = known && page.layout.as_window;
                let choice = kit::choice(ui, on, "As in this window");
                let choice = choice.on_disabled_hover_text("The size of the window is not known.");
                if choice.clicked() {
                    page.layout.as_window = !on;
                    page.layout.drag = None;
                }
            });
        });
        let size = page.layout.size();
        if size == SizeClass::Wide {
            kit::hint(
                ui,
                "Large, Medium and Small follow this size until you edit them.",
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if template.at(size).automatic {
                ui.strong("Automatic");
                let follows = if size == SizeClass::Large {
                    "follows the Wide size, with larger pictures"
                } else {
                    "follows the Wide size"
                };
                ui.label(egui::RichText::new(follows).color(kit::DIM));
            } else {
                ui.strong("Edited");
                if kit::button_if(ui, true, "Reset this size").clicked() {
                    page.layout.drag = None;
                    apply(page, template, TemplateEdit::ResetSize(size), out);
                }
            }
        });
    });
}

/// What a narrow window does, for every template.
fn narrow_windows(ui: &mut Ui, settings: &Settings, out: &mut Vec<Request>) {
    kit::group(ui, "Narrow windows", |ui| {
        let mut narrowest = settings.narrowest_box;
        kit::row(ui, "Narrowest text box", |ui| {
            let range = MIN_NARROWEST_BOX..=MAX_NARROWEST_BOX;
            let slider = egui::Slider::new(&mut narrowest, range).suffix(" columns");
            let response = ui.add(slider);
            kit::ring(ui, &response);
        });
        kit::hint(
            ui,
            "For every template: a text box that would get less moves to a new row.",
        );
        if narrowest != settings.narrowest_box {
            out.push(Request::Apply(Change::SetNarrowestBox(narrowest)));
        }
    });
}

/// An id that no size of `template` has.
pub(crate) fn new_id(template: &Template) -> PieceId {
    let own = template.own_sizes();
    let taken: Vec<&Piece> = own
        .flat_map(|own| &own.pieces)
        .chain(&template.pieces)
        .collect();
    (1..)
        .map(|n| PieceId::new(format!("piece-{n}")))
        .find(|id| !taken.iter().any(|p| &p.id == id))
        .unwrap_or_else(|| PieceId::new("piece"))
}

/// The first free row under every piece, in a window `columns` wide.
pub(crate) fn below(settings: &Settings, template: &Template, columns: u16) -> u16 {
    screen::placements(template, settings, columns)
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
    let columns = page.layout.size().design_columns();
    let whole = screen::current(settings);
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
            let order = |to| Some(SizeEdit::ReorderPiece(piece.id.clone(), to));
            if small(ui, i > 0, "↑", "Move up") {
                change = order(i - 1);
            }
            if small(ui, i + 1 < count, "↓", "Move down") {
                change = order(i + 1);
            }
            if small(ui, room, "Copy", "Copy") {
                let copy = Piece {
                    id: new_id(whole),
                    x: (piece.x + 2).min(MAX_PIECE_X),
                    y: below(settings, template, columns),
                    ..piece.clone()
                };
                page.layout.selected = Some(copy.id.clone());
                change = Some(SizeEdit::AddPiece(copy));
            }
            if small(ui, true, "×", "Remove") {
                change = Some(SizeEdit::RemovePiece(piece.id.clone()));
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        let art = PieceKind::Art {
            source: ArtSource::Theme,
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
            size: None,
            frame: None,
            widest: None,
        };
        for (label, kind, width) in [("Add a text box", new_box(), 46), ("Add art", art, 36)] {
            if kit::button_if(ui, room, label).clicked() {
                let piece = Piece {
                    id: new_id(whole),
                    visible: true,
                    x: 2,
                    y: below(settings, template, columns),
                    width: width.min(columns - 4),
                    height: 0,
                    kind,
                };
                page.layout.selected = Some(piece.id.clone());
                change = Some(SizeEdit::AddPiece(piece));
            }
        }
    });
    kit::hint(ui, "The order is also the stacking order on small windows.");
    if let Some(change) = change {
        edit(page, template, change, out);
    }
}

pub fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
    on: bool,
) {
    let name = ui.label(label);
    // A hidden piece of a narrow size can be under the range: looking at it must not edit it.
    let field = DragValue::new(value)
        .range(range)
        .clamp_existing_to_range(false)
        // Half a number is raised to the least one, and the field takes that in place of the text.
        .update_while_editing(false)
        .speed(0.2);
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
    // The part of the picture that shows, at the size it is drawn at.
    let part = |kind: &PieceKind| match kind {
        PieceKind::Art {
            source, crop, size, ..
        } => layout_canvas::cells(settings, source, *size).map(|(_, at)| crop.of(at)),
        PieceKind::Text(_) => None,
    };
    kit::group(ui, &format!("\"{}\"", name(template, piece)), |ui| {
        kit::switch(ui, &mut next.visible, "Show");
        let art = matches!(piece.kind, PieceKind::Art { .. });
        ui.horizontal_wrapped(|ui| {
            number(ui, "Column", &mut next.x, 0..=MAX_PIECE_X, true);
            number(ui, "Row", &mut next.y, 0..=MAX_PIECE_Y, true);
        });
        ui.horizontal_wrapped(|ui| {
            let Some(shown) = part(&next.kind) else {
                let width = &mut next.width;
                number(ui, "Width", width, 10..=MAX_PIECE_WIDTH, !art);
                number(
                    ui,
                    "Min height",
                    &mut next.height,
                    0..=MAX_PIECE_HEIGHT,
                    !art,
                );
                return;
            };
            // The numbers are those of the piece: the frame is in them.
            let mut wanted = next.kind.outer(shown);
            let was = wanted;
            let least = next
                .kind
                .outer(GridSize::new(ArtSize::MIN_COLUMNS, ArtSize::MIN_ROWS));
            let columns = least.cols..=MAX_PIECE_WIDTH;
            number(ui, "Width", &mut wanted.cols, columns, true);
            let rows = least.rows..=MAX_PIECE_HEIGHT;
            number(ui, "Height", &mut wanted.rows, rows, true);
            if wanted != was {
                let inner = next.kind.inner(wanted);
                layout_canvas::resize(settings, &mut next.kind, shown, inner);
            }
        });
        let wide = part(&next.kind).map_or(piece.width, |shown| next.kind.outer(shown).cols);
        match &mut next.kind {
            PieceKind::Art {
                source,
                color,
                crop,
                size,
                frame,
                widest,
                ..
            } => {
                if let Some((own, at)) = layout_canvas::cells(settings, source, *size) {
                    let resized = size.is_some();
                    if kit::button_if(ui, resized, "Original size").clicked() {
                        *crop = crop.scaled(at, own);
                        *size = None;
                    }
                }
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
                                    // From the cells of the size that was chosen.
                                    let at = size.map_or(art.cells(), ArtSize::cells);
                                    *crop = crop.scaled(at, art.cells());
                                    *size = None;
                                    *crop = art.crop_in(*crop, each);
                                    *source = ArtSource::Piece(each.id.clone());
                                }
                            }
                        });
                    }
                }
                kit::hint(
                    ui,
                    "A picture of your own size shrinks in proportion where the window is too \
                     small. Art you have not resized gives way to a smaller drawing.",
                );
                if let Some((_, at)) = layout_canvas::cells(settings, source, *size) {
                    crop_fields(ui, crop, at);
                }
                kit::row(ui, "Colour", |ui| art_color(ui, color));
                layout_art::frame_fields(ui, page, frame);
                layout_art::widest_fields(ui, widest, wide);
                let filter = &mut page.layout.filter;
                let typing = &mut page.typing;
                if let Some(picked) = layout_art::art_picker(ui, settings, source, filter, typing) {
                    *source = picked;
                    *crop = Crop::default();
                    *size = None;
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
    if next.kind != piece.kind
        && let Some(part) = part(&next.kind)
    {
        let size = next.kind.outer(part);
        (next.width, next.height) = (size.cols, size.rows);
    }
    if &next != piece {
        edit(page, template, SizeEdit::UpdatePiece(next), out);
    }
}

/// What is cut off each side of a picture of `size`.
fn crop_fields(ui: &mut Ui, crop: &mut Crop, size: GridSize) {
    let was = crop.within(size);
    let mut next = was;
    // One cell always stays.
    let across = size.cols.saturating_sub(1);
    let down = size.rows.saturating_sub(1);
    ui.horizontal_wrapped(|ui| {
        number(
            ui,
            "Crop left",
            &mut next.left,
            0..=across - was.right,
            true,
        );
        number(
            ui,
            "Crop right",
            &mut next.right,
            0..=across - was.left,
            true,
        );
    });
    ui.horizontal_wrapped(|ui| {
        number(ui, "Crop top", &mut next.top, 0..=down - was.bottom, true);
        number(
            ui,
            "Crop bottom",
            &mut next.bottom,
            0..=down - was.top,
            true,
        );
        if kit::button_if(ui, !was.is_none(), "Show the whole picture").clicked() {
            next = Crop::default();
        }
    });
    if next != was {
        *crop = next;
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
    let own_size = page.layout.size() != SizeClass::Wide;
    page.pair(
        ui,
        out,
        |ui, _, _| {
            kit::group(ui, "Window width", |ui| {
                ui.horizontal_wrapped(|ui| {
                    let modes = [
                        (LayoutMode::Responsive, "Fill the window"),
                        (LayoutMode::MaxWidth, "Maximum width"),
                        (LayoutMode::Stacked, "One column"),
                    ];
                    // The wide size stacks by the switch under "Small windows".
                    for (mode, label) in modes.into_iter().take(2 + usize::from(own_size)) {
                        if kit::choice(ui, next.mode == mode, label).clicked() {
                            next.mode = mode;
                        }
                    }
                });
                kit::row(ui, "In a wide window", |ui| {
                    let anchors = [
                        (Anchor::Left, "At the left"),
                        (Anchor::Center, "In the middle"),
                        (Anchor::Spread, "Spread out"),
                    ];
                    for (anchor, label) in anchors {
                        if kit::choice(ui, next.anchor == anchor, label).clicked() {
                            next.anchor = anchor;
                        }
                    }
                });
                let filled = next.mode == LayoutMode::Responsive;
                kit::row(ui, "Pictures too tall", |ui| {
                    ui.add_enabled_ui(filled, |ui| {
                        let ways = [
                            (WideArt::Crop, "Crop to fill"),
                            (WideArt::Whole, "Never crop"),
                        ];
                        for (way, label) in ways {
                            if kit::choice(ui, next.wide_art == way, label).clicked() {
                                next.wide_art = way;
                            }
                        }
                    });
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
                    "In a window wider than this size, text boxes stay where you put them. With Fill \
                     the window, pictures grow up to the next piece or the edge: to the right, or to \
                     both sides in the middle and spread out. One that gets too tall is cropped, or \
                     stops growing. With a maximum, nothing grows.",
                );
            });
        },
        |ui, _, _| {
            let title = if own_size {
                "One column"
            } else {
                "Small windows"
            };
            kit::group(ui, title, |ui| {
                if !own_size {
                    kit::switch(
                        ui,
                        &mut next.stack_when_small,
                        "Stack art and text in one column",
                    );
                }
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
                let when = if own_size {
                    "In one column, pieces follow the order of the list.".to_owned()
                } else {
                    format!(
                        "A small window is narrower than {STACK_COLUMNS} columns. Pieces then \
                         follow the order of the list, one under the other."
                    )
                };
                kit::hint(ui, &when);
            });
        },
    );
    // One column goes the same way.
    if next.anchor != template.layout.anchor {
        match next.anchor {
            Anchor::Left => next.stack_align = StackAlign::Left,
            Anchor::Center => next.stack_align = StackAlign::Center,
            Anchor::Spread => {}
        }
    }
    if next != template.layout {
        edit(page, template, SizeEdit::Layout(next), out);
    }
}
