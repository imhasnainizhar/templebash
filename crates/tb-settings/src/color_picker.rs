//! The one picker for every free colour (BH-set-16): a swatch that opens it over the window.

use std::sync::{Mutex, PoisonError};

use egui::ecolor::{hsv_from_rgb, rgb_from_hsv};
use egui::{
    Color32, EventFilter, Id, Key, Margin, Mesh, Modifiers, Popup, PopupCloseBehavior, Pos2, Rect,
    Response, Role, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, pos2, vec2,
    widgets::text_edit::TextEditState,
};
use tb_core::color::Rgb;
use tb_core::theme::ThemeColors;

use crate::{kit, scrollbar};

/// The most colours kept as used last.
const RECENT: usize = 8;
/// The colours used last, the newest first, in every window for as long as the program runs.
static USED: Mutex<Vec<Rgb>> = Mutex::new(Vec::new());

/// The width of the picker where the window has room for it.
const WIDTH: f32 = 260.0;
/// What is left free between the picker and the edges of the window.
const EDGE: f32 = 4.0;
const HUE_WIDTH: f32 = 18.0;
/// The side of a small swatch.
const CHIP: f32 = 16.0;

/// A colour that was picked. `same_drag` is set for each after the first of one drag.
#[derive(Debug, Clone, Copy)]
pub struct Picked {
    pub rgb: Rgb,
    pub same_drag: bool,
}

#[derive(Debug, Default)]
pub struct State {
    open: Option<Open>,
    /// The Settings window, which the picker stays inside.
    pub window: Option<Rect>,
}

#[derive(Debug)]
struct Open {
    /// The swatch it belongs to.
    of: Id,
    /// Where that swatch was when it opened. The picker stays there while the page below moves.
    anchor: Rect,
    old: Rgb,
    /// The colour as it is now.
    last: Rgb,
    /// The colour the settings had in the last frame.
    seen: Rgb,
    hsv: Hsv,
    typed: Option<Typed>,
    /// The drag that is going on has picked a colour.
    dragged: bool,
    height: f32,
    drawn: bool,
}

/// What is in the hex field in place of the colour, and the colour from before it was typed.
#[derive(Debug, Clone)]
struct Typed {
    text: String,
    before: Rgb,
}

/// Hue, saturation and brightness, each from 0 to 1. A colour alone does not say the hue of a
/// gray, nor how strong a black is, so the picker keeps its own.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hsv {
    h: f32,
    s: f32,
    v: f32,
}

impl Hsv {
    fn of(rgb: Rgb) -> Self {
        let mut hsv = Self {
            h: 0.0,
            s: 0.0,
            v: 0.0,
        };
        hsv.follow(rgb);
        hsv
    }

    fn rgb(self) -> Rgb {
        let [r, g, b] = rgb_from_hsv((self.h, self.s, self.v)).map(|c| (c * 255.0).round() as u8);
        Rgb { r, g, b }
    }

    /// Moves to `rgb`, and keeps what `rgb` does not say.
    fn follow(&mut self, rgb: Rgb) {
        if self.rgb() == rgb {
            return;
        }
        let (h, s, v) = hsv_from_rgb([rgb.r, rgb.g, rgb.b].map(|c| f32::from(c) / 255.0));
        self.v = v;
        if v > 0.0 {
            self.s = s;
            if s > 0.0 {
                self.h = h;
            }
        }
    }
}

impl Open {
    fn new(of: Id, anchor: Rect, now: Rgb) -> Self {
        Self {
            of,
            anchor,
            old: now,
            last: now,
            seen: now,
            hsv: Hsv::of(now),
            typed: None,
            dragged: false,
            height: 0.0,
            drawn: true,
        }
    }

    /// A colour from the field or a swatch.
    fn set(&mut self, rgb: Rgb, out: &mut Option<Picked>) {
        self.hsv.follow(rgb);
        self.pick(rgb, false, out);
    }

