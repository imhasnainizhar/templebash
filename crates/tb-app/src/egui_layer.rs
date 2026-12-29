//! What egui holds to draw over the grid, and the pass that draws it.

use egui_wgpu::ScreenDescriptor;
use tb_render::{Overlay, wgpu};
use tb_settings::egui;

pub struct EguiLayer {
    pub context: egui::Context,
    pixels_per_point: f32,
    /// Made on the first frame, on the renderer's device.
    painter: Option<egui_wgpu::Renderer>,
    jobs: Vec<egui::ClippedPrimitive>,
    /// Kept until it is painted: a skipped frame must not lose the font texture.
    textures: egui::TexturesDelta,
}

impl Drop for EguiLayer {
    fn drop(&mut self) {
        // Closing with a frame not yet painted: egui insists this is said.
        self.textures.clear();
    }
}

impl EguiLayer {
    pub fn new(context: egui::Context, pixels_per_point: f32) -> Self {
        Self {
            context,
            pixels_per_point,
            painter: None,
            jobs: Vec::new(),
            textures: egui::TexturesDelta::default(),
        }
    }

    /// Takes what a frame of egui drew, to paint it.
    pub fn keep(
        &mut self,
        shapes: Vec<egui::epaint::ClippedShape>,
        textures: egui::TexturesDelta,
        pixels_per_point: f32,
    ) {
        self.pixels_per_point = pixels_per_point;
        self.jobs = self.context.tessellate(shapes, pixels_per_point);
        self.textures.append(textures);
    }

    /// Draws the last [`EguiLayer::keep`] over what is on the surface. `label` names the pass.
    pub fn paint(&mut self, over: Overlay<'_>, label: &str) {
        let painter = self.painter.get_or_insert_with(|| {
            let options = egui_wgpu::RendererOptions::default();
            egui_wgpu::Renderer::new(over.device, over.format, options)
        });
        let mut textures = std::mem::take(&mut self.textures);
        for (id, images) in &textures.set {
            for image in images {
                painter.update_texture(over.device, over.queue, *id, image);
            }
        }
        let screen = ScreenDescriptor {
            size_in_pixels: [over.size.width, over.size.height],
            pixels_per_point: self.pixels_per_point,
        };
        // Only paint callbacks return command buffers, and there are none.
        let _ = painter.update_buffers(over.device, over.queue, over.encoder, &self.jobs, &screen);
        let mut pass = over
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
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
        painter.render(&mut pass, &self.jobs, &screen);
        drop(pass);
        for id in &textures.free {
            painter.free_texture(id);
        }
        textures.clear();
    }
}
