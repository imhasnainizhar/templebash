//! The dark look of Settings and the few controls its sections share.

use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, Response, Role, Sense, Stroke,
    StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, pos2, vec2, widgets::text_edit::TextEditState,
};
use tb_core::color::Rgb;

use crate::scrollbar;

pub const BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
pub const TEXT: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe4);
pub const DIM: Color32 = Color32::from_rgb(0xa6, 0xa6, 0xa6);
pub const LINE: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x3a);
pub const EDGE: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x4a);
/// The border of buttons and fields: 3:1 or more against what is round it and inside it.
pub const CONTROL_EDGE: Color32 = Color32::from_rgb(0x70, 0x70, 0x70);
pub const WARN: Color32 = Color32::from_rgb(0xe0, 0xb0, 0x60);
const FIELD: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0e);
const CONTROL: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
const HOVER: Color32 = Color32::from_rgb(0x2d, 0x2d, 0x2d);
const PICKED: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
const FOCUS: Color32 = Color32::from_rgb(0xf0, 0xf0, 0xf0);

pub fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

/// The bundled terminal font, for samples of terminal text. The rest of Settings uses egui's own
/// proportional font.
const FONT: &[u8] = include_bytes!("../../tb-render/assets/JetBrainsMono-Regular.ttf");

/// egui takes on new fonts in its next pass, so the first frame is drawn twice.
fn load_font(ctx: &egui::Context) {
    let loaded = egui::Id::unique("settings font");
    if ctx.data(|d| d.get_temp::<bool>(loaded)).is_some() {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(loaded, true));
    let mut fonts = egui::FontDefinitions::default();
    let data = egui::FontData::from_static(FONT);
    fonts.font_data.insert("mono".into(), data.into());
    for (family, names) in &mut fonts.families {
        if *family == egui::FontFamily::Monospace {
            names.insert(0, "mono".into());
        } else {
            names.push("mono".into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.request_discard("settings font");
}

/// Dark in every theme (BH-set-01), square, thin borders.
pub fn apply_style(ctx: &egui::Context) {
    load_font(ctx);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily, TextStyle};
        for (text_style, size) in [
            (TextStyle::Body, 12.0),
            (TextStyle::Button, 12.0),
            (TextStyle::Small, 11.0),
            (TextStyle::Monospace, 12.0),
            (TextStyle::Heading, 13.0),
        ] {
            style
                .text_styles
                .insert(text_style, FontId::new(size, FontFamily::Proportional));
        }
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(10.0, 4.0);
        style.spacing.interact_size.y = 24.0;
        style.spacing.slider_width = 130.0;
        style.spacing.scroll = scrollbar::shape();

        let visuals = &mut style.visuals;
        visuals.override_text_color = None;
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.window_stroke = Stroke::new(1.0, EDGE);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.extreme_bg_color = FIELD;
        visuals.text_edit_bg_color = Some(FIELD);
        visuals.warn_fg_color = WARN;
        visuals.selection.bg_fill = PICKED;
        visuals.selection.stroke = Stroke::new(1.0, FOCUS);

        let widgets = &mut visuals.widgets;
        for (state, fill, edge) in [
            (&mut widgets.noninteractive, BG, LINE),
            (&mut widgets.inactive, CONTROL, CONTROL_EDGE),
            (&mut widgets.hovered, HOVER, Color32::from_gray(0x9a)),
            (&mut widgets.active, PICKED, FOCUS),
            (&mut widgets.open, HOVER, Color32::from_gray(0x9a)),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, edge);
            state.corner_radius = CornerRadius::ZERO;
            state.fg_stroke.color = TEXT;
            state.expansion = 0.0;
        }
        widgets.noninteractive.fg_stroke.color = TEXT;
        // `bg_fill` is the slider's rail and thumb; buttons use `weak_bg_fill`.
        widgets.inactive.bg_fill = Color32::from_gray(0x70);
        widgets.hovered.bg_fill = Color32::from_gray(0xb8);
        widgets.active.bg_fill = FOCUS;
    });
}

/// Where the control that just took the focus is, for [`sideways`].
fn gained() -> egui::Id {
    egui::Id::unique("settings gained focus")
}