    fn pick(&mut self, rgb: Rgb, from_pointer: bool, out: &mut Option<Picked>) {
        if rgb == self.last {
            return;
        }
        self.last = rgb;
        *out = Some(Picked {
            rgb,
            same_drag: from_pointer && self.dragged,
        });
        self.dragged |= from_pointer;
    }
}

impl State {
    /// Closes the picker and keeps its colour.
    pub fn finish(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        if open.last != open.old {
            let mut used = USED.lock().unwrap_or_else(PoisonError::into_inner);
            used.retain(|c| *c != open.last);
            used.insert(0, open.last);
            used.truncate(RECENT);
        }
    }

    /// To be called once a frame, after the page. A swatch that was not drawn has no picker.
    pub fn end_frame(&mut self) {
        match &mut self.open {
            Some(open) if open.drawn => open.drawn = false,
            _ => self.finish(),
        }
    }
}

/// A swatch of the colour `now` that opens the picker. What was picked in this frame.
pub fn swatch(
    ui: &mut Ui,
    state: &mut State,
    name: &str,
    now: Rgb,
    theme: &ThemeColors,
) -> Option<Picked> {
    let (rect, _) = ui.allocate_exact_size(vec2(32.0, 24.0), Sense::hover());
    // An id of its own: the page above may grow while the picker is open.
    let swatch = ui.interact(rect, Id::unique(("colour swatch", name)), Sense::click());
    swatch.widget_info(|| {
        WidgetInfo::labeled(Role::ColorWell, true, format!("{name} colour picker"))
    });
    paint_swatch(ui, rect, now);
    kit::ring(ui, &swatch);
    let popup_id = Popup::default_response_id(&swatch);
    if swatch.clicked() {
        let again = state.open.as_ref().is_some_and(|o| o.of == swatch.id);
        state.finish();
        if again {
            Popup::close_id(ui.ctx(), popup_id);
        } else {
            state.open = Some(Open::new(swatch.id, swatch.rect, now));
            Popup::open_id(ui.ctx(), popup_id);
        }
    }

    // A popup that is not shown closes by itself.
    let mut open = state.open.take_if(|o| o.of == swatch.id);
    let open_now = open.as_mut()?;
    if now != open_now.seen {
        open_now.seen = now;
        open_now.last = now;
        open_now.hsv.follow(now);
    }
    open_now.drawn = true;

    let window = state.window.unwrap_or_else(|| ui.ctx().content_rect());
    let width = WIDTH.min(window.width() - 2.0 * EDGE);
    let height = window.height() - 2.0 * EDGE;
    let at = place(
        window,
        open_now.anchor,
        vec2(width, open_now.height.min(height)),
    );

    let mut out = None;
    let mut escaped = false;
    let shown = Popup::from_response(&swatch)
        .open_memory(None)
        .at_position(at)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(egui::Frame::popup(ui.style()).inner_margin(Margin::same(4)))
        .show(|ui| {
            ui.set_width(width - 10.0);
            // The frame and its line take 10 of the height. A popup offers what it had the
            // frame before, so the height is asked for as the least too.
            let area = egui::ScrollArea::vertical()
                .id_salt("colour picker")
                .max_height(height - 10.0)
                .min_scrolled_height(height - 10.0)
                .auto_shrink([false, true]);
            scrollbar::show(ui, area, |ui| {
                egui::Frame::new()
                    .inner_margin(Margin::same(5))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let square = (height - 176.0).clamp(64.0, 128.0);
                        contents(ui, open_now, name, theme, square, &mut out);
                    });
            });
            escaped = ui.input(|i| i.key_pressed(Key::Escape));
        });
    if let Some(shown) = shown {
        open_now.height = shown.response.rect.height();
    }

    if escaped {
        swatch.request_focus();
        return (open_now.last != open_now.old).then_some(Picked {
            rgb: open_now.old,
            same_drag: false,
        });
    }
    state.open = open;
    if !Popup::is_id_open(ui.ctx(), popup_id) {
        state.finish();
    }
    out
}

