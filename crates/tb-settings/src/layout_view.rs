//! "As in this window": the template as the terminal shows it at its real columns and rows. It is
//! only to look at (BH-set-15).

use egui::{Role, Sense, Ui, Vec2, WidgetInfo, vec2};
use tb_core::geom::GridSize;
use tb_core::settings::Settings;
use tb_core::template::Template;

use crate::kit::{self, color};
use crate::layout_canvas::{draw_mark, prompt_mark};
use crate::{Composer, layout_screen as screen, themes};

/// `template` in a view of `view` cells, all of its width in the width there is.
pub fn show(
    ui: &mut Ui,
    settings: &Settings,
    template: &Template,
    view: GridSize,
    as_in: Composer,
) {
    let theme = themes::current(settings);
    let canvas = screen::compose_view(ui, template, settings, view, as_in);
    let across = ui.available_width();
    let width = (across / f32::from(view.cols.max(1))).min(9.5);
    let (_, height) = screen::font(ui.painter(), width);
    let cell = vec2(width, height);
    let used = canvas.rows().len();
    let rows = used.max(usize::from(view.rows));
    let (row, label) = prompt_mark(used, view.rows);
    let tall = (rows as f32 * cell.y).max(f32::from(row + 1) * cell.y + 12.0);
    let size = Vec2::new(f32::from(view.cols) * cell.x, tall);
    let (area, response) = ui.allocate_exact_size(size, Sense::hover());
    let said = format!(
        "The start screen as in this window, {} by {}",
        view.cols, view.rows
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &said));
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    painter.rect_filled(area, 0.0, color(theme.colors.background));
    screen::paint(&painter, area.min, &canvas, cell, theme);
    let y = area.top() + f32::from(row) * cell.y;
    draw_mark(&painter, area, y, label, color(theme.colors.accent));
    kit::hint(
        ui,
        &format!(
            "View only: this window, {} × {}. Turn \"As in this window\" off to edit.",
            view.cols, view.rows
        ),
    );
}
