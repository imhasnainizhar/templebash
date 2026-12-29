//! egui for the right-click menu: the input it gets and the pass that draws it over the grid.

use std::time::{Duration, Instant};

use tb_core::action::Action;
use tb_render::Overlay;
use tb_settings::context_menu::{self, ContextMenu};
use tb_settings::egui;

use crate::egui_layer::EguiLayer;

/// What egui holds while the menu is open.
struct Gui {
    opened: Instant,
    layer: EguiLayer,
}

#[derive(Default)]
pub struct MenuWindow {
    gui: Option<Gui>,
    /// Pointer input since the last frame.
    events: Vec<egui::Event>,
}

impl MenuWindow {
    pub fn push(&mut self, event: egui::Event) {
        self.events.push(event);
    }

    /// Forgets what egui made, for a graphics device that is gone. The next frame makes it anew.
    pub fn drop_gui(&mut self) {
        self.gui = None;
    }

    /// Runs egui for a frame of a window of `size` pixels. Returns what was chosen; `again` is
    /// when egui wants the next frame.
    pub fn frame(
        &mut self,
        menu: &mut ContextMenu,
        size: [u32; 2],
        pixels_per_point: f32,
        again: &mut Option<Instant>,
    ) -> Option<Action> {
        if !menu.is_open() {
            self.gui = None;
            self.events.clear();
            return None;
        }
        let gui = self.gui.get_or_insert_with(|| {
            let context = egui::Context::default();
            context_menu::prepare(&context);
            Gui {
                opened: Instant::now(),
                layer: EguiLayer::new(context, pixels_per_point),
            }
        });
        let points = |pixels: u32| pixels as f32 / pixels_per_point;
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(points(size[0]), points(size[1])),
            )),
            time: Some(gui.opened.elapsed().as_secs_f64()),
            events: std::mem::take(&mut self.events),
            focused: true,
            ..Default::default()
        };
        let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = Some(pixels_per_point);
        let mut chosen = None;
        let output = gui.layer.context.run_ui(input, |root| {
            chosen = chosen.or_else(|| menu.show(root));
        });
        gui.layer.keep(
            output.shapes,
            output.textures_delta,
            output.pixels_per_point,
        );
        let viewport = output.viewport_output.get(&egui::ViewportId::ROOT);
        let wait = viewport.map_or(Duration::MAX, |v| v.repaint_delay);
        if let Some(at) = Instant::now().checked_add(wait) {
            *again = Some(again.map_or(at, |a| a.min(at)));
        }
        chosen
    }

    /// Draws the last [`MenuWindow::frame`] over what is on the surface.
    pub fn paint(&mut self, over: Overlay<'_>) {
        if let Some(gui) = &mut self.gui {
            gui.layer.paint(over, "menu");
        }
    }
}