/// Below the swatch, else above it, and inside the window in any case.
fn place(window: Rect, swatch: Rect, size: Vec2) -> Pos2 {
    let room = window.shrink(EDGE);
    let x = swatch.left().min(room.right() - size.x).max(room.left());
    let below = swatch.bottom() + EDGE;
    let above = swatch.top() - EDGE - size.y;
    let y = if below + size.y <= room.bottom() {
        below
    } else if above >= room.top() {
        above
    } else {
        (room.bottom() - size.y).max(room.top())
    };
    pos2(x, y)
}

fn contents(
    ui: &mut Ui,
    open: &mut Open,
    name: &str,
    theme: &ThemeColors,
    height: f32,
    out: &mut Option<Picked>,
) {
    let held = ui
        .horizontal(|ui| {
            let width = (ui.available_width() - HUE_WIDTH - 10.0).max(40.0);
            let square = square(ui, open, name, vec2(width, height), out);
            ui.add_space(2.0);
            let strip = strip(ui, open, name, height, out);
            square || strip
        })
        .inner;
    if !held {
        open.dragged = false;
    }

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let label = format!("Back to the old colour {}", open.old);
        if chip(ui, open.of.with("old"), vec2(34.0, 24.0), open.old, &label).clicked() {
            open.typed = None;
            open.set(open.old, out);
        }
        let (rect, new) = ui.allocate_exact_size(vec2(34.0, 24.0), Sense::hover());
        let label = format!("New colour {}", open.last);
        new.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
        paint_swatch(ui, rect, open.last);
        ui.add_space(10.0);
        hex(ui, open, name, out);
    });
    if open
        .typed
        .as_ref()
        .is_some_and(|t| parse(&t.text).is_none())
    {
        kit::warning(ui, "Not a hex colour. Use #rgb or #rrggbb.");
    }

    let mut colors = vec![
        theme.background,
        theme.text,
        theme.dim,
        theme.faint,
        theme.accent,
        theme.cursor,
        theme.selection,
    ];
    colors.extend(theme.ansi);
    let mut seen = Vec::new();
    colors.retain(|c| {
        let new = !seen.contains(c);
        seen.push(*c);
        new
    });
    chips(ui, open, "Theme colours", "Theme colour", &colors, out);
    let used = USED.lock().unwrap_or_else(PoisonError::into_inner).clone();
    chips(ui, open, "Used last", "Used colour", &used, out);
}

fn chips(
    ui: &mut Ui,
    open: &mut Open,
    title: &str,
    each: &str,
    colors: &[Rgb],
    out: &mut Option<Picked>,
) {
    kit::hint(ui, title);
    if colors.is_empty() {
        kit::hint(ui, "None yet.");
        return;
    }
    ui.scope(|ui| {
        // Set before the row is made: the row takes its height from them.
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        ui.spacing_mut().interact_size.y = CHIP;
        ui.horizontal_wrapped(|ui| {
            for (i, color) in colors.iter().enumerate() {
                let label = format!("{each} {color}");
                let id = open.of.with((each, i));
                if chip(ui, id, Vec2::splat(CHIP), *color, &label).clicked() {
                    open.typed = None;
                    open.set(*color, out);
                }
            }
        });
    });
}

fn chip(ui: &mut Ui, id: Id, size: Vec2, color: Rgb, label: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    paint_swatch(ui, rect, color);
    kit::ring(ui, &response);
    response.on_hover_text(color.to_string())
}

fn paint_swatch(ui: &Ui, rect: Rect, color: Rgb) {
    ui.painter().rect(
        rect,
        0.0,
        kit::color(color),
        Stroke::new(1.0, kit::CONTROL_EDGE),
        StrokeKind::Inside,
    );
}

