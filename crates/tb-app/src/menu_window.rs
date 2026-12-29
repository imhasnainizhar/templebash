//! egui for the right-click menu: the input it gets and the pass that draws it over the grid.

use std::time::{Duration, Instant};

use egui_wgpu::ScreenDescriptor;
use tb_core::action::Action;
use tb_render::{Overlay, wgpu};
use tb_settings::context_menu::{self, ContextMenu};
use tb_settings::egui;

/// What egui holds while the menu is open.
struct Gui {
    context: egui::Context,
    opened: Instant,
    /// Made on the first frame, on the renderer's device.
    painter: Option<egui_wgpu::Renderer>,
    jobs: Vec<egui::ClippedPrimitive>,
    /// Kept until it is painted: a skipped frame must not lose the font texture.
    textures: egui::TexturesDelta,
    pixels_per_point: f32,
}

impl Drop for Gui {
    fn drop(&mut self) {
        // Closing with a frame not yet painted: egui insists this is said.
        self.textures.clear();
    }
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
                context,
                opened: Instant::now(),
                painter: None,
                jobs: Vec::new(),
                textures: egui::TexturesDelta::default(),
                pixels_per_point,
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
        let output = gui.context.run_ui(input, |root| {
            chosen = chosen.or_else(|| menu.show(root));
        });
        gui.pixels_per_point = output.pixels_per_point;
        gui.jobs = gui
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        gui.textures.append(output.textures_delta);
        let viewport = output.viewport_output.get(&egui::ViewportId::ROOT);
        let wait = viewport.map_or(Duration::MAX, |v| v.repaint_delay);
        if let Some(at) = Instant::now().checked_add(wait) {
            *again = Some(again.map_or(at, |a| a.min(at)));
        }
        chosen
    }

    /// Draws the last [`MenuWindow::frame`] over what is on the surface.
    pub fn paint(&mut self, over: Overlay<'_>) {
        let Some(gui) = &mut self.gui else {
            return;
        };
        let painter = gui.painter.get_or_insert_with(|| {
            let options = egui_wgpu::RendererOptions::default();
            egui_wgpu::Renderer::new(over.device, over.format, options)
        });
        let mut textures = std::mem::take(&mut gui.textures);
        for (id, images) in &textures.set {
            for image in images {
                painter.update_texture(over.device, over.queue, *id, image);
            }
        }
        let screen = ScreenDescriptor {
            size_in_pixels: [over.size.width, over.size.height],
            pixels_per_point: gui.pixels_per_point,
        };
        // Only paint callbacks return command buffers, and the menu has none.
        let _ = painter.update_buffers(over.device, over.queue, over.encoder, &gui.jobs, &screen);
        let mut pass = over
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: over.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        painter.render(&mut pass, &gui.jobs, &screen);
        drop(pass);
        for id in &textures.free {
            painter.free_texture(id);
        }
        textures.clear();
    }
}
