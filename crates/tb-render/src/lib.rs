//! Draws grids: glyphs, borders, cursor animation, transparency.

mod atlas;
mod cursor;
mod fonts;
mod gpu;
mod paint;
mod shapes;
mod window;

use std::sync::Arc;
use std::time::Duration;

use tb_core::clock::Clock;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::settings::{CursorSettings, WindowSettings};
use tb_core::theme::Theme;

pub use paint::transparency_limit;
pub use wgpu;

/// How to draw. Colours come from the theme.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderStyle {
    pub theme: Theme,
    /// Logical pixels.
    pub font_size: u16,
    pub cursor: CursorSettings,
    pub window: WindowSettings,
    /// The system asks for less motion (BH-term-08).
    pub reduced_motion: bool,
}

/// One grid placed in the window. The chrome (bars, borders, menus) is a layer too.
#[derive(Debug, Clone, Copy)]
pub struct Layer<'a> {
    /// Identifies the grid between frames, so that its cursor can glide. `None` for chrome.
    pub view: Option<ViewId>,
    pub origin: CellPos,
    pub grid: &'a GridSnapshot,
    /// Only the focused layer's cursor blinks and moves.
    pub focused: bool,
}

/// Everything in the window, back to front.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub size: GridSize,
    pub layers: &'a [Layer<'a>],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellMetrics {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameStatus {
    /// Draw again after this long, for blink and animation. `None` when nothing moves.
    pub redraw_after: Option<Duration>,
}

/// A drawn frame: `width * height * 4` bytes of RGBA, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub size: PixelSize,
    pub rgba: Vec<u8>,
}

/// What another painter (egui) needs to draw on top of a frame.
pub struct Overlay<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    pub size: PixelSize,
}

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("no usable graphics adapter")]
    NoAdapter,
    #[error("graphics device: {0}")]
    Device(String),
    #[error("window surface: {0}")]
    Surface(String),
    #[error("font: {0}")]
    Font(String),
}

/// Owns the graphics device, the glyph cache and the cursor animation.
pub struct Renderer {
    // The window's surface is dropped before the device.
    window: Option<window::Window>,
    gpu: gpu::Gpu,
    fonts: fonts::Fonts,
    cursors: cursor::Animator,
    style: RenderStyle,
    clock: Arc<dyn Clock>,
    size: PixelSize,
    metrics: fonts::Metrics,
}

/// How soon to try again when the window could not be drawn.
const SKIPPED: Duration = Duration::from_millis(100);

impl Renderer {
    /// Draws to a window.
    pub fn for_window(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        size: PixelSize,
        scale_factor: f64,
        style: RenderStyle,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, RenderError> {
        let fonts = fonts::Fonts::new()?;
        let (window, gpu) = window::Window::new(target.into(), size)?;
        Ok(Self::new(
            Some(window),
            gpu,
            fonts,
            size,
            scale_factor,
            style,
            clock,
        ))
    }

    /// Draws to an image only. For tests.
    pub fn offscreen(
        size: PixelSize,
        scale_factor: f64,
        style: RenderStyle,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let (_, device, queue) = gpu::Gpu::request(&instance, None)?;
        let gpu = gpu::Gpu::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
        gpu.check()?;
        let fonts = fonts::Fonts::new()?;
        Ok(Self::new(
            None,
            gpu,
            fonts,
            size,
            scale_factor,
            style,
            clock,
        ))
    }

    fn new(
        window: Option<window::Window>,
        gpu: gpu::Gpu,
        fonts: fonts::Fonts,
        size: PixelSize,
        scale_factor: f64,
        style: RenderStyle,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let metrics = fonts::Metrics::new(style.font_size, scale_factor);
        Self {
            window,
            gpu,
            fonts,
            cursors: cursor::Animator::default(),
            style,
            clock,
            size,
            metrics,
        }
    }

    pub fn set_style(&mut self, style: RenderStyle) {
        let scale = f64::from(self.metrics.scale);
        let metrics = fonts::Metrics::new(style.font_size, scale);
        self.style = style;
        self.set_metrics(metrics);
    }

    pub fn resize(&mut self, size: PixelSize, scale_factor: f64) {
        self.size = size;
        self.set_metrics(fonts::Metrics::new(self.style.font_size, scale_factor));
        if let Some(window) = &mut self.window {
            window.resize(&self.gpu, size);
        }
    }

    fn set_metrics(&mut self, metrics: fonts::Metrics) {
        if metrics != self.metrics {
            self.metrics = metrics;
            self.fonts.clear();
            self.gpu.atlas.clear();
        }
    }

    pub fn cell_metrics(&self) -> CellMetrics {
        self.metrics.cell
    }

    /// How many cells fit in the current size.
    pub fn grid_size(&self) -> GridSize {
        let fit = |pixels: u32, cell: u32| u16::try_from(pixels / cell).unwrap_or(u16::MAX);
        GridSize::new(
            fit(self.size.width, self.metrics.cell.width),
            fit(self.size.height, self.metrics.cell.height),
        )
    }

    /// Draws to the window. `overlay` runs after the grid, on the same surface.
    pub fn render(
        &mut self,
        frame: &Frame<'_>,
        overlay: Option<&mut dyn FnMut(Overlay<'_>)>,
    ) -> Result<FrameStatus, RenderError> {
        let Some(window) = &self.window else {
            return Err(RenderError::Surface(
                "an offscreen renderer has no window".into(),
            ));
        };
        if self.size.width == 0 || self.size.height == 0 {
            return Ok(FrameStatus::default());
        }
        let opaque = !window.transparent();
        let (scene, status) = self.scene(frame, opaque);
        let Some(window) = &mut self.window else {
            return Ok(status);
        };
        let texture = match window.acquire(&self.gpu)? {
            window::Next::Draw(texture) => texture,
            window::Next::Skip => {
                return Ok(FrameStatus {
                    redraw_after: Some(status.redraw_after.map_or(SKIPPED, |d| d.max(SKIPPED))),
                });
            }
        };
        let size = window.size();
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.gpu.draw(&scene, &mut encoder, &view, size);
        if let Some(overlay) = overlay {
            overlay(Overlay {
                device: &self.gpu.device,
                queue: &self.gpu.queue,
                encoder: &mut encoder,
                target: &view,
                format: self.gpu.format,
                size,
            });
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(texture);
        self.gpu.check()?;
        Ok(status)
    }

    /// Draws to an image of the current size, at the clock's time.
    pub fn render_to_image(&mut self, frame: &Frame<'_>) -> Result<Image, RenderError> {
        let size = self.size;
        if size.width == 0 || size.height == 0 {
            return Ok(Image {
                size,
                rgba: Vec::new(),
            });
        }
        let (scene, _) = self.scene(frame, false);
        let rgba = self.gpu.image(&scene, size)?;
        Ok(Image { size, rgba })
    }

    fn scene(&mut self, frame: &Frame<'_>, opaque: bool) -> (gpu::Scene, FrameStatus) {
        let alpha = if opaque {
            1.0
        } else {
            paint::background_alpha(&self.style)
        };
        let mut painter = paint::Painter {
            gpu: &mut self.gpu,
            fonts: &mut self.fonts,
            cursors: &mut self.cursors,
            style: &self.style,
            metrics: self.metrics,
            alpha,
            now: self.clock.now(),
            scene: gpu::Scene::default(),
            next: None,
        };
        painter.frame(frame);
        let status = FrameStatus {
            redraw_after: painter.next,
        };
        (painter.scene, status)
    }
}
