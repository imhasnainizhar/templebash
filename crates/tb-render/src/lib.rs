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
    /// The frame reached the window.
    pub presented: bool,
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
    /// How many devices were lost and replaced.
    device_generation: u64,
    /// Failed tries to replace the lost one.
    failed_tries: u32,
}

/// How soon to try again when the window could not be drawn.
const SKIPPED: Duration = Duration::from_millis(100);
/// While a driver restarts there is no adapter for some seconds: try this often, this many times,
/// before the error is reported.
const RETRY: Duration = Duration::from_secs(1);
const QUIET_TRIES: u32 = 30;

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
        let gpu = gpu::Gpu::offscreen()?;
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
            device_generation: 0,
            failed_tries: 0,
        }
    }

    /// Goes up each time a lost graphics device is replaced. Whatever was made on the device that
    /// [`Overlay`] gave, such as egui's textures and buffers, must then be made again before the
    /// next [`Renderer::render`].
    pub fn device_generation(&self) -> u64 {
        self.device_generation
    }

    /// A new device, glyph atlas and, for a window, instance and surface.
    fn replace_device(&mut self) -> Result<(), RenderError> {
        self.gpu = match &mut self.window {
            Some(window) => window.reopen(self.size)?,
            None => gpu::Gpu::offscreen()?,
        };
        self.device_generation += 1;
        Ok(())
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
    ///
    /// A lost device is replaced instead, with nothing drawn and `redraw_after` asking for the
    /// next call at once, so that the caller can look at [`Renderer::device_generation`] first.
    pub fn render(
        &mut self,
        frame: &Frame<'_>,
        overlay: Option<&mut dyn FnMut(Overlay<'_>)>,
    ) -> Result<FrameStatus, RenderError> {
        let again = |after| {
            Ok(FrameStatus {
                redraw_after: Some(after),
                presented: false,
            })
        };
        if self.gpu.lost() {
            return match self.replace_device() {
                Ok(()) => {
                    self.failed_tries = 0;
                    again(Duration::ZERO)
                }
                Err(_) if self.failed_tries < QUIET_TRIES => {
                    self.failed_tries += 1;
                    again(RETRY)
                }
                Err(error) => Err(error),
            };
        }
        let drawn = self.render_window(frame, overlay);
        // Found out while drawing: whatever else went wrong came from that.
        if self.gpu.lost() {
            return again(Duration::ZERO);
        }
        drawn
    }

    fn render_window(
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
                    presented: false,
                });
            }
            // The caller draws again when the window is uncovered.
            window::Next::Hidden => return Ok(FrameStatus::default()),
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
        // egui panics when a lost device gives it no buffer.
        if let Some(overlay) = overlay
            && !self.gpu.lost()
        {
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
        Ok(FrameStatus {
            presented: true,
            ..status
        })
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
        if self.gpu.lost() {
            self.replace_device()?;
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
            presented: false,
        };
        (painter.scene, status)
    }
}

#[cfg(test)]
mod tests {
    //! In the crate, because only it can take the device away.

    use std::io::Write;

    use tb_core::builtin;
    use tb_core::clock::ManualClock;

    use super::*;

    #[test]
    fn a_lost_device_is_replaced_and_draws_the_same() {
        let style = RenderStyle {
            theme: builtin::themes()[1].clone(),
            font_size: 14,
            cursor: CursorSettings::default(),
            window: WindowSettings::default(),
            reduced_motion: true,
        };
        let size = PixelSize {
            width: 120,
            height: 60,
        };
        let clock = Arc::new(ManualClock::default());
        let mut renderer = match Renderer::offscreen(size, 1.0, style, clock) {
            Ok(renderer) => renderer,
            Err(RenderError::NoAdapter) => {
                assert!(
                    !(cfg!(target_os = "linux") && std::env::var_os("CI").is_some()),
                    "CI on Linux must have a graphics adapter"
                );
                let _ = writeln!(
                    std::io::stderr(),
                    "SKIPPED: no graphics adapter, a tb-render test did not run"
                );
                return;
            }
            Err(error) => panic!("renderer: {error}"),
        };
        let mut grid = GridSnapshot::blank(GridSize::new(4, 2));
        grid.cell_mut(CellPos::new(1, 0)).expect("in the grid").ch = 'a';
        let layers = [Layer {
            view: None,
            origin: CellPos::new(0, 0),
            grid: &grid,
            focused: false,
        }];
        let frame = Frame {
            size: grid.size(),
            layers: &layers,
        };
        let before = renderer.render_to_image(&frame).expect("render");

        renderer.gpu.device.destroy();
        // wgpu reports the loss from a later call.
        let _ = renderer.gpu.device.poll(wgpu::PollType::Poll);

        let after = renderer.render_to_image(&frame).expect("render again");
        assert!(after == before, "the new device draws something else");
    }
}
