//! Cursor: shape, blink, colour and how it moves.

use egui::{Color32, FontId, Frame, Margin, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use tb_core::change::{Change, ColorSlot};
use tb_core::settings::{CursorSettings, MAX_CURSOR_SPEED, MIN_CURSOR_SPEED, Settings};
use tb_core::theme::CursorShape;

use crate::kit::{self, color};
use crate::{Request, SettingsUi, themes};

const SHAPES: [(CursorShape, &str); 4] = [
    (CursorShape::Block, "Block"),
    (CursorShape::Bar, "Bar"),
    (CursorShape::Underline, "Underline"),
    (CursorShape::Slanted, "Slanted"),
];

pub fn show(ui: &mut Ui, page: &mut SettingsUi, settings: &Settings, out: &mut Vec<Request>) {
    let now = settings.cursor;
    let mut next = now;
    let theme = themes::current(settings);
    let reduced = page.environment.reduced_motion && now.respect_reduced_motion;
    page.pair(
        ui,
        out,
        |ui, page, out| {
            kit::group(ui, "Shape", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (shape, name) in SHAPES {
                        if kit::choice(ui, now.style.shape == shape, name).clicked() {
                            next.style.shape = shape;
                        }
                    }
                });
                preview(ui, theme, now, reduced);
            });
            kit::group(ui, "Colour", |ui| {
                themes::color_row(ui, page, theme, ColorSlot::Cursor, out);
                kit::hint(ui, "The cursor colour belongs to the theme.");
            });
        },
        |ui, page, _| {
            kit::group(ui, "Motion", |ui| {
                kit::switch(ui, &mut next.style.blink, "Blink");
                kit::switch(ui, &mut next.style.glide, "Smooth glide between positions");
                kit::switch(ui, &mut next.style.trail, "Trail behind the cursor");
                kit::row(ui, "Speed", |ui| {
                    let slider =
                        egui::Slider::new(&mut next.speed, MIN_CURSOR_SPEED..=MAX_CURSOR_SPEED)
                            .step_by(0.25)
                            .suffix("×");
                    let response = ui.add(slider);
                    kit::ring(ui, &response);
                });
            });
            kit::group(ui, "Reduced motion", |ui| {
                kit::switch(
                    ui,
                    &mut next.respect_reduced_motion,
                    "Follow my system setting",
                );
                kit::hint(
                    ui,
                    if page.environment.reduced_motion && next.respect_reduced_motion {
                        "Your system asks for less motion, so blink, glide and trail are paused. \
                         Your choices are kept."
                    } else {
                        "Blink, glide and trail stop when your system asks for less motion."
                    },
                );
            });
            kit::hint(ui, "The terminal behind this window uses the same cursor.");
        },
    );
    if next != now {
        out.push(Request::Apply(Change::SetCursor(next)));
    }
}

/// How long the preview cursor rests before it hops.
const REST: f64 = 1.6;

/// A prompt whose cursor moves between two places, so that glide and trail can be seen.
fn preview(ui: &mut Ui, theme: &tb_core::theme::Theme, set: CursorSettings, reduced: bool) {
    let c = theme.colors;
    let style = set.style;
    Frame::new()
        .fill(color(c.background))
        .stroke(Stroke::new(1.0, kit::LINE))
        .inner_margin(Margin::symmetric(10, 10))
        .show(ui, |ui| {
            let size = vec2(ui.available_width(), 20.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let text = ui.painter().layout_no_wrap(
                "~ $ ls -la ".to_owned(),
                FontId::monospace(14.0),
                color(c.text),
            );
            let cell = text.size().x / 11.0;
            let end = text.size().x;
            ui.painter().galley(rect.min, text, color(c.text));

            let time = ui.input(|i| i.time);
            let speed = f64::from(set.speed);
            let moves = !reduced && (style.glide || style.trail);
            let step = (time / REST) as u64;
            let since = time - step as f64 * REST;
            let place = |step: u64| {
                end + if moves && step % 2 == 1 {
                    cell * 8.0
                } else {
                    0.0
                }
            };
            let (from, to) = (place(step.wrapping_sub(1)), place(step));
            let glide = 0.12 / speed;
            let along = if style.glide && !reduced {
                (since / glide).min(1.0) as f32
            } else {
                1.0
            };
            let x = rect.left() + from + (to - from) * (1.0 - (1.0 - along).powi(3));
            let fade = 0.46 / speed;
            if style.trail && moves && since < fade {
                let left = from.min(to);
                let trail = Rect::from_min_size(
                    pos2(rect.left() + left, rect.top()),
                    vec2((to - from).abs(), 17.0),
                );
                let strength = 0.42 * (1.0 - since / fade) as f32;
                ui.painter()
                    .rect_filled(trail, 0.0, color(c.cursor).gamma_multiply(strength));
            }
            let period = 1.2 / speed;
            let lit = !style.blink || reduced || (time % period) < period / 2.0;
            if lit {
                ui.painter().add(shape(
                    style.shape,
                    pos2(x, rect.top()),
                    cell,
                    color(c.cursor),
                ));
            }
            // Draw each frame while something fades, else at the next blink or hop.
            let after = if moves && since < fade.max(glide) {
                0.016
            } else {
                let mut after = if moves { REST - since } else { 1.0 };
                if style.blink && !reduced {
                    after = after.min(period / 2.0 - time % (period / 2.0));
                }
                after
            };
            if moves || (style.blink && !reduced) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(after.max(0.016)));
            }
        });
}

fn shape(shape: CursorShape, at: egui::Pos2, width: f32, ink: Color32) -> Shape {
    let height = 17.0;
    let block = |x: f32, y: f32, w: f32, h: f32| {
        Shape::rect_filled(
            Rect::from_min_size(pos2(at.x + x, at.y + y), vec2(w, h)),
            0.0,
            ink,
        )
    };
    match shape {
        CursorShape::Block => block(0.0, 0.0, width, height),
        CursorShape::Bar => block(0.0, 0.0, 2.0, height),
        CursorShape::Underline => block(0.0, height - 3.0, width, 3.0),
        CursorShape::Slanted => Shape::convex_polygon(
            vec![
                at + vec2(2.5, 0.0),
                at + vec2(width + 2.5, 0.0),
                at + vec2(width - 2.5, height),
                at + vec2(-2.5, height),
            ],
            ink,
            Stroke::NONE,
        ),
    }
}