/// Saturation across and brightness up. True while the pointer holds it.
fn square(ui: &mut Ui, open: &mut Open, name: &str, size: Vec2, out: &mut Option<Picked>) -> bool {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, open.of.with("square"), Sense::click_and_drag());
    let label = format!("{name}: saturation and brightness");
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, &label));
    if let Some(at) = pointer(&response) {
        open.typed = None;
        open.hsv.s = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        open.hsv.v = ((rect.bottom() - at.y) / rect.height()).clamp(0.0, 1.0);
        open.pick(open.hsv.rgb(), true, out);
    }
    let go = arrows(ui, &response) / 100.0;
    if go != Vec2::ZERO {
        open.typed = None;
        open.hsv.s = (open.hsv.s + go.x).clamp(0.0, 1.0);
        open.hsv.v = (open.hsv.v - go.y).clamp(0.0, 1.0);
        open.pick(open.hsv.rgb(), false, out);
    }
    let Hsv { h, s, v } = open.hsv;
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_value(format!(
            "saturation {:.0}%, brightness {:.0}%",
            s * 100.0,
            v * 100.0
        ));
    });

    // The colour is not straight across the square, so it is drawn in small cells.
    const CELLS: u32 = 16;
    let mut mesh = Mesh::default();
    for y in 0..=CELLS {
        for x in 0..=CELLS {
            let (across, down) = (x as f32 / CELLS as f32, y as f32 / CELLS as f32);
            let at = rect.min + rect.size() * vec2(across, down);
            let hsv = Hsv {
                h,
                s: across,
                v: 1.0 - down,
            };
            mesh.colored_vertex(at, kit::color(hsv.rgb()));
        }
    }
    for y in 0..CELLS {
        for x in 0..CELLS {
            let first = y * (CELLS + 1) + x;
            let below = first + CELLS + 1;
            mesh.add_triangle(first, first + 1, below);
            mesh.add_triangle(below, first + 1, below + 1);
        }
    }
    let painter = ui.painter();
    painter.add(Shape::mesh(mesh));
    outline(ui, rect);
    let at = rect.min + rect.size() * vec2(s, 1.0 - v);
    let painter = ui.painter();
    painter.circle_stroke(at, 6.0, Stroke::new(1.0, Color32::BLACK));
    painter.circle_stroke(at, 4.5, Stroke::new(2.0, Color32::WHITE));
    painter.circle_stroke(at, 3.0, Stroke::new(1.0, Color32::BLACK));
    kit::ring(ui, &response);
    response.is_pointer_button_down_on()
}

/// The hues from top to bottom. True while the pointer holds it.
fn strip(ui: &mut Ui, open: &mut Open, name: &str, height: f32, out: &mut Option<Picked>) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(HUE_WIDTH, height), Sense::hover());
    let response = ui.interact(rect, open.of.with("hue"), Sense::click_and_drag());
    if let Some(at) = pointer(&response) {
        open.typed = None;
        open.hsv.h = ((at.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        open.pick(open.hsv.rgb(), true, out);
    }
    let go = arrows(ui, &response);
    if go != Vec2::ZERO {
        open.typed = None;
        open.hsv.h = (open.hsv.h + (go.x + go.y) / 360.0).clamp(0.0, 1.0);
        open.pick(open.hsv.rgb(), false, out);
    }
    let degrees = f64::from((open.hsv.h * 360.0).round());
    let label = format!("{name}: hue");
    response.widget_info(|| WidgetInfo::slider(true, degrees, &label));

    // Between each two of these the colour is straight.
    const STOPS: u32 = 6;
    let mut mesh = Mesh::default();
    for i in 0..=STOPS {
        let down = i as f32 / STOPS as f32;
        let hue = Hsv {
            h: down,
            s: 1.0,
            v: 1.0,
        };
        let y = rect.top() + rect.height() * down;
        mesh.colored_vertex(pos2(rect.left(), y), kit::color(hue.rgb()));
        mesh.colored_vertex(pos2(rect.right(), y), kit::color(hue.rgb()));
    }
    for i in 0..STOPS {
        let first = 2 * i;
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first + 2, first + 1, first + 3);
    }
    ui.painter().add(Shape::mesh(mesh));
    outline(ui, rect);
    let y = rect.top() + rect.height() * open.hsv.h;
    let handle = Rect::from_center_size(pos2(rect.center().x, y), vec2(HUE_WIDTH + 4.0, 6.0));
    for (grow, width, ink) in [(1.0, 1.0, Color32::BLACK), (0.0, 2.0, Color32::WHITE)] {
        ui.painter().rect_stroke(
            handle.expand(grow),
            0.0,
            Stroke::new(width, ink),
            StrokeKind::Inside,
        );
    }
    kit::ring(ui, &response);
    response.is_pointer_button_down_on()
}