/// A part that scrolls sideways. egui's swallows the request to scroll up or down to a control
/// inside it, so that the keyboard would be left out of view: it is asked again outside.
pub fn sideways(ui: &mut Ui, salt: &str, contents: impl FnOnce(&mut Ui)) {
    ui.data_mut(|d| d.remove_temp::<Option<Rect>>(gained()));
    scrollbar::show(ui, egui::ScrollArea::horizontal().id_salt(salt), contents);
    let taken = ui.data_mut(|d| d.remove_temp::<Option<Rect>>(gained()));
    // Not for the pointer: the page must not move under it.
    let pointer = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    if let Some(rect) = taken.flatten().filter(|_| !pointer) {
        // Clear of the bar of the sideways part, which stands at the foot of what is in sight.
        let bar = scrollbar::shape().allocated_width();
        ui.scroll_to_rect(rect.expand2(vec2(0.0, bar)), None);
    }
}

/// How far a ring reaches past its control.
pub const RING_REACH: f32 = 4.0;

/// The ring round the control that has the keyboard. A control reached with Tab is scrolled into
/// view.
pub fn ring(ui: &Ui, response: &Response) {
    ring_in(ui, response, FOCUS);
}

/// [`ring`] in another colour, for a control on a background that is not Settings' own.
pub fn ring_in(ui: &Ui, response: &Response, ink: Color32) {
    if response.gained_focus() {
        response.scroll_to_me(None);
        ui.data_mut(|d| d.insert_temp(gained(), Some(response.rect)));
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            0.0,
            Stroke::new(2.0, ink),
            StrokeKind::Outside,
        );
    }
}

pub fn button(ui: &mut Ui, label: &str) -> Response {
    let response = ui.button(label);
    ring(ui, &response);
    response
}

/// In a row that goes left to right, leaves room so that the buttons with these labels, added
/// next, end at its right. A row that goes right to left would have Tab go along it backwards.
pub fn push_right(ui: &mut Ui, labels: &[&str]) {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = |label: &&str| {
        let text = ui
            .painter()
            .layout_no_wrap((*label).to_owned(), font.clone(), TEXT);
        text.size().x + 2.0 * ui.spacing().button_padding.x
    };
    let gaps = ui.spacing().item_spacing.x * labels.len().saturating_sub(1) as f32;
    let all = labels.iter().map(width).sum::<f32>() + gaps;
    ui.add_space((ui.available_width() - all).max(0.0));
}

/// A button that may be off.
pub fn button_if(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    let response = ui.add_enabled(enabled, egui::Button::new(label));
    ring(ui, &response);
    response
}

/// One of a few choices. The chosen one is lit.
pub fn choice(ui: &mut Ui, picked: bool, label: &str) -> Response {
    let mut button = egui::Button::new(label).selected(picked);
    if picked {
        button = button.stroke(Stroke::new(1.0, TEXT));
    }
    let response = ui.add(button);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, picked, label));
    ring(ui, &response);
    response
}

/// A drop-down list of named values.
pub fn select<T: Copy + PartialEq>(ui: &mut Ui, name: &str, value: &mut T, all: &[(T, &str)]) {
    let shown = all.iter().find(|(v, _)| v == value).map_or("", |(_, n)| n);
    let usual = ui.visuals().clone();
    let list = egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .width(120.0)
        .popup_style(scrollbar::popup(ui.ctx()))
        .show_ui(ui, |ui| {
            *ui.visuals_mut() = usual;
            for (each, label) in all {
                let response = ui.selectable_value(value, *each, *label);
                ring(ui, &response);
            }
        });
    ring(ui, &list.response);
}

/// A square on and off switch with its label. True when it was flipped.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    let font = FontId::proportional(12.0);
    let wrap = (ui.available_width() - 41.0).max(40.0);
    let text = ui.painter().layout(label.to_owned(), font, TEXT, wrap);
    let size = vec2(41.0 + text.size().x, text.size().y.max(20.0));
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    let flipped = response.clicked();
    if flipped {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, label));
    let track = Rect::from_min_size(pos2(rect.left(), rect.center().y - 8.5), vec2(32.0, 17.0));
    let painter = ui.painter();
    painter.rect(
        track,
        0.0,
        if *on { Color32::from_gray(0x33) } else { FIELD },
        Stroke::new(1.0, Color32::from_gray(if *on { 0xd8 } else { 0x7a })),
        StrokeKind::Inside,
    );
    let knob = vec2(if *on { 18.0 } else { 3.0 }, 3.0);
    painter.rect_filled(
        Rect::from_min_size(track.min + knob, Vec2::splat(11.0)),
        0.0,
        Color32::from_gray(if *on { 0xf4 } else { 0x9a }),
    );
    painter.galley(
        pos2(track.right() + 9.0, rect.center().y - text.size().y / 2.0),
        text,
        TEXT,
    );
    ring(ui, &response);
    flipped
}