fn outline(ui: &Ui, rect: Rect) {
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, kit::CONTROL_EDGE),
        StrokeKind::Outside,
    );
}

/// Where the pointer picks in this frame.
fn pointer(response: &Response) -> Option<Pos2> {
    let picks =
        response.is_pointer_button_down_on() || response.drag_stopped() || response.clicked();
    response.interact_pointer_pos().filter(|_| picks)
}

/// The steps the arrows ask for, ten for each with Shift. The arrows then do not move the focus.
fn arrows(ui: &Ui, response: &Response) -> Vec2 {
    if !response.has_focus() {
        return Vec2::ZERO;
    }
    ui.memory_mut(|m| {
        let filter = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..EventFilter::default()
        };
        m.set_focus_lock_filter(response.id, filter);
    });
    ui.input_mut(|input| {
        let mut go = Vec2::ZERO;
        // Shift first: a pattern without it matches a key with it too.
        for (modifiers, size) in [(Modifiers::SHIFT, 10.0), (Modifiers::NONE, 1.0)] {
            for (key, way) in [
                (Key::ArrowLeft, vec2(-1.0, 0.0)),
                (Key::ArrowRight, vec2(1.0, 0.0)),
                (Key::ArrowUp, vec2(0.0, -1.0)),
                (Key::ArrowDown, vec2(0.0, 1.0)),
            ] {
                go += way * size * input.count_and_consume_key(modifiers, key) as f32;
            }
        }
        go
    })
}

fn parse(text: &str) -> Option<Rgb> {
    text.parse().ok()
}

/// The hex value. A whole colour applies as it is typed; anything else leaves the colour as it
/// was before the typing.
fn hex(ui: &mut Ui, open: &mut Open, name: &str, out: &mut Option<Picked>) {
    let id = open.of.with("hex");
    let mut text = match &open.typed {
        Some(typed) => typed.text.clone(),
        None => open.last.to_string(),
    };
    let width = (ui.available_width() - 16.0).clamp(40.0, 72.0);
    let response = ui.add(
        TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(width)
            .margin(Margin::symmetric(7, 4)),
    );
    if response.gained_focus()
        && let Some(mut state) = TextEditState::load(ui.ctx(), id)
    {
        state.clear_undoer();
        state.store(ui.ctx(), id);
    }
    let label = format!("{name} colour as hex");
    response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &label));
    if response.changed() {
        let before = open.typed.as_ref().map_or(open.last, |t| t.before);
        open.set(parse(&text).unwrap_or(before), out);
        open.typed = Some(Typed { text, before });
    }
    let wrong = open
        .typed
        .as_ref()
        .is_some_and(|t| parse(&t.text).is_none());
    if wrong {
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            0.0,
            Stroke::new(1.0, kit::WARN),
            StrokeKind::Outside,
        );
    } else if !response.has_focus() {
        open.typed = None;
    }
    kit::ring(ui, &response);
}