/// A grid box: a thin border with its title set into the top line.
pub fn group(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    let frame = Frame::new()
        .stroke(Stroke::new(1.0, LINE))
        .inner_margin(Margin {
            left: 12,
            right: 12,
            top: 16,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), FontId::proportional(11.5), DIM);
    let at = frame.response.rect.left_top() + vec2(16.0, -galley.size().y / 2.0);
    let behind = Rect::from_min_size(at - vec2(6.0, 0.0), galley.size() + vec2(12.0, 0.0));
    ui.painter().rect_filled(behind, 0.0, BG);
    ui.painter().galley(at, galley, DIM);
    ui.add_space(4.0);
}

fn note(ui: &mut Ui, text: &str, color: Color32) {
    let text = egui::RichText::new(text).small().color(color);
    // A column justifies its text; a plain layout inside it does not.
    ui.vertical(|ui| ui.add(egui::Label::new(text).wrap()));
}

pub fn hint(ui: &mut Ui, text: &str) {
    note(ui, text, DIM);
}

pub fn warning(ui: &mut Ui, text: &str) {
    note(ui, text, WARN);
}

/// The width of the label of a [`row`].
const LABEL: f32 = 104.0;

/// What a slider's value box and the gap before it take.
const SLIDER_VALUE: f32 = 64.0;

/// A label beside its control, or above it where there is no room.
pub fn row(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        // A wrapping row says its whole width, the label included.
        let width = ui.available_width() - LABEL - ui.spacing().item_spacing.x;
        let (rect, _) = ui.allocate_exact_size(vec2(LABEL, 24.0), Sense::hover());
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.0),
            TEXT,
        );
        // A slider and its value box do not wrap: in a narrow box the slider gives way.
        let room = (width - SLIDER_VALUE).max(40.0);
        let slider = &mut ui.spacing_mut().slider_width;
        *slider = slider.min(room);
        control(ui);
    });
}

/// The one text field being typed in keeps its own text until the focus leaves it, so that half a
/// colour or a trailing space is not overwritten by what was saved.
#[derive(Debug, Default)]
pub struct Typing(Option<(egui::Id, String, bool)>);

impl Typing {
    /// A field that shows `current`. The new text when it was edited in this frame.
    pub fn field(&mut self, ui: &mut Ui, name: &str, current: &str, width: f32) -> Option<String> {
        self.hinted_field(ui, name, "", current, width)
    }

    /// A [`Self::field`] that shows `hint` while it is empty. An empty `hint` shows nothing.
    pub fn hinted_field(
        &mut self,
        ui: &mut Ui,
        name: &str,
        hint: &str,
        current: &str,
        width: f32,
    ) -> Option<String> {
        let id = egui::Id::unique(("settings field", name));
        let mut text = match &self.0 {
            Some((of, text, _)) if *of == id => text.clone(),
            _ => current.to_owned(),
        };
        let mut edit = TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(width)
            .margin(Margin::symmetric(7, 4));
        if !hint.is_empty() {
            edit = edit.hint_text(hint);
        }
        let response = ui.add(edit);
        // The field of this name is shown for every box, size and template. What was typed there
        // before the focus came is not this one's to undo (BR-start-13).
        if response.gained_focus()
            && let Some(mut state) = TextEditState::load(ui.ctx(), id)
        {
            state.clear_undoer();
            state.store(ui.ctx(), id);
        }
        response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
        ring(ui, &response);
        if response.has_focus() {
            let used = matches!(&self.0, Some((of, _, true)) if *of == id);
            self.0 = Some((id, text.clone(), used));
        } else if self.0.as_ref().is_some_and(|(of, ..)| *of == id) {
            self.0 = None;
        }
        response.changed().then_some(text)
    }

    /// True for the first value used of the typing that is going on.
    pub fn first_use(&mut self) -> bool {
        self.0
            .as_mut()
            .is_none_or(|(.., used)| !std::mem::replace(used, true))
    }
}
